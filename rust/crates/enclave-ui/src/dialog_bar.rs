//! Barre d'accès rapide au-dessus/sous les boîtes Ouvrir/Enregistrer (`Enclave.DialogBar`).
//! `WS_EX_NOACTIVATE | WS_EX_TOPMOST`, `MA_NOACTIVATE`, hook `EVENT_OBJECT_LOCATIONCHANGE` (`0x800B`),
//! navigation clavier (`take_focus`), UIA `"Aller à <Title>"`, protection capture dynamique.

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use enclave_shell::FileBox;
use enclave_shell::native::{extended_frame_bounds, guard_window, pid_of, set_rounded_corners};
use uuid::Uuid;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetClientRect,
    GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST, IsWindow, IsWindowVisible,
    MA_NOACTIVATE, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_DESTROY, WM_GETOBJECT, WM_KEYDOWN,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::PCWSTR;

use crate::d2d::{D2dEngine, Surface, draw_round_rect, draw_text, fill_round_rect};
use crate::events::{UiEvent, post_event};
use crate::strings::{fmt, t};
use crate::theme::{GLYPH_PRIVATE, Palette};
use crate::uia::{SharedUia, UiaChild, UiaSnapshot, handle_wm_getobject};

const EVENT_OBJECT_LOCATIONCHANGE: u32 = 0x800B;

#[derive(Clone)]
pub struct DialogTarget {
    pub zone_id: Uuid,
    pub title: String,
    pub folder: String,
    pub private: bool,
}

struct DialogState {
    engine: Rc<D2dEngine>,
    surface: Surface,
    pal: Palette,
    dialog_hwnd: isize,
    targets: Vec<DialogTarget>,
    selected: usize,
    keyboard_mode: bool,
    hook: isize,
    uia: SharedUia,
    guarded: bool,
}

static ACTIVE_BAR: OnceLock<Mutex<(isize, isize)>> = OnceLock::new();

fn bar_slot() -> &'static Mutex<(isize, isize)> {
    ACTIVE_BAR.get_or_init(|| Mutex::new((0, 0)))
}

unsafe extern "system" fn dialog_loc_hook(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    id_object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if id_object != 0 {
        return;
    }
    let (bar_hwnd, dlg_hwnd) = *bar_slot().lock().unwrap();
    if bar_hwnd != 0 && hwnd.0 as isize == dlg_hwnd {
        reposition_bar(HWND(bar_hwnd as *mut c_void), HWND(dlg_hwnd as *mut c_void));
    }
}

fn reposition_bar(bar: HWND, dialog: HWND) {
    let mut r = RECT::default();
    let box_rect = if let Some(b) = extended_frame_bounds(dialog) {
        (b.x as i32, b.y as i32, b.right() as i32, b.bottom() as i32)
    } else if unsafe { GetWindowRect(dialog, &mut r).is_ok() } {
        (r.left, r.top, r.right, r.bottom)
    } else {
        return;
    };
    let w = (box_rect.2 - box_rect.0).clamp(240, 900);
    let h = 38i32;
    let x = box_rect.0;
    let y = if box_rect.3 + 4 + h < 1040 {
        box_rect.3 + 4
    } else if box_rect.1 - h - 4 >= 0 {
        box_rect.1 - h - 4
    } else {
        4
    };
    // SAFETY: repositionnement sans voler le focus.
    unsafe {
        let _ = SetWindowPos(
            bar,
            Some(HWND_TOPMOST),
            x,
            y,
            w,
            h,
            windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
        );
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.DialogBar");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(dialog_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    // SAFETY: enregistrement classe Win32.
    unsafe {
        RegisterClassW(&wc);
    }
    cls
}

pub struct DialogBar {
    hwnd: HWND,
    state: Rc<RefCell<DialogState>>,
}

impl DialogBar {
    pub fn new(engine: Rc<D2dEngine>, pal: Palette) -> Option<Self> {
        let cls = ensure_class();
        let surface = Surface::new(&engine, 400, 38).ok()?;
        let uia: SharedUia = Arc::new(Mutex::new(UiaSnapshot {
            hwnd: 0,
            title: t("DialogBar").to_string(),
            children: Vec::new(),
        }));
        let state = Rc::new(RefCell::new(DialogState {
            engine,
            surface,
            pal,
            dialog_hwnd: 0,
            targets: Vec::new(),
            selected: 0,
            keyboard_mode: false,
            hook: 0,
            uia,
            guarded: false,
        }));
        let raw = Rc::into_raw(state.clone());
        let title = wide(t("DialogBar"));
        // SAFETY: création fenêtre outil non activable au-dessus/dessous des dialogues.
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                -32000,
                -32000,
                400,
                38,
                None,
                None,
                None,
                None,
            )
            .ok()?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
            set_rounded_corners(hwnd);
            state.borrow().uia.lock().unwrap().hwnd = hwnd.0 as isize;
            hwnd
        };
        Some(Self { hwnd, state })
    }

    pub fn is_visible(&self) -> bool {
        // SAFETY: vérifie si la barre suit actuellement une boîte ouverte.
        unsafe { IsWindowVisible(self.hwnd).as_bool() && self.state.borrow().dialog_hwnd != 0 }
    }

    pub fn is_focused(&self) -> bool {
        // SAFETY: vérifie si la barre détient actuellement le clavier.
        self.state.borrow().keyboard_mode || unsafe { GetForegroundWindow() == self.hwnd }
    }

    pub fn active_dialog(&self) -> isize {
        self.state.borrow().dialog_hwnd
    }

    /// Donne le clavier à la barre (flèches pour choisir, Entrée pour naviguer, Échap pour revenir).
    pub fn take_focus(&self) {
        if !self.is_visible() {
            return;
        }
        self.state.borrow_mut().keyboard_mode = true;
        // SAFETY: prise de focus volontaire via le raccourci Peek.
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(Some(self.hwnd));
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn follow(&self, target_hwnd: HWND, targets: Vec<DialogTarget>, pal: Palette) {
        if targets.is_empty() || !FileBox::is_file_box(target_hwnd) {
            self.hide();
            return;
        }
        // SAFETY: lecture du rectangle de la boîte de dialogue externe.
        let visible = unsafe {
            IsWindow(Some(target_hwnd)).as_bool() && IsWindowVisible(target_hwnd).as_bool()
        };
        if !visible {
            self.hide();
            return;
        }
        let mut r = RECT::default();
        let (left, right) = if let Some(b) = extended_frame_bounds(target_hwnd) {
            (b.x as i32, b.right() as i32)
        } else if unsafe { GetWindowRect(target_hwnd, &mut r).is_ok() } {
            (r.left, r.right)
        } else {
            self.hide();
            return;
        };
        let w = (right - left).clamp(240, 900);
        let h = 38i32;

        let mut st = self.state.borrow_mut();
        st.pal = pal;
        if st.dialog_hwnd != target_hwnd.0 as isize {
            unhook_state(&mut st);
            st.dialog_hwnd = target_hwnd.0 as isize;
            st.selected = 0;
            st.keyboard_mode = false;
            let pid = pid_of(target_hwnd);
            // SAFETY: hook EVENT_OBJECT_LOCATIONCHANGE filtré sur le processus de la boîte.
            let hook = unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    None,
                    Some(dialog_loc_hook),
                    pid,
                    0,
                    0,
                )
            };
            st.hook = hook.0 as isize;
            *bar_slot().lock().unwrap() = (self.hwnd.0 as isize, st.dialog_hwnd);
        }
        let any_private = targets.iter().any(|t| t.private);
        if any_private != st.guarded {
            let _ = guard_window(self.hwnd, any_private);
            st.guarded = any_private;
        }
        let btn_w = ((w as f64 - 16.0) / targets.len().max(1) as f64).min(180.0);
        let dh = target_hwnd.0 as isize;
        let children: Vec<UiaChild> = targets
            .iter()
            .enumerate()
            .map(|(i, tgt)| {
                let folder = tgt.folder.clone();
                let name = fmt("DialogGo", &[&tgt.title]);
                UiaChild {
                    name: if name.is_empty() {
                        format!("Aller à {}", tgt.title)
                    } else {
                        name
                    },
                    help_text: String::new(),
                    is_button: true,
                    rect_rel: [8.0 + i as f64 * btn_w, 5.0, (btn_w - 6.0).max(40.0), 28.0],
                    selected: false,
                    on_select: None,
                    on_invoke: Some(Arc::new(move || {
                        post_event(UiEvent::DialogGo {
                            dialog_hwnd: dh,
                            folder: folder.clone(),
                        });
                    })),
                }
            })
            .collect();
        st.targets = targets;
        st.uia.lock().unwrap().children = children;
        let eng = st.engine.clone();
        let _ = st.surface.ensure_size(&eng, w as u32, h as u32);
        drop(st);
        reposition_bar(self.hwnd, target_hwnd);
        // SAFETY: affichage sans voler le focus.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn hide(&self) {
        let mut st = self.state.borrow_mut();
        unhook_state(&mut st);
        st.dialog_hwnd = 0;
        st.keyboard_mode = false;
        *bar_slot().lock().unwrap() = (0, 0);
        if st.guarded {
            let _ = guard_window(self.hwnd, false);
            st.guarded = false;
        }
        // SAFETY: masque la barre d'accès rapide.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

fn unhook_state(st: &mut DialogState) {
    if st.hook != 0 {
        // SAFETY: handle de hook valide.
        unsafe {
            let _ = UnhookWinEvent(HWINEVENTHOOK(st.hook as *mut c_void));
        }
        st.hook = 0;
    }
}

impl Drop for DialogBar {
    fn drop(&mut self) {
        unhook_state(&mut self.state.borrow_mut());
        *bar_slot().lock().unwrap() = (0, 0);
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction fenêtre DialogBar.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<DialogState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<DialogState> };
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
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_GETOBJECT => {
            let uia = st_ref.borrow().uia.clone();
            if let Some(r) = handle_wm_getobject(hwnd, wparam, lparam, &uia) {
                return r;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            match vk {
                0x1B => {
                    let dh = {
                        let mut st = st_ref.borrow_mut();
                        st.keyboard_mode = false;
                        st.dialog_hwnd
                    };
                    if dh != 0 {
                        // SAFETY: rend le focus à la boîte de dialogue externe.
                        unsafe {
                            let _ = SetForegroundWindow(HWND(dh as *mut c_void));
                        }
                    }
                }
                0x25 => {
                    let mut st = st_ref.borrow_mut();
                    if !st.targets.is_empty() {
                        st.selected = if st.selected == 0 {
                            st.targets.len() - 1
                        } else {
                            st.selected - 1
                        };
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                0x27 => {
                    let mut st = st_ref.borrow_mut();
                    if !st.targets.is_empty() {
                        st.selected = (st.selected + 1) % st.targets.len();
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                0x0D => {
                    let (dh, folder) = {
                        let mut st = st_ref.borrow_mut();
                        st.keyboard_mode = false;
                        (
                            st.dialog_hwnd,
                            st.targets.get(st.selected).map(|t| t.folder.clone()),
                        )
                    };
                    if dh != 0
                        && let Some(folder) = folder
                    {
                        unsafe {
                            let _ = SetForegroundWindow(HWND(dh as *mut c_void));
                        }
                        post_event(UiEvent::DialogGo {
                            dialog_hwnd: dh,
                            folder,
                        });
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f64;
            let (dh, folder) = {
                let st = st_ref.borrow();
                let w = st.surface.w as f64;
                let btn_w = ((w - 16.0) / st.targets.len().max(1) as f64).min(180.0);
                let idx = ((x - 8.0) / btn_w) as usize;
                (
                    st.dialog_hwnd,
                    st.targets.get(idx).map(|t| t.folder.clone()),
                )
            };
            if dh != 0
                && let Some(folder) = folder
            {
                post_event(UiEvent::DialogGo {
                    dialog_hwnd: dh,
                    folder,
                });
                // SAFETY: la boîte de dialogue garde le clavier.
                unsafe {
                    let _ = SetForegroundWindow(HWND(dh as *mut c_void));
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
            let w = (rc.right - rc.left).max(1) as f32;
            let h = (rc.bottom - rc.top).max(1) as f32;
            let pal = st.pal;
            let targets = st.targets.clone();
            let selected = st.selected;
            let kb = st.keyboard_mode;
            let fmt = st
                .engine
                .text_format("Segoe UI", 12.0, false, false, false, 1, true)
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
                    6.0,
                    pal.border,
                    1.0,
                    None,
                );
                let btn_w = ((w - 16.0) / targets.len().max(1) as f32).min(180.0);
                if let Some(ref f) = fmt {
                    for (i, tgt) in targets.iter().enumerate() {
                        let br = D2D_RECT_F {
                            left: 8.0 + i as f32 * btn_w,
                            top: 5.0,
                            right: 8.0 + i as f32 * btn_w + (btn_w - 6.0).max(40.0),
                            bottom: h - 5.0,
                        };
                        let active = kb && i == selected;
                        fill_round_rect(
                            &rt,
                            br,
                            4.0,
                            if active { pal.nav_selected } else { pal.subtle },
                        );
                        draw_round_rect(
                            &rt,
                            br,
                            4.0,
                            if active {
                                pal.accent_text
                            } else {
                                pal.control_border
                            },
                            1.0,
                            None,
                        );
                        let label = if tgt.private {
                            GLYPH_PRIVATE
                        } else {
                            &tgt.title
                        };
                        draw_text(&rt, label, f, br, pal.text);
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
