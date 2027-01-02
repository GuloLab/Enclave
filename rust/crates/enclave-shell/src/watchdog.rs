//! Processus de surveillance `--watchdog <pid> <dir>` : réaffiche les icônes natives si Enclave est tué.

use std::path::Path;
use std::process::{Child, Command};
use std::sync::Mutex;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

use crate::desktop::Desktop;

static CHILD: Mutex<Option<Child>> = Mutex::new(None);

pub struct Watchdog;

impl Watchdog {
    pub fn start(dir: &Path) {
        let mut guard = CHILD.lock().unwrap();
        if let Some(ref mut c) = *guard
            && matches!(c.try_wait(), Ok(None))
        {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let spawned = Command::new(exe)
            .args([
                "--watchdog",
                &std::process::id().to_string(),
                &dir.to_string_lossy(),
            ])
            .spawn()
            .ok();
        *guard = spawned;
    }

    /// Boucle principale du mode `--watchdog`. Zéro init COM/D2D tant que le parent est vivant.
    pub fn run(pid: u32, dir: &str) -> i32 {
        if pid != 0 {
            // SAFETY: ouverture synchronisation seule sur `pid` et attente infinie.
            unsafe {
                if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                    let _ = WaitForSingleObject(h, u32::MAX);
                    let _ = CloseHandle(h);
                }
            }
        }
        let marker = Path::new(dir).join("icones-masquees");
        if marker.exists() {
            // SAFETY: init COM paresseuse uniquement quand il faut restaurer les icônes.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            if Desktop::set_icons(true, 120) {
                let _ = std::fs::remove_file(&marker);
            }
            // SAFETY: symétrique à CoInitializeEx.
            unsafe {
                CoUninitialize();
            }
        }
        0
    }
}
