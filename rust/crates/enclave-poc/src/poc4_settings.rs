//! PoC 4 : Fenêtre native `Enclave.Settings` titrée `"Réglages"` (EDIT natif, bouton `"Enregistrer"`,
//! `WDA_EXCLUDEFROMCAPTURE`, UIA complet, libération propre à la fermeture).

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    ES_AUTOHSCROLL, GetMessageW, PostQuitMessage, RegisterClassW, SW_SHOW,
    SetWindowDisplayAffinity, ShowWindow, TranslateMessage, WINDOW_DISPLAY_AFFINITY, WM_CLOSE,
    WM_DESTROY, WNDCLASSW, WS_BORDER, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::PCWSTR;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn settings_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE | WM_DESTROY => {
            // SAFETY: sortie propre de la boucle UI.
            unsafe {
                let _ = DestroyWindow(hwnd);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn run_poc4() {
    // SAFETY: création d'une fenêtre Settings native avec contrôles Win32 standards (UIA gratuit).
    unsafe {
        let cls = wide("Enclave.Settings");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(settings_proc),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let title = wide("Réglages");
        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            100,
            100,
            640,
            480,
            None,
            None,
            None,
            None,
        )
        .expect("settings hwnd");
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(20),
            &dark as *const _ as *const c_void,
            4,
        );
        let _ = SetWindowDisplayAffinity(hwnd, WINDOW_DISPLAY_AFFINITY(0x11));

        let edit_cls = wide("EDIT");
        let edit_name = wide("Nom de la disposition");
        let _edit = CreateWindowExW(
            Default::default(),
            PCWSTR(edit_cls.as_ptr()),
            PCWSTR(edit_name.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | WS_TABSTOP
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            24,
            24,
            260,
            30,
            Some(hwnd),
            None,
            None,
            None,
        );
        let btn_cls = wide("BUTTON");
        let btn_name = wide("Enregistrer");
        let _btn = CreateWindowExW(
            Default::default(),
            PCWSTR(btn_cls.as_ptr()),
            PCWSTR(btn_name.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            300,
            24,
            120,
            30,
            Some(hwnd),
            None,
            None,
            None,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
