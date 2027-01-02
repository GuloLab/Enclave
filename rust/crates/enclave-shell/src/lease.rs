//! Verrou opportuniste (`FSCTL_REQUEST_OPLOCK`) pour laisser Windows renommer ou supprimer
//! les dossiers parents d'un dossier surveillé.

use std::ffi::c_void;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::{CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::PCWSTR;

use crate::native::wide;

const FSCTL_REQUEST_OPLOCK: u32 = 0x90240;
const OPLOCK_LEVEL_CACHE_READ: u32 = 1;
const OPLOCK_LEVEL_CACHE_HANDLE: u32 = 2;

#[repr(C)]
struct RequestOplockInput {
    version: u16,
    size: u16,
    level: u32,
    flags: u32,
}

#[repr(C)]
struct RequestOplockOutput {
    version: u16,
    size: u16,
    level: u32,
    flags: u32,
    reserved: [u32; 4],
}

pub struct Lease {
    stop: Arc<AtomicBool>,
    handle_raw: Arc<std::sync::atomic::AtomicIsize>,
    worker: Option<JoinHandle<()>>,
}

impl Lease {
    /// Pose un oplock sur `dir`. `on_yield` est appelé dès que Windows demande la libération
    /// pour renommer ou supprimer un dossier parent.
    pub fn acquire<F>(dir: &str, on_yield: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        let stop = Arc::new(AtomicBool::new(false));
        let handle_raw = Arc::new(std::sync::atomic::AtomicIsize::new(0));
        let stop_t = stop.clone();
        let h_t = handle_raw.clone();
        let dir_owned = dir.to_string();
        let on_yield: Arc<dyn Fn() + Send + Sync> = Arc::new(on_yield);

        let worker = thread::Builder::new()
            .name("enclave-oplock".into())
            .spawn(move || {
                run_lease_loop(&dir_owned, &stop_t, &h_t, &on_yield);
            })
            .ok();

        Self {
            stop,
            handle_raw,
            worker,
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let raw = self.handle_raw.load(Ordering::SeqCst);
        if raw != 0 {
            let h = HANDLE(raw as *mut c_void);
            // SAFETY: annulation de l'I/O overlapped en cours avant fermeture par le worker.
            unsafe {
                let _ = CancelIoEx(h, None);
            }
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

fn run_lease_loop(
    dir: &str,
    stop: &AtomicBool,
    handle_raw: &std::sync::atomic::AtomicIsize,
    on_yield: &Arc<dyn Fn() + Send + Sync>,
) {
    let dir_w = wide(dir);
    while !stop.load(Ordering::SeqCst) {
        // SAFETY: ouverture du dossier en mode OVERLAPPED sans attendre.
        let h = unsafe {
            CreateFileW(
                PCWSTR(dir_w.as_ptr()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
        };
        let Ok(h) = h else {
            return;
        };
        // SAFETY: création d'un événement manuel pour suivre l'oplock.
        let Ok(ev) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
            // SAFETY: fermeture handle valide.
            unsafe {
                let _ = CloseHandle(h);
            }
            return;
        };

        handle_raw.store(h.0 as isize, Ordering::SeqCst);
        let mut ov = OVERLAPPED {
            hEvent: ev,
            ..Default::default()
        };
        let input = RequestOplockInput {
            version: 1,
            size: 12,
            level: OPLOCK_LEVEL_CACHE_READ | OPLOCK_LEVEL_CACHE_HANDLE,
            flags: 1,
        };
        let mut output = RequestOplockOutput {
            version: 0,
            size: 0,
            level: 0,
            flags: 0,
            reserved: [0; 4],
        };
        let mut got = 0u32;

        // SAFETY: tampons `input`, `output` et `ov` vivants jusqu'à la fin de l'attente.
        let res = unsafe {
            DeviceIoControl(
                h,
                FSCTL_REQUEST_OPLOCK,
                Some(&input as *const _ as *const c_void),
                12,
                Some(&mut output as *mut _ as *mut c_void),
                24,
                Some(&mut got),
                Some(&mut ov),
            )
        };
        let pending = res.is_err()
            && std::io::Error::last_os_error().raw_os_error() == Some(ERROR_IO_PENDING.0 as i32);
        let ok = if pending {
            // SAFETY: attente synchrone sur `ev` puis récupération du résultat overlapped.
            let wr = unsafe { WaitForSingleObject(ev, u32::MAX) };
            wr == WAIT_OBJECT_0 && unsafe { GetOverlappedResult(h, &ov, &mut got, false) }.is_ok()
        } else {
            res.is_ok()
        };

        handle_raw.store(0, Ordering::SeqCst);
        // SAFETY: fermeture des handles après fin de l'I/O overlapped.
        unsafe {
            let _ = CloseHandle(ev);
            let _ = CloseHandle(h);
        }

        if stop.load(Ordering::SeqCst) || !ok {
            return;
        }
        // Un dossier parent change de nom / est supprimé : `flags`/`level` == OPLOCK_LEVEL_CACHE_READ.
        let leave = output.level == OPLOCK_LEVEL_CACHE_READ;
        if leave {
            on_yield();
            return;
        }
        thread::sleep(Duration::from_millis(200));
    }
}
