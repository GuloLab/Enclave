//! Fenêtre `Enclave.Draft` : rectangle dessiné sur le bureau nu avec 4 boutons de création
//! (Zone classique, Dossier, Recherche, Panier) et fermeture automatique après 6 s.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use enclave_core::BoxRect;
use enclave_shell::native::set_rounded_corners;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetClientRect,
    GetWindowLongPtrW, HWND_TOPMOST, KillTimer, PostMessageW, RegisterClassW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WM_CLOSE, WM_DESTROY, WM_GETOBJECT, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::PCWSTR;

use crate::d2d::{D2dEngine, Surface, draw_round_rect, draw_text, fill_round_rect};
use crate::events::{UiEvent, post_event};
use crate::strings::t;
use crate::theme::Palette;
use crate::uia::{SharedUia, UiaChild, UiaSnapshot, handle_wm_getobject};

struct DraftState {
    engine: Rc<D2dEngine>,
    surface: Surface,
    pal: Palette,
    rect: BoxRect,
    preview: bool,
    hover: Option<usize>,
    uia: SharedUia,
}

fn draft_labels() -> [&'static str; 4] {
    [
        t("CreateHere"),
        t("MenuNewFolder"),
        t("MenuNewSmart"),
        t("MenuNewBasket"),
    ]
}

fn rebuild_draft_uia(st: &DraftState, hwnd: isize) {
    let mut children = Vec::new();
    if !st.preview {
        let rects = button_rects(st.surface.w as f32, st.surface.h as f32);
        let labels = draft_labels();
        let rect = st.rect;
        for (i, br) in rects.iter().enumerate() {
            let name = labels[i].to_string();
            let k = i as u8;
            children.push(UiaChild {
                name,
                help_text: String::new(),
                is_button: true,
                rect_rel: [
                    br.left as f64,
                    br.top as f64,
                    (br.right - br.left) as f64,
                    (br.bottom - br.top) as f64,
                ],
                selected: false,
                on_select: None,
                on_invoke: Some(Arc::new(move || {
                    // SAFETY: masquage immédiat puis fermeture asynchrone de la fenêtre draft.
                    unsafe {
                        let h = HWND(hwnd as *mut std::ffi::c_void);
                        let _ = ShowWindow(h, SW_HIDE);
                        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                    post_event(UiEvent::DraftPick { kind: k, rect });
                })),
            });
        }
    }
    let mut uia = st.uia.lock().unwrap();
    uia.hwnd = hwnd;
    uia.title = t("CreateHere").to_string();
    uia.children = children;
}

const TIMER_DISMISS: usize = 1;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.Draft");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(draft_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    // SAFETY: enregistrement classe Win32.
    unsafe {
        RegisterClassW(&wc);
    }
    cls
}

pub struct DraftWindow {
    hwnd: HWND,
    state: Rc<RefCell<DraftState>>,
}

impl DraftWindow {
    pub fn show(engine: Rc<D2dEngine>, pal: Palette, rect: BoxRect, preview: bool) -> Option<Self> {
        let cls = ensure_class();
        let w = rect.w.max(if preview { 8.0 } else { 220.0 }) as i32;
        let h = rect.h.max(if preview { 8.0 } else { 112.0 }) as i32;
        let surface = Surface::new(&engine, w as u32, h as u32).ok()?;
        let uia: SharedUia = Arc::new(Mutex::new(UiaSnapshot {
            hwnd: 0,
            title: t("CreateHere").to_string(),
            children: Vec::new(),
        }));
        let state = Rc::new(RefCell::new(DraftState {
            engine,
            surface,
            pal,
            rect,
            preview,
            hover: None,
            uia,
        }));
        let raw_ptr = Rc::into_raw(state.clone());
        let title = wide(t("CreateHere"));
        // SAFETY: création fenêtre popup outil au-dessus du bureau.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                rect.x as i32,
                rect.y as i32,
                w,
                h,
                None,
                None,
                None,
                None,
            )
            .ok()?
        };
        // SAFETY: association état et timers Win32.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_ptr as isize);
            set_rounded_corners(hwnd);
            rebuild_draft_uia(&state.borrow(), hwnd.0 as isize);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            if !preview {
                SetTimer(Some(hwnd), TIMER_DISMISS, 6000, None);
            }
        }
        Some(Self { hwnd, state })
    }

    pub fn update_preview(&self, rect: BoxRect) {
        let mut st = self.state.borrow_mut();
        st.rect = rect;
        st.preview = true;
        let w = rect.w.max(8.0) as i32;
        let h = rect.h.max(8.0) as i32;
        let eng = st.engine.clone();
        let _ = st.surface.ensure_size(&eng, w as u32, h as u32);
        // SAFETY: déplacement fenêtre aperçu sans activation.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                rect.x as i32,
                rect.y as i32,
                w,
                h,
                SWP_NOACTIVATE,
            );
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn switch_to_buttons(&self, rect: BoxRect) {
        let mut st = self.state.borrow_mut();
        st.rect = rect;
        st.preview = false;
        let w = rect.w.max(240.0) as i32;
        let h = rect.h.max(120.0) as i32;
        let eng = st.engine.clone();
        let _ = st.surface.ensure_size(&eng, w as u32, h as u32);
        rebuild_draft_uia(&st, self.hwnd.0 as isize);
        // SAFETY: affichage boutons + timer d'auto-fermeture 6 s.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                rect.x as i32,
                rect.y as i32,
                w,
                h,
                SWP_NOACTIVATE,
            );
            SetTimer(Some(self.hwnd), TIMER_DISMISS, 6000, None);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
}

impl Drop for DraftWindow {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction fenêtre propre.
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_DISMISS);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn button_rects(w: f32, h: f32) -> [D2D_RECT_F; 4] {
    let pad = 8.0;
    let gap = 6.0;
    let bw = ((w - pad * 2.0 - gap) / 2.0).max(40.0);
    let bh = ((h - pad * 2.0 - gap) / 2.0).max(28.0);
    [
        D2D_RECT_F {
            left: pad,
            top: pad,
            right: pad + bw,
            bottom: pad + bh,
        },
        D2D_RECT_F {
            left: pad + bw + gap,
            top: pad,
            right: pad + bw * 2.0 + gap,
            bottom: pad + bh,
        },
        D2D_RECT_F {
            left: pad,
            top: pad + bh + gap,
            right: pad + bw,
            bottom: pad + bh * 2.0 + gap,
        },
        D2D_RECT_F {
            left: pad + bw + gap,
            top: pad + bh + gap,
            right: pad + bw * 2.0 + gap,
            bottom: pad + bh * 2.0 + gap,
        },
    ]
}

unsafe extern "system" fn draft_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<DraftState>> stocké dans GWLP_USERDATA.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<DraftState> };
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
        WM_TIMER if wparam.0 == TIMER_DISMISS => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_DISMISS);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut st = st_ref.borrow_mut();
            if !st.preview {
                let rects = button_rects(st.surface.w as f32, st.surface.h as f32);
                let hit = rects
                    .iter()
                    .position(|r| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom);
                if hit != st.hover {
                    st.hover = hit;
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let (kind, rect) = {
                let st = st_ref.borrow();
                if st.preview {
                    return LRESULT(0);
                }
                let rects = button_rects(st.surface.w as f32, st.surface.h as f32);
                let hit = rects
                    .iter()
                    .position(|r| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom);
                (hit, st.rect)
            };
            if let Some(k) = kind {
                post_event(UiEvent::DraftPick {
                    kind: k as u8,
                    rect,
                });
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
            let mut rc = windows::Win32::Foundation::RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut rc);
            }
            let mut st = st_ref.borrow_mut();
            let w = (rc.right - rc.left).max(1) as f32;
            let h = (rc.bottom - rc.top).max(1) as f32;
            let pal = st.pal;
            let full = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: w,
                bottom: h,
            };
            let labels = draft_labels();
            let fmt = st
                .engine
                .text_format("Segoe UI", 12.0, true, false, true, 1, true)
                .ok();
            let rt = st.surface.rt.clone();
            let dashed = st.engine.dashed_stroke.clone();
            let preview = st.preview;
            let hover = st.hover;
            // SAFETY: BeginDraw/EndDraw appariés.
            unsafe {
                rt.BeginDraw();
                rt.Clear(Some(&pal.zone_body_scrim.to_d2d()));
                if preview {
                    draw_round_rect(&rt, full, 6.0, pal.accent, 2.0, dashed.as_ref());
                } else {
                    draw_round_rect(&rt, full, 8.0, pal.zone_active_border, 1.5, None);
                    let rects = button_rects(w, h);
                    for (i, br) in rects.iter().enumerate() {
                        let bg = if hover == Some(i) {
                            pal.accent_primary_fill
                        } else {
                            pal.card
                        };
                        let fg = if hover == Some(i) {
                            pal.on_accent
                        } else {
                            pal.text
                        };
                        fill_round_rect(&rt, *br, 5.0, bg);
                        draw_round_rect(&rt, *br, 5.0, pal.control_border, 1.0, None);
                        if let Some(ref f) = fmt {
                            let label = if labels[i].is_empty() {
                                match i {
                                    0 => "Zone",
                                    1 => "Dossier",
                                    2 => "Recherche",
                                    _ => "Panier",
                                }
                            } else {
                                labels[i]
                            };
                            draw_text(&rt, label, f, *br, fg);
                        }
                    }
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
