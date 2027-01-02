//! Éditeur de zone intelligente (`Enclave.Query`) : titre (masqué si zone discrète),
//! dossier (`IFileOpenDialog(FOS_PICKFOLDERS)`), sous-dossiers, filtre extension/nom/jours/taille.

use std::cell::RefCell;
use std::rc::Rc;

use enclave_core::{Filter, Zone};
use enclave_shell::native::{guard_window, set_dark_titlebar, set_rounded_corners};
use uuid::Uuid;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CreateWindowExW, DefWindowProcW, DestroyWindow,
    GWLP_USERDATA, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU, RegisterClassW,
    SW_SHOW, SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU,
    WS_VISIBLE,
};
use windows::core::PCWSTR;

use crate::events::{UiEvent, post_event};
use crate::strings::fmt;
use crate::theme::Palette;

const ID_PICK_FOLDER: usize = 10;
const ID_SAVE: usize = 11;
const ID_CANCEL: usize = 12;

struct QueryState {
    zone_id: Uuid,
    edt_title: HWND,
    edt_folder: HWND,
    chk_deep: HWND,
    edt_ext: HWND,
    edt_name: HWND,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn get_text(h: HWND) -> String {
    // SAFETY: lecture du texte du contrôle EDIT enfant.
    unsafe {
        let len = GetWindowTextLengthW(h);
        let mut buf = vec![0u16; len.max(0) as usize + 1];
        let n = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.Query");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(query_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(
            (windows::Win32::Graphics::Gdi::COLOR_WINDOW.0 + 1) as *mut _,
        ),
        ..Default::default()
    };
    // SAFETY: enregistrement classe Win32.
    unsafe {
        RegisterClassW(&wc);
    }
    cls
}

pub struct QueryWindow {
    hwnd: HWND,
    zone_id: Uuid,
}

impl QueryWindow {
    pub fn show(pal: Palette, zone: &Zone) -> Option<Self> {
        let cls = ensure_class();
        let q = zone.query.clone().unwrap_or_default();
        let f = q.filter.unwrap_or_default();
        let win_title = if zone.private {
            "Recherche".to_string()
        } else {
            fmt("QueryTitle", &[&zone.title])
        };
        let title_w = wide(&win_title);
        // SAFETY: création fenêtre éditeur de recherche.
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                260,
                180,
                460,
                290,
                None,
                None,
                None,
                None,
            )
            .ok()?;
            set_dark_titlebar(hwnd, pal.dark);
            set_rounded_corners(hwnd);
            let sta = wide("STATIC");
            let edt = wide("EDIT");
            let btn = wide("BUTTON");
            let mk = |c: &[u16], text: &str, st: WINDOW_STYLE, x, y, w, h, id: usize| {
                let tw = wide(text);
                CreateWindowExW(
                    Default::default(),
                    PCWSTR(c.as_ptr()),
                    PCWSTR(tw.as_ptr()),
                    WS_CHILD | WS_VISIBLE | st,
                    x,
                    y,
                    w,
                    h,
                    Some(hwnd),
                    Some(HMENU(id as *mut _)),
                    None,
                    None,
                )
                .unwrap_or_default()
            };
            let _ = mk(&sta, "Titre", WINDOW_STYLE(0), 16, 16, 90, 22, 0);
            let edt_title = mk(&edt, &zone.title, WS_BORDER, 114, 14, 316, 24, 0);
            let _ = mk(&sta, "Dossier", WINDOW_STYLE(0), 16, 52, 90, 22, 0);
            let edt_folder = mk(
                &edt,
                q.folder.as_deref().unwrap_or(""),
                WS_BORDER,
                114,
                50,
                226,
                24,
                0,
            );
            let _ = mk(
                &btn,
                "Parcourir…",
                WINDOW_STYLE(0),
                348,
                49,
                82,
                26,
                ID_PICK_FOLDER,
            );
            let chk_deep = mk(
                &btn,
                "Inclure les sous-dossiers",
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                114,
                84,
                240,
                24,
                0,
            );
            let _ = SendMessageW(
                chk_deep,
                BM_SETCHECK,
                Some(WPARAM(usize::from(q.deep))),
                Some(LPARAM(0)),
            );
            let _ = mk(&sta, "Extensions", WINDOW_STYLE(0), 16, 122, 90, 22, 0);
            let edt_ext = mk(&edt, &f.extensions, WS_BORDER, 114, 120, 316, 24, 0);
            let _ = mk(&sta, "Nom contient", WINDOW_STYLE(0), 16, 158, 90, 22, 0);
            let edt_name = mk(&edt, &f.name, WS_BORDER, 114, 156, 316, 24, 0);
            let _ = mk(
                &btn,
                "Enregistrer",
                WINDOW_STYLE(0),
                210,
                206,
                108,
                30,
                ID_SAVE,
            );
            let _ = mk(
                &btn,
                "Annuler",
                WINDOW_STYLE(0),
                326,
                206,
                104,
                30,
                ID_CANCEL,
            );

            let state = Rc::new(RefCell::new(QueryState {
                zone_id: zone.id,
                edt_title,
                edt_folder,
                chk_deep,
                edt_ext,
                edt_name,
            }));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::into_raw(state) as isize);
            if zone.private {
                let _ = guard_window(hwnd, true);
            }
            let _ = ShowWindow(hwnd, SW_SHOW);
            hwnd
        };
        Some(Self {
            hwnd,
            zone_id: zone.id,
        })
    }

    pub fn zone_id(&self) -> Uuid {
        self.zone_id
    }

    pub fn set_private(&self, private: bool, title: &str) {
        let _ = guard_window(self.hwnd, private);
        let win_title = if private {
            "Recherche".to_string()
        } else {
            fmt("QueryTitle", &[title])
        };
        let tw = wide(&win_title);
        // SAFETY: hwnd valide du thread UI.
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(tw.as_ptr()));
        }
    }
}

impl Drop for QueryWindow {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction fenêtre QueryWindow.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn pick_folder(owner: HWND) -> Option<String> {
    // SAFETY: dialogue COM natif FOS_PICKFOLDERS.
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let opts = dlg.GetOptions().ok()?;
        dlg.SetOptions(opts | FOS_PICKFOLDERS).ok()?;
        if dlg.Show(Some(owner)).is_err() {
            return None;
        }
        let item = dlg.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

unsafe extern "system" fn query_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<QueryState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<QueryState> };
    if msg == WM_DESTROY {
        if !ptr.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Rc::from_raw(ptr));
            }
        }
        return LRESULT(0);
    }
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let st_ref = unsafe { &*ptr };
    match msg {
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            match id {
                ID_PICK_FOLDER => {
                    if let Some(dir) = pick_folder(hwnd) {
                        let dw = wide(&dir);
                        unsafe {
                            let _ = SetWindowTextW(st_ref.borrow().edt_folder, PCWSTR(dw.as_ptr()));
                        }
                    }
                }
                ID_SAVE => {
                    let st = st_ref.borrow();
                    let deep = unsafe { SendMessageW(st.chk_deep, BM_GETCHECK, None, None).0 != 0 };
                    post_event(UiEvent::QuerySave {
                        zone_id: st.zone_id,
                        title: get_text(st.edt_title),
                        folder: get_text(st.edt_folder),
                        deep,
                        filter: Filter {
                            extensions: get_text(st.edt_ext),
                            name: get_text(st.edt_name),
                            ..Default::default()
                        },
                    });
                    drop(st);
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                ID_CANCEL => unsafe {
                    let _ = DestroyWindow(hwnd);
                },
                _ => {}
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
