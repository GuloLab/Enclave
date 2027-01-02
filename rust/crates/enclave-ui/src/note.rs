//! Fenêtre `Enclave.Note` : notification, proposition de règle ou carte « Pourquoi est-ce ici ? »
//! avec bouton d'action optionnel (`Voir la règle`), auto-fermeture 20 s et fermeture par `Échap`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use enclave_core::Rule;
use enclave_shell::native::{guard_window, set_rounded_corners};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetClientRect,
    GetForegroundWindow, GetWindowLongPtrW, IsWindow, KillTimer, PostMessageW, RegisterClassW,
    SW_SHOW, SW_SHOWNOACTIVATE, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow,
    WM_ACTIVATE, WM_CLOSE, WM_DESTROY, WM_GETOBJECT, WM_KEYDOWN, WM_LBUTTONUP, WM_PAINT, WM_TIMER,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::PCWSTR;

use crate::d2d::{D2dEngine, Surface, draw_round_rect, draw_text, fill_round_rect};
use crate::events::{UiEvent, post_event};
use crate::strings::t;
use crate::theme::Palette;
use crate::uia::{SharedUia, UiaChild, UiaSnapshot, handle_wm_getobject};

const TIMER_CLOSE: usize = 2;

struct NoteState {
    engine: Rc<D2dEngine>,
    surface: Surface,
    pal: Palette,
    text: String,
    rule: Option<Rule>,
    action: Option<(String, UiEvent)>,
    offer: bool,
    prev_fg: isize,
    uia: SharedUia,
}

fn rebuild_note_uia(st: &NoteState, hwnd: isize) {
    let mut children = Vec::new();
    if let Some(ref r) = st.rule {
        let r_yes = r.clone();
        children.push(UiaChild {
            name: t("LearnYes").to_string(),
            help_text: String::new(),
            is_button: true,
            rect_rel: [14.0, 76.0, 158.0, 30.0],
            selected: false,
            on_select: None,
            on_invoke: Some(Arc::new(move || {
                post_event(UiEvent::NoteOfferAnswer {
                    rule: r_yes.clone(),
                    accept: true,
                });
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd as *mut std::ffi::c_void)),
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            })),
        });
        let r_no = r.clone();
        children.push(UiaChild {
            name: t("LearnNo").to_string(),
            help_text: String::new(),
            is_button: true,
            rect_rel: [184.0, 76.0, 162.0, 30.0],
            selected: false,
            on_select: None,
            on_invoke: Some(Arc::new(move || {
                post_event(UiEvent::NoteOfferAnswer {
                    rule: r_no.clone(),
                    accept: false,
                });
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd as *mut std::ffi::c_void)),
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            })),
        });
    } else if let Some((ref label, ref ev)) = st.action {
        let ev_c = ev.clone();
        children.push(UiaChild {
            name: label.clone(),
            help_text: String::new(),
            is_button: true,
            rect_rel: [14.0, 76.0, 158.0, 30.0],
            selected: false,
            on_select: None,
            on_invoke: Some(Arc::new(move || {
                post_event(ev_c.clone());
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd as *mut std::ffi::c_void)),
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            })),
        });
    }
    let mut uia = st.uia.lock().unwrap();
    uia.hwnd = hwnd;
    uia.title = st.text.clone();
    uia.children = children;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.Note");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(note_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    // SAFETY: enregistrement classe Win32.
    unsafe {
        RegisterClassW(&wc);
    }
    cls
}

pub struct NoteWindow {
    hwnd: HWND,
}

impl NoteWindow {
    pub fn show(
        engine: Rc<D2dEngine>,
        pal: Palette,
        text: String,
        rule: Option<Rule>,
        x: i32,
        y: i32,
        secret: bool,
    ) -> Option<Self> {
        Self::show_with_action(engine, pal, text, rule, None, x, y, secret)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show_with_action(
        engine: Rc<D2dEngine>,
        pal: Palette,
        text: String,
        rule: Option<Rule>,
        action: Option<(String, UiEvent)>,
        x: i32,
        y: i32,
        secret: bool,
    ) -> Option<Self> {
        let cls = ensure_class();
        let w = 360i32;
        let has_buttons = rule.is_some() || action.is_some();
        let h = if has_buttons { 118i32 } else { 76i32 };
        let surface = Surface::new(&engine, w as u32, h as u32).ok()?;
        let offer = rule.is_some();
        let prev_fg = if offer {
            0
        } else {
            // SAFETY: mémorise la fenêtre active pour lui rendre le clavier sur Échap.
            unsafe { GetForegroundWindow().0 as isize }
        };
        let uia: SharedUia = Arc::new(Mutex::new(UiaSnapshot {
            hwnd: 0,
            title: text.clone(),
            children: Vec::new(),
        }));
        let win_title = wide(&text);
        let state = Rc::new(RefCell::new(NoteState {
            engine,
            surface,
            pal,
            text,
            rule,
            action,
            offer,
            prev_fg,
            uia,
        }));
        let raw = Rc::into_raw(state.clone());
        // SAFETY: création fenêtre popup (activée seulement si `!offer`).
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                PCWSTR(cls.as_ptr()),
                PCWSTR(win_title.as_ptr()),
                WS_POPUP,
                x - w - 16,
                y - h - 16,
                w,
                h,
                None,
                None,
                None,
                None,
            )
            .ok()?
        };
        // SAFETY: guard_window appliqué avant affichage si secret.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
            set_rounded_corners(hwnd);
            rebuild_note_uia(&state.borrow(), hwnd.0 as isize);
            if secret {
                let _ = guard_window(hwnd, true);
            }
            if offer {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                SetTimer(Some(hwnd), TIMER_CLOSE, 20_000, None);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        Some(Self { hwnd })
    }
}

impl Drop for NoteWindow {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction fenêtre note.
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_CLOSE);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn note_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<NoteState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<NoteState> };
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
        WM_GETOBJECT => {
            let uia = st_ref.borrow().uia.clone();
            if let Some(r) = handle_wm_getobject(hwnd, wparam, lparam, &uia) {
                return r;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let inactive = (wparam.0 & 0xFFFF) == 0;
            let should_close = inactive && !st_ref.borrow().offer;
            if should_close {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == 0x1B => {
            let (offer, prev) = {
                let st = st_ref.borrow();
                (st.offer, st.prev_fg)
            };
            unsafe {
                let _ = DestroyWindow(hwnd);
                if !offer && prev != 0 {
                    let ph = HWND(prev as *mut std::ffi::c_void);
                    if IsWindow(Some(ph)).as_bool() {
                        let _ = SetForegroundWindow(ph);
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let (rule, action) = {
                let st = st_ref.borrow();
                (st.rule.clone(), st.action.clone())
            };
            if y >= 74.0 {
                if let Some(r) = rule {
                    let accept = x < 180.0;
                    post_event(UiEvent::NoteOfferAnswer { rule: r, accept });
                } else if let Some((_, ev)) = action
                    && x < 180.0
                {
                    post_event(ev);
                }
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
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
            let w = (rc.right - rc.left).max(1) as f32;
            let h = (rc.bottom - rc.top).max(1) as f32;
            let pal = st.pal;
            let text = st.text.clone();
            let has_rule = st.rule.is_some();
            let action_label = st.action.as_ref().map(|(l, _)| l.clone());
            let has_buttons = has_rule || action_label.is_some();
            let fmt = st
                .engine
                .text_format("Segoe UI", 12.5, false, false, true, 0, true)
                .ok();
            let btn_fmt = st
                .engine
                .text_format("Segoe UI", 12.0, true, false, false, 1, true)
                .ok();
            let rt = st.surface.rt.clone();
            // SAFETY: BeginDraw/EndDraw appariés.
            unsafe {
                rt.BeginDraw();
                rt.Clear(Some(&pal.card.to_d2d()));
                draw_round_rect(
                    &rt,
                    D2D_RECT_F {
                        left: 0.5,
                        top: 0.5,
                        right: w - 0.5,
                        bottom: h - 0.5,
                    },
                    8.0,
                    pal.accent,
                    1.2,
                    None,
                );
                if let Some(ref f) = fmt {
                    draw_text(
                        &rt,
                        &text,
                        f,
                        D2D_RECT_F {
                            left: 14.0,
                            top: 8.0,
                            right: w - 14.0,
                            bottom: if has_buttons { 70.0 } else { h - 8.0 },
                        },
                        pal.text,
                    );
                }
                if has_rule && let Some(ref bf) = btn_fmt {
                    let yes = D2D_RECT_F {
                        left: 14.0,
                        top: 76.0,
                        right: 172.0,
                        bottom: 106.0,
                    };
                    let no = D2D_RECT_F {
                        left: 184.0,
                        top: 76.0,
                        right: w - 14.0,
                        bottom: 106.0,
                    };
                    fill_round_rect(&rt, yes, 5.0, pal.accent_primary_fill);
                    draw_text(&rt, t("LearnYes"), bf, yes, pal.on_accent);
                    fill_round_rect(&rt, no, 5.0, pal.subtle);
                    draw_round_rect(&rt, no, 5.0, pal.control_border, 1.0, None);
                    draw_text(&rt, t("LearnNo"), bf, no, pal.text);
                } else if let (Some(lbl), Some(bf)) = (action_label, btn_fmt.as_ref()) {
                    let act_r = D2D_RECT_F {
                        left: 14.0,
                        top: 76.0,
                        right: 172.0,
                        bottom: 106.0,
                    };
                    fill_round_rect(&rt, act_r, 5.0, pal.accent_primary_fill);
                    draw_text(&rt, &lbl, bf, act_r, pal.on_accent);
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
