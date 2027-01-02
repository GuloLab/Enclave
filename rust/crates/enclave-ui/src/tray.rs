//! Icône de zone de notification Windows (`Enclave.Notification`).
//! Contrat VM critique : fenêtre cachée titrée `"Enclave.Notification"` recevant `0x8001`
//! (`lParam = 0x202` clic gauche, `0x205` clic droit), `TaskbarCreated` et `WM_CLOSE`.

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, ReleaseDC,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NOSOUND, NIIF_USER, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, HICON,
    ICONINFO, RegisterClassW, RegisterWindowMessageW, WM_CLOSE, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_POPUP,
};
use windows::core::{BOOL, PCWSTR};

use crate::events::{UiEvent, post_event};
use crate::theme::system_uses_light_theme;

pub const WM_TRAY: u32 = 0x8001; // WM_APP + 1
const WM_LBUTTONUP_VAL: usize = 0x0202;
const WM_RBUTTONUP_VAL: usize = 0x0205;

fn taskbar_created_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| {
        let w: Vec<u16> = "TaskbarCreated".encode_utf16().chain([0]).collect();
        // SAFETY: chaîne terminée par NUL.
        unsafe { RegisterWindowMessageW(PCWSTR(w.as_ptr())) }
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn copy_wide(dst: &mut [u16], s: &str) {
    dst.fill(0);
    let max = dst.len().saturating_sub(1);
    for (slot, ch) in dst.iter_mut().take(max).zip(s.encode_utf16()) {
        *slot = ch;
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAY {
        let ev = (lparam.0 as usize) & 0xFFFF;
        if ev == WM_LBUTTONUP_VAL {
            post_event(UiEvent::TrayLeftClick);
        } else if ev == WM_RBUTTONUP_VAL {
            let p = enclave_shell::native::cursor_pos();
            post_event(UiEvent::TrayRightClick { x: p.x, y: p.y });
        }
        return LRESULT(0);
    }
    if msg == taskbar_created_msg() && msg != 0 {
        post_event(UiEvent::TaskbarCreated);
        return LRESULT(0);
    }
    if msg == WM_CLOSE {
        post_event(UiEvent::QuitRequested);
        return LRESULT(0);
    }
    // SAFETY: procédure par défaut Win32.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
    added: bool,
}

impl Tray {
    pub fn new(tip: &str, hidden: bool) -> Self {
        let cls = wide("Enclave.Notification");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        // SAFETY: création fenêtre cachée titrée exactement "Enclave.Notification".
        let hwnd = unsafe {
            RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(cls.as_ptr()),
                PCWSTR(cls.as_ptr()),
                WS_POPUP,
                -32000,
                -32000,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .unwrap_or_default()
        };
        let icon = build_brand_icon(32, !system_uses_light_theme(), hidden);
        let mut tray = Self {
            hwnd,
            icon,
            added: false,
        };
        tray.add(tip);
        tray
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    fn nid(&self, tip: Option<&str>) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        if let Some(t) = tip {
            d.uFlags |= NIF_TIP;
            copy_wide(&mut d.szTip, t);
        }
        d
    }

    pub fn add(&mut self, tip: &str) {
        let d = self.nid(Some(tip));
        // SAFETY: appel Shell_NotifyIconW valide.
        unsafe {
            self.added = Shell_NotifyIconW(NIM_ADD, &d).as_bool();
        }
    }

    pub fn re_add(&mut self, tip: &str) {
        self.added = false;
        self.add(tip);
    }

    pub fn update(&mut self, tip: &str, hidden: bool) {
        let next = build_brand_icon(32, !system_uses_light_theme(), hidden);
        if !next.is_invalid() && !next.0.is_null() {
            // SAFETY: libération de l'ancien HICON.
            unsafe {
                if !self.icon.is_invalid() && !self.icon.0.is_null() {
                    let _ = DestroyIcon(self.icon);
                }
            }
            self.icon = next;
        }
        let d = self.nid(Some(tip));
        // SAFETY: mise à jour icône de notification.
        unsafe {
            let _ = Shell_NotifyIconW(if self.added { NIM_MODIFY } else { NIM_ADD }, &d);
            self.added = true;
        }
    }

    /// Notification Windows discrète (silencieuse).
    pub fn notify(&self, title: &str, text: &str) {
        if !self.added {
            return;
        }
        let mut d = self.nid(None);
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_NOSOUND | NIIF_USER;
        copy_wide(&mut d.szInfoTitle, title);
        copy_wide(&mut d.szInfo, text);
        // SAFETY: appel Shell_NotifyIconW valide.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: retrait icône, libération HICON et fenêtre cachée.
        unsafe {
            if self.added {
                let d = self.nid(None);
                let _ = Shell_NotifyIconW(NIM_DELETE, &d);
            }
            if !self.icon.is_invalid() && !self.icon.0.is_null() {
                let _ = DestroyIcon(self.icon);
            }
            if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

/// Dessine le monogramme vectoriel `E-Enclave` en BGRA pré-multiplié puis crée un `HICON`.
/// Opacité réduite à 45 % lorsque les zones sont masquées.
pub fn build_brand_icon(size: u32, dark_taskbar: bool, hidden: bool) -> HICON {
    let s = size.max(16) as i32;
    let alpha_scale = if hidden { 0.45f32 } else { 1.0f32 };
    let mut bgra = vec![0u8; (s * s * 4) as usize];

    let (fr, fg, fb) = if dark_taskbar {
        (0x63u8, 0x66u8, 0xF1u8)
    } else {
        (0x43u8, 0x38u8, 0xCAu8)
    };
    let (tr, tg, tb) = if dark_taskbar {
        (0xC7u8, 0xD2u8, 0xFEu8)
    } else {
        (0xA5u8, 0xB4u8, 0xFCu8)
    };

    let put = |buf: &mut [u8], x: i32, y: i32, r: u8, g: u8, b: u8, a: f32| {
        if x < 0 || y < 0 || x >= s || y >= s {
            return;
        }
        let idx = ((y * s + x) * 4) as usize;
        let af = (a * alpha_scale).clamp(0.0, 1.0);
        buf[idx] = (b as f32 * af) as u8;
        buf[idx + 1] = (g as f32 * af) as u8;
        buf[idx + 2] = (r as f32 * af) as u8;
        buf[idx + 3] = (af * 255.0) as u8;
    };

    for y in 0..s {
        for x in 0..s {
            let fx = x as f32 / (s - 1) as f32;
            let fy = y as f32 / (s - 1) as f32;
            let rad = 0.22;
            let dx = (fx - rad).min(1.0 - rad - fx).min(0.0).abs();
            let dy = (fy - rad).min(1.0 - rad - fy).min(0.0).abs();
            let inside = (dx * dx + dy * dy).sqrt() <= rad;
            if !inside {
                continue;
            }
            // Cadre indigo arrondi
            put(&mut bgra, x, y, fr, fg, fb, 1.0);
            // Barre verticale + 3 barres du E
            let in_stem = (0.24..0.38).contains(&fx) && (0.20..0.80).contains(&fy);
            let in_top = (0.24..0.76).contains(&fx) && (0.20..0.33).contains(&fy);
            let in_mid = (0.24..0.64).contains(&fx) && (0.435..0.565).contains(&fy);
            let in_bot = (0.24..0.76).contains(&fx) && (0.67..0.80).contains(&fy);
            if in_stem || in_top || in_mid || in_bot {
                put(&mut bgra, x, y, tr, tg, tb, 1.0);
            }
        }
    }

    // SAFETY: création HICON à partir d'un DIB 32bpp BGRA + masque 1bpp vide.
    unsafe {
        let hdc = GetDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: s,
                biHeight: -s,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let color = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, hdc);
        let Ok(color_bmp) = color else {
            return HICON::default();
        };
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        }
        let mask_bytes = vec![0u8; (((s + 15) / 16) * 2 * s) as usize];
        let mask_bmp = CreateBitmap(s, s, 1, 1, Some(mask_bytes.as_ptr() as *const c_void));
        let info = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let hicon = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(color_bmp.into());
        let _ = DeleteObject(mask_bmp.into());
        hicon
    }
}
