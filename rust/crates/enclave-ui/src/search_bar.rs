//! Barre de recherche globale `Enclave.SearchBar` (560 DIP, `EDIT` sous-classé,
//! 8 premiers résultats avec surlignage `Search::marks`, UIA `ListItem`, protection capture dynamique).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use enclave_core::{BoxRect, Search};
use enclave_shell::native::{guard_window, set_rounded_corners};
use uuid::Uuid;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, EndPaint, FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION,
    FONT_QUALITY, InvalidateRect, PAINTSTRUCT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, GWLP_USERDATA,
    GWLP_WNDPROC, GetClientRect, GetParent, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, HWND_TOPMOST, RegisterClassW, SW_HIDE, SW_SHOW,
    SWP_NOMOVE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, WM_COMMAND, WM_DESTROY, WM_GETOBJECT, WM_KEYDOWN, WM_KILLFOCUS,
    WM_LBUTTONUP, WM_PAINT, WM_SETFONT, WNDCLASSW, WNDPROC, WS_CHILD, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::PCWSTR;

use crate::d2d::{D2dEngine, Surface, draw_round_rect, draw_text, fill_rect, fill_round_rect};
use crate::events::{UiEvent, post_event};
use crate::strings::t;
use crate::theme::Palette;
use crate::uia::{SharedUia, UiaChild, UiaSnapshot, handle_wm_getobject};

const EN_CHANGE: u32 = 0x0300;
const ROW_H: f32 = 38.0;
const HEADER_H: f32 = 46.0;
const WIDTH_DIP: f32 = 560.0;

#[derive(Clone)]
pub struct SearchHit {
    pub zone_id: Uuid,
    pub zone_title: String,
    pub key: String,
    pub name: String,
    pub private: bool,
}

struct SearchState {
    engine: Rc<D2dEngine>,
    surface: Surface,
    pal: Palette,
    scale: f32,
    edit: HWND,
    query: String,
    hits: Vec<SearchHit>,
    selected: usize,
    uia: SharedUia,
    guarded: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.SearchBar");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(search_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    // SAFETY: enregistrement classe Win32.
    unsafe {
        RegisterClassW(&wc);
    }
    cls
}

static ORIG_EDIT_PROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN && matches!(wparam.0 as u32, 0x1B | 0x0D | 0x26 | 0x28) {
        // SAFETY: redirige Esc/Entrée/Flèches vers la fenêtre SearchBar parente.
        unsafe {
            if let Ok(parent) = GetParent(hwnd) {
                let _ = SendMessageW(parent, WM_KEYDOWN, Some(wparam), Some(lparam));
                return LRESULT(0);
            }
        }
    }
    if msg == WM_KILLFOCUS {
        // SAFETY: ne ferme la recherche que si le focus va au voile Peek (`Static`)
        // ou quitte le processus Enclave (laisse le menu contextuel d'une zone ouvert).
        unsafe {
            let new_focus = HWND(wparam.0 as *mut std::ffi::c_void);
            if !new_focus.is_invalid() && !new_focus.0.is_null() {
                let cls = enclave_shell::native::class_name(new_focus);
                let title = enclave_shell::native::window_text(new_focus);
                let is_backdrop = cls == "Static" || title == "Enclave.Voile";
                let mut pid = 0u32;
                GetWindowThreadProcessId(new_focus, Some(&mut pid));
                if pid == std::process::id() && !is_backdrop {
                    return CallWindowProcW(
                        std::mem::transmute::<isize, WNDPROC>(
                            ORIG_EDIT_PROC.load(std::sync::atomic::Ordering::Relaxed),
                        ),
                        hwnd,
                        msg,
                        wparam,
                        lparam,
                    );
                }
            }
            if let Ok(parent) = GetParent(hwnd)
                && new_focus != parent
                && new_focus != hwnd
            {
                post_event(UiEvent::SearchClose);
            }
        }
    }
    let orig = ORIG_EDIT_PROC.load(std::sync::atomic::Ordering::Relaxed);
    if orig != 0 {
        // SAFETY: transmutation du pointeur WNDPROC d'origine du contrôle EDIT.
        unsafe {
            let f: WNDPROC = std::mem::transmute(orig);
            return CallWindowProcW(f, hwnd, msg, wparam, lparam);
        }
    }
    // SAFETY: fallback DefWindowProcW.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub struct SearchBar {
    hwnd: HWND,
    state: Rc<RefCell<SearchState>>,
}

impl SearchBar {
    pub fn new(engine: Rc<D2dEngine>, pal: Palette) -> Option<Self> {
        let cls = ensure_class();
        let w = WIDTH_DIP as i32;
        let h = HEADER_H as i32;
        let surface = Surface::new(&engine, w as u32, h as u32).ok()?;
        let uia: SharedUia = Arc::new(Mutex::new(UiaSnapshot {
            hwnd: 0,
            title: t("PeekTitle").to_string(),
            children: Vec::new(),
        }));
        let state = Rc::new(RefCell::new(SearchState {
            engine,
            surface,
            pal,
            scale: 1.0,
            edit: HWND::default(),
            query: String::new(),
            hits: Vec::new(),
            selected: 0,
            uia,
            guarded: false,
        }));
        let raw = Rc::into_raw(state.clone());
        let title = wide(t("PeekTitle"));
        // SAFETY: création fenêtre popup + champ EDIT enfant.
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                0,
                0,
                w,
                h,
                None,
                None,
                None,
                None,
            )
            .ok()?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
            set_rounded_corners(hwnd);
            let edit_cls = wide("EDIT");
            let edit = CreateWindowExW(
                Default::default(),
                PCWSTR(edit_cls.as_ptr()),
                PCWSTR::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                16,
                11,
                w - 32,
                24,
                Some(hwnd),
                None,
                None,
                None,
            )
            .unwrap_or_default();
            let font_name = wide("Segoe UI");
            let hfont = CreateFontW(
                -15,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                FONT_CHARSET(0),
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(0),
                0,
                PCWSTR(font_name.as_ptr()),
            );
            let _ = SendMessageW(
                edit,
                WM_SETFONT,
                Some(WPARAM(hfont.0 as usize)),
                Some(LPARAM(1)),
            );
            let prev =
                SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_subclass_proc as *const () as isize);
            if prev != 0 && ORIG_EDIT_PROC.load(std::sync::atomic::Ordering::Relaxed) == 0 {
                ORIG_EDIT_PROC.store(prev, std::sync::atomic::Ordering::Relaxed);
            }
            state.borrow_mut().edit = edit;
            state.borrow().uia.lock().unwrap().hwnd = hwnd.0 as isize;
            hwnd
        };
        Some(Self { hwnd, state })
    }

    pub fn open(&self, monitor: BoxRect, scale: f64, pal: Palette) {
        let mut st = self.state.borrow_mut();
        st.pal = pal;
        st.scale = scale.max(1.0) as f32;
        st.query.clear();
        st.hits.clear();
        st.selected = 0;
        let w = (WIDTH_DIP * st.scale) as i32;
        let h = (HEADER_H * st.scale) as i32;
        let x = (monitor.x + (monitor.w - w as f64) / 2.0) as i32;
        let y = (monitor.y + monitor.h * 0.22) as i32;
        let eng = st.engine.clone();
        let _ = st.surface.ensure_size(&eng, w as u32, h as u32);
        let edit = st.edit;
        drop(st);
        // SAFETY: positionnement, remise à zéro du champ et focus.
        unsafe {
            let _ = SetWindowTextW(edit, PCWSTR::null());
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                w,
                h,
                Default::default(),
            );
            let _ = SetWindowPos(
                edit,
                None,
                (16.0 * scale) as i32,
                (11.0 * scale) as i32,
                w - (32.0 * scale) as i32,
                (24.0 * scale) as i32,
                SWP_NOZORDER,
            );
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(Some(edit));
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn set_guarded(&self, on: bool) {
        let mut st = self.state.borrow_mut();
        if st.guarded != on {
            let _ = guard_window(self.hwnd, on);
            st.guarded = on;
        }
    }

    pub fn hide(&self) {
        let mut st = self.state.borrow_mut();
        if st.guarded {
            let _ = guard_window(self.hwnd, false);
            st.guarded = false;
        }
        // SAFETY: masque la barre de recherche.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn set_results(&self, hits: Vec<SearchHit>) {
        let mut st = self.state.borrow_mut();
        let any_private = hits.iter().any(|h| h.private);
        if any_private != st.guarded {
            let _ = guard_window(self.hwnd, any_private);
            st.guarded = any_private;
        }
        st.hits = hits.into_iter().take(8).collect();
        st.selected = 0;
        let s = st.scale;
        let w = (WIDTH_DIP * s) as i32;
        let rows = st.hits.len();
        let h = ((HEADER_H
            + if rows > 0 {
                6.0 + rows as f32 * ROW_H
            } else {
                0.0
            })
            * s) as i32;
        let eng = st.engine.clone();
        let _ = st.surface.ensure_size(&eng, w as u32, h as u32);
        let children: Vec<UiaChild> = st
            .hits
            .iter()
            .enumerate()
            .map(|(i, hit)| {
                let zid = hit.zone_id;
                let key = hit.key.clone();
                UiaChild {
                    name: hit.name.clone(),
                    help_text: String::new(),
                    is_button: false,
                    rect_rel: [
                        8.0 * s as f64,
                        (HEADER_H + 4.0 + i as f32 * ROW_H) as f64 * s as f64,
                        (w as f64) - 16.0 * s as f64,
                        (ROW_H * s) as f64,
                    ],
                    selected: i == 0,
                    on_select: Some(Arc::new(move || {
                        post_event(UiEvent::SearchPick {
                            zone_id: zid,
                            key: key.clone(),
                        });
                    })),
                    on_invoke: None,
                }
            })
            .collect();
        st.uia.lock().unwrap().children = children;
        drop(st);
        // SAFETY: redimensionnement vertical selon le nombre de résultats.
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, w, h, SWP_NOMOVE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
}

impl Drop for SearchBar {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction fenêtre recherche.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn read_edit_text(edit: HWND) -> String {
    // SAFETY: lecture du texte du contrôle EDIT enfant.
    unsafe {
        let len = GetWindowTextLengthW(edit);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(edit, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

unsafe extern "system" fn search_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<SearchState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SearchState> };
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
        WM_COMMAND => {
            let notif = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if notif == EN_CHANGE {
                let edit = st_ref.borrow().edit;
                let text = read_edit_text(edit);
                st_ref.borrow_mut().query = text.clone();
                post_event(UiEvent::SearchQuery(text));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            match vk {
                0x1B => post_event(UiEvent::SearchClose), // Esc
                0x0D => {
                    let hit = {
                        let st = st_ref.borrow();
                        st.hits.get(st.selected).cloned()
                    };
                    if let Some(h) = hit {
                        post_event(UiEvent::SearchPick {
                            zone_id: h.zone_id,
                            key: h.key,
                        });
                    }
                }
                0x26 | 0x28 => {
                    let mut st = st_ref.borrow_mut();
                    if !st.hits.is_empty() {
                        if vk == 0x26 {
                            st.selected = st.selected.saturating_sub(1);
                        } else {
                            st.selected = (st.selected + 1).min(st.hits.len() - 1);
                        }
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            // Ne pas fermer quand le focus passe au champ EDIT ou à une autre fenêtre d'Enclave.
            let new_focus = HWND(wparam.0 as *mut std::ffi::c_void);
            let mut same_pid = false;
            if !new_focus.is_invalid() && !new_focus.0.is_null() {
                let mut pid = 0u32;
                unsafe {
                    GetWindowThreadProcessId(new_focus, Some(&mut pid));
                }
                same_pid = pid == std::process::id();
            }
            let edit = st_ref.borrow().edit;
            if !same_pid && new_focus != edit && new_focus != hwnd {
                post_event(UiEvent::SearchClose);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let hit = {
                let st = st_ref.borrow();
                let s = st.scale;
                let ry = y / s - HEADER_H - 4.0;
                if ry >= 0.0 {
                    st.hits.get((ry / ROW_H) as usize).cloned()
                } else {
                    None
                }
            };
            if let Some(h) = hit {
                post_event(UiEvent::SearchPick {
                    zone_id: h.zone_id,
                    key: h.key,
                });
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
            let s = st.scale;
            let pal = st.pal;
            let query = st.query.clone();
            let hits = st.hits.clone();
            let selected = st.selected;
            let fmt = st
                .engine
                .text_format("Segoe UI", 13.0 * s, false, false, false, 0, true)
                .ok();
            let sub_fmt = st
                .engine
                .text_format("Segoe UI", 11.5 * s, false, false, false, 2, true)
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
                    8.0 * s,
                    pal.zone_active_border,
                    1.2,
                    None,
                );
                if !hits.is_empty() {
                    fill_rect(
                        &rt,
                        D2D_RECT_F {
                            left: 8.0 * s,
                            top: HEADER_H * s,
                            right: w - 8.0 * s,
                            bottom: HEADER_H * s + 1.0,
                        },
                        pal.divider,
                    );
                }
                for (i, hit) in hits.iter().enumerate() {
                    let top = (HEADER_H + 4.0 + i as f32 * ROW_H) * s;
                    let row = D2D_RECT_F {
                        left: 8.0 * s,
                        top,
                        right: w - 8.0 * s,
                        bottom: top + (ROW_H - 2.0) * s,
                    };
                    if i == selected {
                        fill_round_rect(&rt, row, 5.0 * s, pal.zone_selection_fill);
                    }
                    // Indicateur de correspondance `Search::marks`.
                    let marks = Search::marks(&hit.name, &query);
                    if !marks.is_empty() && !hit.name.is_empty() {
                        let ratio_x = (marks[0].0 as f32 / hit.name.len() as f32).min(0.6);
                        let ratio_w = ((marks[0].1 as f32 / hit.name.len() as f32) * 200.0 * s)
                            .clamp(12.0 * s, 140.0 * s);
                        fill_round_rect(
                            &rt,
                            D2D_RECT_F {
                                left: row.left + 12.0 * s + ratio_x * 160.0 * s,
                                top: row.top + 8.0 * s,
                                right: (row.left + 12.0 * s + ratio_x * 160.0 * s + ratio_w)
                                    .min(row.right - 140.0 * s),
                                bottom: row.bottom - 8.0 * s,
                            },
                            3.0,
                            pal.match_highlight_fill,
                        );
                    }
                    if let Some(ref f) = fmt {
                        draw_text(
                            &rt,
                            &hit.name,
                            f,
                            D2D_RECT_F {
                                left: row.left + 12.0 * s,
                                top: row.top,
                                right: row.right - 140.0 * s,
                                bottom: row.bottom,
                            },
                            pal.text,
                        );
                    }
                    if let Some(ref sf) = sub_fmt {
                        let zlabel = if hit.private {
                            crate::theme::GLYPH_PRIVATE
                        } else {
                            &hit.zone_title
                        };
                        draw_text(
                            &rt,
                            zlabel,
                            sf,
                            D2D_RECT_F {
                                left: row.right - 140.0 * s,
                                top: row.top,
                                right: row.right - 10.0 * s,
                                bottom: row.bottom,
                            },
                            pal.muted,
                        );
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
