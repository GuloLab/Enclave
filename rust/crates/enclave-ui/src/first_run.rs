//! Assistant de premier lancement (`Enclave.FirstRun`) : aperçu miniature D2D,
//! Accepter / Ajuster (cases à cocher + renommage) / Aucune. 0 Mo de RAM une fois fermé.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use enclave_core::{Monitor, Zone};
use enclave_shell::BlurredWall;
use enclave_shell::native::{set_dark_titlebar, set_rounded_corners};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CreateWindowExW, DefWindowProcW, DestroyWindow,
    GWLP_USERDATA, GetClientRect, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    RegisterClassW, SW_SHOW, SendMessageW, SetWindowLongPtrW, ShowWindow, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_PAINT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU,
    WS_VISIBLE,
};
use windows::core::PCWSTR;

use crate::d2d::{D2dEngine, Surface, draw_miniature};
use crate::events::{UiEvent, post_event};
use crate::strings::t;
use crate::theme::Palette;

const ID_ACCEPT: usize = 100;
const ID_NONE: usize = 101;
const ID_ADJUST: usize = 102;
const ID_CHK_BASE: usize = 200;
const ID_EDT_BASE: usize = 300;

struct FirstRunState {
    engine: Rc<D2dEngine>,
    surface: Surface,
    pal: Palette,
    miniature: Vec<u8>,
    mini_w: u32,
    mini_h: u32,
    zones: Vec<Zone>,
    checks: Vec<HWND>,
    edits: Vec<HWND>,
    adjust_btn: HWND,
    finished: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.FirstRun");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(first_run_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    // SAFETY: enregistrement classe Win32.
    unsafe {
        RegisterClassW(&wc);
    }
    cls
}

pub struct FirstRunWindow {
    hwnd: HWND,
}

impl FirstRunWindow {
    pub fn show(
        engine: Rc<D2dEngine>,
        pal: Palette,
        zones: Vec<Zone>,
        monitors: &[Monitor],
        walls: &HashMap<String, BlurredWall>,
    ) -> Option<Self> {
        let cls = ensure_class();
        let mini_w = 560u32;
        let mini_h = 240u32;
        let miniature = draw_miniature(&engine, &zones, monitors, walls, mini_w, mini_h, &pal)
            .unwrap_or_else(|_| vec![0u8; (mini_w * mini_h * 4) as usize]);
        let w = 620i32;
        let h = (380 + (zones.len().min(6) as i32) * 32).min(680);
        let surface = Surface::new(&engine, w as u32, h as u32).ok()?;
        let state = Rc::new(RefCell::new(FirstRunState {
            engine,
            surface,
            pal,
            miniature,
            mini_w,
            mini_h,
            zones: zones.clone(),
            checks: Vec::new(),
            edits: Vec::new(),
            adjust_btn: HWND::default(),
            finished: false,
        }));
        let raw = Rc::into_raw(state.clone());
        let title = wide(t("FirstTitle"));
        // SAFETY: création fenêtre native de premier lancement.
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                200,
                140,
                w,
                h,
                None,
                None,
                None,
                None,
            )
            .ok()?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
            set_dark_titlebar(hwnd, pal.dark);
            set_rounded_corners(hwnd);

            let btn_cls = wide("BUTTON");
            let edt_cls = wide("EDIT");
            let mut y = 276i32;
            let mut checks = Vec::new();
            let mut edits = Vec::new();
            for (i, z) in zones.iter().take(6).enumerate() {
                let chk = CreateWindowExW(
                    Default::default(),
                    PCWSTR(btn_cls.as_ptr()),
                    PCWSTR::null(),
                    WS_CHILD | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                    24,
                    y + 2,
                    24,
                    22,
                    Some(hwnd),
                    Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                        (ID_CHK_BASE + i) as *mut _,
                    )),
                    None,
                    None,
                )
                .unwrap_or_default();
                let _ = SendMessageW(chk, BM_SETCHECK, Some(WPARAM(1)), Some(LPARAM(0)));
                let ztw = wide(&z.title);
                let edt = CreateWindowExW(
                    Default::default(),
                    PCWSTR(edt_cls.as_ptr()),
                    PCWSTR(ztw.as_ptr()),
                    WS_CHILD | windows::Win32::UI::WindowsAndMessaging::WS_BORDER,
                    54,
                    y,
                    320,
                    24,
                    Some(hwnd),
                    Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                        (ID_EDT_BASE + i) as *mut _,
                    )),
                    None,
                    None,
                )
                .unwrap_or_default();
                checks.push(chk);
                edits.push(edt);
                y += 32;
            }
            state.borrow_mut().checks = checks;
            state.borrow_mut().edits = edits;

            let by = h - 78;
            let acc_lbl = wide(t("FirstAccept"));
            let _ = CreateWindowExW(
                Default::default(),
                PCWSTR(btn_cls.as_ptr()),
                PCWSTR(acc_lbl.as_ptr()),
                WS_CHILD | WS_VISIBLE,
                24,
                by,
                160,
                32,
                Some(hwnd),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                    ID_ACCEPT as *mut _,
                )),
                None,
                None,
            );
            let adj_lbl = wide(t("FirstAdjust"));
            let adj_btn = CreateWindowExW(
                Default::default(),
                PCWSTR(btn_cls.as_ptr()),
                PCWSTR(adj_lbl.as_ptr()),
                WS_CHILD | WS_VISIBLE,
                194,
                by,
                130,
                32,
                Some(hwnd),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                    ID_ADJUST as *mut _,
                )),
                None,
                None,
            )
            .unwrap_or_default();
            state.borrow_mut().adjust_btn = adj_btn;
            let none_lbl = wide(t("FirstNone"));
            let _ = CreateWindowExW(
                Default::default(),
                PCWSTR(btn_cls.as_ptr()),
                PCWSTR(none_lbl.as_ptr()),
                WS_CHILD | WS_VISIBLE,
                334,
                by,
                240,
                32,
                Some(hwnd),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                    ID_NONE as *mut _,
                )),
                None,
                None,
            );

            let _ = ShowWindow(hwnd, SW_SHOW);
            hwnd
        };
        Some(Self { hwnd })
    }
}

impl Drop for FirstRunWindow {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction fenêtre FirstRun -> 0 Mo RAM.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn first_run_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<FirstRunState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<FirstRunState> };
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
            if !st_ref.borrow().finished {
                st_ref.borrow_mut().finished = true;
                post_event(UiEvent::FirstRunFinish { zones: None });
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if id == ID_ACCEPT {
                let chosen = {
                    let mut st = st_ref.borrow_mut();
                    st.finished = true;
                    let mut out = Vec::new();
                    for (i, z) in st.zones.iter().enumerate() {
                        if let (Some(&chk), Some(&edt)) = (st.checks.get(i), st.edits.get(i)) {
                            let on = unsafe { SendMessageW(chk, BM_GETCHECK, None, None).0 != 0 };
                            if on || z.is_inbox {
                                let mut nz = z.clone();
                                let len = unsafe { GetWindowTextLengthW(edt) };
                                let mut buf = vec![0u16; len.max(0) as usize + 1];
                                let n = unsafe { GetWindowTextW(edt, &mut buf) };
                                let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                                if !title.trim().is_empty() {
                                    nz.title = title.trim().to_string();
                                }
                                out.push(nz);
                            }
                        } else {
                            out.push(z.clone());
                        }
                    }
                    out
                };
                post_event(UiEvent::FirstRunFinish {
                    zones: Some(chosen),
                });
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            } else if id == ID_ADJUST {
                let st = st_ref.borrow();
                unsafe {
                    for &c in &st.checks {
                        let _ = ShowWindow(c, SW_SHOW);
                    }
                    for &e in &st.edits {
                        let _ = ShowWindow(e, SW_SHOW);
                    }
                    let _ = ShowWindow(
                        st.adjust_btn,
                        windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
                    );
                }
            } else if id == ID_NONE {
                st_ref.borrow_mut().finished = true;
                post_event(UiEvent::FirstRunFinish { zones: None });
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: BeginPaint/EndPaint appariés.
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut rc);
            }
            let mut st = st_ref.borrow_mut();
            let w = (rc.right - rc.left).max(1) as u32;
            let h = (rc.bottom - rc.top).max(1) as u32;
            let eng = st.engine.clone();
            let _ = st.surface.ensure_size(&eng, w, h);
            let rt = st.surface.rt.clone();
            let pal = st.pal;
            let mini = st
                .engine
                .bitmap_from_bgra(&rt, st.mini_w, st.mini_h, &st.miniature)
                .ok();
            // SAFETY: BeginDraw/EndDraw appariés.
            unsafe {
                rt.BeginDraw();
                rt.Clear(Some(&pal.window.to_d2d()));
                if let Some(bmp) = mini {
                    let mr = D2D_RECT_F {
                        left: 24.0,
                        top: 20.0,
                        right: 24.0 + st.mini_w as f32,
                        bottom: 20.0 + st.mini_h as f32,
                    };
                    rt.DrawBitmap(
                        &bmp,
                        Some(&mr),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
                let _ = rt.EndDraw(None, None);
            }
            let _ = st.surface.present(hdc, None);
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
