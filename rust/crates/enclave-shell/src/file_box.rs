//! Boîtes Ouvrir/Enregistrer d'autres logiciels : navigation par la barre d'adresse sans injection,
//! puis nettoyage de `TypedPaths`.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClientRect, GetDlgCtrlID, GetParent, IsWindow, IsWindowVisible,
    PostMessageW, RegisterWindowMessageW, WM_COMMAND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_NEXTDLGCTL, WM_SETTEXT,
};
use windows::core::{BOOL, PCWSTR};

use crate::native::{class_name, pid_of, send_timeout, send_timeout_text, wide, window_text};

const TYPED_PATHS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths";

fn try_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| {
        let w = wide("Enclave.Essai");
        // SAFETY: chaîne terminée par NUL.
        unsafe { RegisterWindowMessageW(PCWSTR(w.as_ptr())) }
    })
}

fn used_map() -> &'static Mutex<HashMap<isize, HashSet<String>>> {
    static USED: OnceLock<Mutex<HashMap<isize, HashSet<String>>>> = OnceLock::new();
    USED.get_or_init(|| Mutex::new(HashMap::new()))
}

pub struct FileBox;

impl FileBox {
    /// Indique si `hwnd` est une boîte Ouvrir/Enregistrer accessible (non élevée).
    pub fn is_file_box(hwnd: HWND) -> bool {
        if class_name(hwnd) != "#32770" || pid_of(hwnd) == std::process::id() {
            return false;
        }
        let has_bar = Self::address_bar(hwnd).is_some();
        let has_legacy = Self::name_edit(hwnd).is_some()
            && find_child(hwnd, |k| class_name(k) == "SHELLDLL_DefView").is_some();
        if !has_bar && !has_legacy {
            return false;
        }
        // SAFETY: échoue si l'autre application tourne en admin (UIPI) et pas Enclave.
        unsafe { PostMessageW(Some(hwnd), try_msg(), WPARAM(0), LPARAM(0)).is_ok() }
    }

    /// Montre `folder` dans la boîte sans valider ni écraser le nom saisi. À appeler hors du thread UI.
    pub fn go(hwnd: HWND, folder: &str) -> bool {
        if !Path::new(folder).is_dir() {
            return false;
        }
        if let Some(bar) = Self::address_bar(hwnd) {
            let mut r = RECT::default();
            // SAFETY: lecture zone client de la barre d'adresse.
            unsafe {
                let _ = GetClientRect(bar, &mut r);
            }
            let x = (r.right - 3).max(0) as isize;
            let y = (r.bottom / 2) as isize;
            let at = LPARAM((y << 16) | (x & 0xFFFF));
            // SAFETY: clic simulé dans l'espace libre de la barre d'adresse.
            unsafe {
                let _ = PostMessageW(Some(bar), WM_LBUTTONDOWN, WPARAM(1), at);
                let _ = PostMessageW(Some(bar), WM_LBUTTONUP, WPARAM(0), at);
            }
            let mut field = wait_for(|| Self::typing_edit(hwnd), 500);
            if field.is_none() {
                // SAFETY: F4 si la barre est pleine.
                unsafe {
                    let _ = PostMessageW(Some(bar), WM_KEYDOWN, WPARAM(0x73), LPARAM(1));
                }
                field = wait_for(|| Self::typing_edit(hwnd), 500);
            }
            let Some(field) = field else {
                return false;
            };
            if !write_text(field, folder) {
                return false;
            }
            // SAFETY: Entrée pour naviguer, puis retour clavier vers le champ nom.
            unsafe {
                let _ = PostMessageW(Some(field), WM_KEYDOWN, WPARAM(13), LPARAM(0x001C_0001));
            }
            let done = wait_for(
                || {
                    if Self::typing_edit(hwnd).is_none() {
                        Some(())
                    } else {
                        None
                    }
                },
                5000,
            )
            .is_some();
            if let Some(name) = Self::name_edit(hwnd) {
                // SAFETY: rend le focus clavier au champ nom.
                unsafe {
                    let _ = PostMessageW(
                        Some(hwnd),
                        WM_NEXTDLGCTL,
                        WPARAM(name.0 as usize),
                        LPARAM(1),
                    );
                }
            }
            return done;
        }
        // Boîte pré-Vista : le champ nom fonctionne, puis est restauré.
        let Some(name) = Self::name_edit(hwnd) else {
            return false;
        };
        let was = window_text(name);
        let dir_slash = format!("{}\\", folder.trim_end_matches('\\'));
        if !write_text(name, &dir_slash) {
            return false;
        }
        let ok = send_timeout(hwnd, WM_COMMAND, WPARAM(1), LPARAM(0));
        let _ = write_text(name, &was);
        ok
    }

    /// Retire de `TypedPaths` les dossiers écrits par Enclave à la fermeture de la boîte.
    pub fn forget(hwnd: HWND, folder: &str) {
        let key = hwnd.0 as isize;
        let folder_lc = folder.to_lowercase();
        let is_first = {
            let mut map = used_map().lock().unwrap();
            let entry = map.entry(key).or_default();
            let first = entry.is_empty();
            entry.insert(folder_lc);
            first
        };
        if !is_first {
            return;
        }
        let before: HashSet<String> = read_typed_paths()
            .into_iter()
            .map(|s| s.to_lowercase())
            .collect();
        let pid = pid_of(hwnd);
        thread::spawn(move || {
            let h = HWND(key as *mut std::ffi::c_void);
            // SAFETY: vérification existence fenêtre et PID identique.
            while unsafe { IsWindow(Some(h)).as_bool() } && pid_of(h) == pid {
                thread::sleep(Duration::from_millis(300));
            }
            let ours = used_map().lock().unwrap().remove(&key).unwrap_or_default();
            for _ in 0..30 {
                thread::sleep(Duration::from_millis(100));
                let now = read_typed_paths();
                let keep: Vec<String> = now
                    .iter()
                    .filter(|p| {
                        let lc = p.to_lowercase();
                        !ours.contains(&lc) || before.contains(&lc)
                    })
                    .cloned()
                    .collect();
                if keep.len() == now.len() {
                    continue;
                }
                write_typed_paths(&keep, now.len());
                return;
            }
        });
    }

    fn address_bar(h: HWND) -> Option<HWND> {
        find_child(h, |k| {
            class_name(k) == "ToolbarWindow32"
                && unsafe { GetParent(k).ok() }
                    .is_some_and(|p| class_name(p) == "Breadcrumb Parent")
        })
    }

    fn typing_edit(h: HWND) -> Option<HWND> {
        find_child(h, |k| {
            class_name(k) == "Edit"
                && unsafe {
                    GetParent(k).ok().is_some_and(|p| GetDlgCtrlID(p) == 41477)
                        && IsWindowVisible(k).as_bool()
                }
        })
    }

    fn name_edit(h: HWND) -> Option<HWND> {
        find_child(h, |k| {
            class_name(k) == "Edit" && matches!(unsafe { GetDlgCtrlID(k) }, 1001 | 1148 | 1152)
        })
    }
}

fn find_child<F: FnMut(HWND) -> bool>(parent: HWND, mut pred: F) -> Option<HWND> {
    struct Ctx<'a, F> {
        pred: &'a mut F,
        found: Option<HWND>,
    }
    unsafe extern "system" fn cb<F: FnMut(HWND) -> bool>(k: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` pointe vers `Ctx` vivant pendant l'appel synchrone.
        let ctx = unsafe { &mut *(l.0 as *mut Ctx<'_, F>) };
        if (ctx.pred)(k) {
            ctx.found = Some(k);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        pred: &mut pred,
        found: None,
    };
    // SAFETY: EnumChildWindows synchrone.
    unsafe {
        let _ = EnumChildWindows(
            Some(parent),
            Some(cb::<F>),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }
    ctx.found
}

fn write_text(field: HWND, text: &str) -> bool {
    send_timeout_text(field, WM_SETTEXT, WPARAM(0), text) && window_text(field) == text
}

fn wait_for<T, F: FnMut() -> Option<T>>(mut f: F, ms: u64) -> Option<T> {
    let t0 = Instant::now();
    loop {
        if let Some(v) = f() {
            return Some(v);
        }
        if t0.elapsed() >= Duration::from_millis(ms) {
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn read_typed_paths() -> Vec<String> {
    let mut out = Vec::new();
    let sub = wide(TYPED_PATHS);
    let mut hkey = HKEY::default();
    // SAFETY: lecture registre HKCU.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            None,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return out;
        }
        loop {
            let name = wide(&format!("url{}", out.len() + 1));
            let mut size = 0u32;
            if RegQueryValueExW(
                hkey,
                PCWSTR(name.as_ptr()),
                None,
                None,
                None,
                Some(&mut size),
            )
            .is_err()
                || size == 0
            {
                break;
            }
            let mut buf = vec![0u8; size as usize];
            if RegQueryValueExW(
                hkey,
                PCWSTR(name.as_ptr()),
                None,
                None,
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            )
            .is_err()
            {
                break;
            }
            let u16s: Vec<u16> = buf
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
            out.push(String::from_utf16_lossy(&u16s[..end]));
        }
        let _ = RegCloseKey(hkey);
    }
    out
}

fn write_typed_paths(keep: &[String], old_len: usize) {
    let sub = wide(TYPED_PATHS);
    let mut hkey = HKEY::default();
    // SAFETY: écriture/suppression registre HKCU.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            None,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return;
        }
        for n in 1..=old_len {
            let name = wide(&format!("url{n}"));
            if n <= keep.len() {
                let val = wide(&keep[n - 1]);
                let bytes: Vec<u8> = val.iter().flat_map(|u| u.to_le_bytes()).collect();
                let _ = RegSetValueExW(hkey, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&bytes));
            } else {
                let _ = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
            }
        }
        let _ = RegCloseKey(hkey);
    }
}
