//! Utilitaires Win32 communs à la couche `enclave-shell`.

use std::path::Path;

use enclave_core::BoxRect;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWINDOWATTRIBUTE, DwmGetWindowAttribute, DwmSetWindowAttribute,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GW_HWNDPREV, GetClassNameW, GetCursorPos, GetWindow,
    GetWindowThreadProcessId, SET_WINDOW_POS_FLAGS, SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SendMessageTimeoutW, SetWindowDisplayAffinity,
    WINDOW_DISPLAY_AFFINITY, WM_GETTEXT,
};
use windows::core::{BOOL, PWSTR};

/// Change l'ordre Z d'une zone sans l'activer ni déplacer sa fenêtre IME propriétaire (`SWP_NOOWNERZORDER`).
pub const ORDER_FLAGS: SET_WINDOW_POS_FLAGS =
    SET_WINDOW_POS_FLAGS(SWP_NOSIZE.0 | SWP_NOMOVE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0);

pub const WDA_NONE: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0x00);
pub const WDA_MONITOR: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0x01);
pub const WDA_EXCLUDEFROMCAPTURE: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0x11);

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: tampon valide de 128 unités UTF-16.
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Envoie un message à une fenêtre d'un autre processus sans bloquer plus de 3 s.
pub fn send_timeout(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    let mut result = 0usize;
    // SAFETY: appel Win32 borné par SMTO_ABORTIFHUNG et timeout 3 000 ms.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            msg,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            3000,
            Some(&mut result),
        )
    };
    ok.0 != 0
}

pub fn send_timeout_text(hwnd: HWND, msg: u32, wparam: WPARAM, text: &str) -> bool {
    let w = wide(text);
    send_timeout(hwnd, msg, wparam, LPARAM(w.as_ptr() as isize))
}

/// Lit le texte d'un champ d'une autre application (vide si elle ne répond pas).
pub fn window_text(hwnd: HWND) -> String {
    let mut buf = vec![0u16; 4096];
    let mut result = 0usize;
    // SAFETY: `buf` est valide et de longueur 4096 UTF-16 pendant l'appel synchrone.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXT,
            WPARAM(buf.len()),
            LPARAM(buf.as_mut_ptr() as isize),
            SMTO_ABORTIFHUNG,
            3000,
            Some(&mut result),
        )
    };
    if ok.0 == 0 {
        return String::new();
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Indique si la fenêtre `a` est au-dessus de `b` dans l'ordre Z.
pub fn above(a: HWND, b: HWND) -> bool {
    let mut h = b;
    loop {
        // SAFETY: parcours de la chaîne Z via GW_HWNDPREV.
        h = unsafe { GetWindow(h, GW_HWNDPREV).unwrap_or_default() };
        if h.is_invalid() || h.0.is_null() {
            return false;
        }
        if h == a {
            return true;
        }
    }
}

pub fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: `pid` est un pointeur valide vers un u32 sur la pile.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid
}

/// Retire ou remet une fenêtre dans les captures et partages d'écran.
pub fn guard_window(hwnd: HWND, on: bool) -> bool {
    // SAFETY: `hwnd` doit être une fenêtre top-level valide du processus courant.
    unsafe {
        if on {
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok()
                || SetWindowDisplayAffinity(hwnd, WDA_MONITOR).is_ok()
        } else {
            SetWindowDisplayAffinity(hwnd, WDA_NONE).is_ok()
        }
    }
}

pub fn set_dark_titlebar(hwnd: HWND, dark: bool) {
    let val: i32 = i32::from(dark);
    // SAFETY: `val` est un i32 valide de 4 octets (DWMWA_USE_IMMERSIVE_DARK_MODE = 20).
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(20),
            &val as *const _ as *const std::ffi::c_void,
            4,
        );
    }
}

pub fn set_rounded_corners(hwnd: HWND) {
    let val: i32 = 2; // DWMWCP_ROUND
    // SAFETY: `val` est un i32 valide de 4 octets (DWMWA_WINDOW_CORNER_PREFERENCE = 33).
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(33),
            &val as *const _ as *const std::ffi::c_void,
            4,
        );
    }
}

pub fn extended_frame_bounds(hwnd: HWND) -> Option<BoxRect> {
    let mut r = RECT::default();
    // SAFETY: `r` est un RECT valide de 16 octets (DWMWA_EXTENDED_FRAME_BOUNDS = 9).
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(9),
            &mut r as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if hr.is_ok() {
        Some(BoxRect::new(
            r.left as f64,
            r.top as f64,
            (r.right - r.left) as f64,
            (r.bottom - r.top) as f64,
        ))
    } else {
        None
    }
}

pub fn cursor_pos() -> POINT {
    let mut p = POINT::default();
    // SAFETY: `p` est un POINT valide sur la pile.
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

/// Nom du programme propriétaire d'une fenêtre (sans `.exe`). Gère `ApplicationFrameHost`.
pub fn program_name(hwnd: HWND) -> String {
    let root_pid = pid_of(hwnd);
    let name = process_stem(root_pid);
    if !name.eq_ignore_ascii_case("ApplicationFrameHost") {
        return name;
    }
    struct Ctx {
        root_pid: u32,
        found: String,
    }
    unsafe extern "system" fn cb(k: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` pointe vers `Ctx` vivant pendant l'énumération synchrone.
        let ctx = unsafe { &mut *(l.0 as *mut Ctx) };
        let child_pid = pid_of(k);
        if child_pid != ctx.root_pid && child_pid != 0 {
            let n = process_stem(child_pid);
            if !n.is_empty() {
                ctx.found = n;
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        root_pid,
        found: name,
    };
    // SAFETY: énumération synchrone des fenêtres enfants.
    unsafe {
        let _ = EnumChildWindows(Some(hwnd), Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

fn process_stem(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    // SAFETY: ouverture lecture limitée, fermeture garantie.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
                .is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    }
}
