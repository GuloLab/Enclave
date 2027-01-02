//! Fenêtre principale d'une zone (`Enclave.Zone`) : rendu Direct2D/WIC partagé,
//! vues Icônes / Liste / Détails, onglets, redimensionnement/magnétisme, animation
//! d'enroulement 140 ms, `EDIT` inline, menus Win32 `#32768`, OLE DnD et UI Automation.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use enclave_core::{BoxRect, Item, Layout, Monitor, Search, Sort, TitleAlign, View, Zone};
use enclave_shell::native::{guard_window, set_rounded_corners};
use enclave_shell::{BlurredWall, IconRgba};
use uuid::Uuid;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, EndPaint, FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION,
    FONT_QUALITY, InvalidateRect, PAINTSTRUCT, ScreenToClient,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallWindowProcW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, ES_AUTOHSCROLL, GWLP_USERDATA, GWLP_WNDPROC, GetClientRect, GetParent,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU, KillTimer, MF_CHECKED,
    MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_COMMAND,
    WM_DESTROY, WM_GETOBJECT, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETFONT, WM_TIMER, WNDCLASSW, WNDPROC, WS_CHILD,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::PCWSTR;

use crate::d2d::{
    D2dEngine, Surface, draw_line, draw_rect_dashed, draw_round_rect, draw_text, draw_wall_slice,
    fill_rect, fill_round_rect,
};
use crate::dnd::{DropHandler, register_drop_target, revoke_drop_target, start_drag};
use crate::events::{UiEvent, post_event};
use crate::strings::{fmt, format_date_time_short, format_size, t};
use crate::theme::{
    GLYPH_BASKET, GLYPH_CHEVRON_DOWN, GLYPH_CHEVRON_UP, GLYPH_FOLDER, GLYPH_INBOX, GLYPH_LOCKED,
    GLYPH_MORE, GLYPH_PRIVATE, GLYPH_SMART, Rgba, ThemeState, zone_tint_color,
};
use crate::uia::{SharedUia, UiaChild, UiaSnapshot, handle_wm_getobject};

const TIMER_ROLL: usize = 10;
const TIMER_UNGUARD: usize = 11;
const TIMER_MARQUEE_SCROLL: usize = 12;
const RESIZE_EDGE: f32 = 6.0;
const CELL_W: f32 = 88.0;
const CELL_H: f32 = 84.0;
const ICON_SIZE: f32 = 40.0;
const LIST_ROW_H: f32 = 28.0;
const LIST_ICON: f32 = 20.0;
const DETAIL_HEADER_H: f32 = 24.0;
const BODY_PAD: f32 = 8.0;
const EN_CHANGE: u32 = 0x0300;
const EN_KILLFOCUS: u32 = 0x0200;
const WM_CHAR: u32 = 0x0102;
const WM_HSCROLL: u32 = 0x0114;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_MOUSEHOVER: u32 = 0x02A1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const TBM_GETPOS: u32 = 0x0400;
const TBM_SETPOS: u32 = 0x0405;
const TBM_SETRANGEMIN: u32 = 0x0407;
const TBM_SETRANGEMAX: u32 = 0x0408;
const MAX_VISIBLE_CELLS: usize = 300;
const ID_OPACITY_CUSTOM: usize = 39;
const ID_MERGE_BASE: usize = 200;

static ORIG_ZONE_EDIT_PROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn zone_edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN && matches!(wparam.0 as u32, 0x0D | 0x1B) {
        // SAFETY: relais Entrée/Échap vers la fenêtre ZoneWindow parente.
        unsafe {
            if let Ok(parent) = GetParent(hwnd) {
                let _ = SendMessageW(parent, WM_KEYDOWN, Some(wparam), Some(lparam));
                return LRESULT(0);
            }
        }
    }
    let orig = ORIG_ZONE_EDIT_PROC.load(std::sync::atomic::Ordering::Relaxed);
    if orig != 0 {
        // SAFETY: appel de la WNDPROC EDIT d'origine.
        unsafe {
            let f: WNDPROC = std::mem::transmute(orig);
            return CallWindowProcW(f, hwnd, msg, wparam, lparam);
        }
    }
    // SAFETY: repli DefWindowProcW.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn fmt_count_fr(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('\u{00A0}');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Borne un pourcentage d'opacité de zone dans `[62, 100]`.
pub fn clamp_opacity_pct(pct: i32) -> i32 {
    pct.clamp(62, 100)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragMode {
    None,
    Move,
    ResizeLeft,
    ResizeRight,
    ResizeTop,
    ResizeBottom,
    ResizeTopLeft,
    ResizeTopRight,
    ResizeBottomLeft,
    ResizeBottomRight,
    Marquee,
    ItemPending,
    TabPending,
    TakeAllPending,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditKind {
    None,
    Filter,
    RenameZone,
    RenameItem,
}

struct ZoneState {
    engine: Rc<D2dEngine>,
    surface: Surface,
    zone: Zone,
    tabs: Vec<Zone>,
    items: Vec<Item>,
    current_folder: Option<String>,
    icons: HashMap<String, Arc<IconRgba>>,
    wall: Option<BlurredWall>,
    monitor: Monitor,
    open_rect: BoxRect,
    vis_rect: BoxRect,
    theme: ThemeState,
    selected: HashSet<String>,
    marquee_base: HashSet<String>,
    marquee_ctrl: bool,
    hover_item: Option<usize>,
    header_hover: bool,
    drop_hover: bool,
    filter_text: String,
    edit_hwnd: HWND,
    edit_kind: EditKind,
    edit_target_key: String,
    drag_mode: DragMode,
    drag_origin_screen: POINT,
    drag_origin_rect: BoxRect,
    drag_cur_pt: POINT,
    drag_item_key: Option<String>,
    drag_tab_id: Option<Uuid>,
    scroll_y: f32,
    collapsed: bool,
    anim_from_h: f64,
    anim_to_h: f64,
    anim_step: u32,
    anim_steps: u32,
    guarded: bool,
    uia: SharedUia,
    snap_enabled: bool,
    open_on_hover: bool,
    hover_unrolled: bool,
    tracking_mouse: bool,
    other_rects: Vec<BoxRect>,
    merge_targets: Vec<(Uuid, String)>,
}

impl ZoneState {
    fn scale(&self) -> f32 {
        self.monitor.scale.max(1.0) as f32
    }

    fn visible_items(&self) -> Vec<&Item> {
        let q = self.filter_text.trim();
        let mut out: Vec<&Item> = if q.is_empty() {
            self.items.iter().collect()
        } else {
            self.items
                .iter()
                .filter(|it| Search::match_text(&it.name, q))
                .collect()
        };
        if self.zone.view == View::Details {
            match self.zone.sort {
                Sort::Date => out.sort_by_key(|a| std::cmp::Reverse(a.modified)),
                Sort::Size => out.sort_by_key(|a| std::cmp::Reverse(a.size)),
                Sort::Name | Sort::Auto => {}
            }
        }
        out
    }

    fn header_h(&self) -> f32 {
        (Layout::TITLE_HEIGHT as f32) * self.scale()
    }

    fn hit_header_buttons(&self, x: f32, y: f32) -> HeaderHit {
        let s = self.scale();
        let w = self.surface.w as f32;
        let hh = self.header_h();
        if y < 0.0 || y > hh {
            return HeaderHit::None;
        }
        let btn_w = 26.0 * s;
        let more_x0 = w - btn_w - 4.0 * s;
        if x >= more_x0 && x <= w - 4.0 * s {
            return HeaderHit::More;
        }
        let roll_x0 = more_x0 - btn_w;
        if x >= roll_x0 && x < more_x0 {
            return HeaderHit::Roll;
        }
        if self.tabs.len() > 1 {
            let max_x = roll_x0 - 4.0 * s;
            let tab_w = ((max_x - 8.0 * s) / self.tabs.len() as f32).min(130.0 * s);
            let idx = ((x - 8.0 * s) / tab_w) as isize;
            if x >= 8.0 * s && idx >= 0 && (idx as usize) < self.tabs.len() {
                return HeaderHit::Tab(self.tabs[idx as usize].id);
            }
        }
        HeaderHit::Title
    }

    fn subbar_h(&self) -> f32 {
        if self.collapsed {
            return 0.0;
        }
        if self.in_subfolder() || (self.zone.basket.is_some() && !self.items.is_empty()) {
            28.0 * self.scale()
        } else {
            0.0
        }
    }

    fn body_top(&self) -> f32 {
        self.header_h() + self.subbar_h()
    }

    fn in_subfolder(&self) -> bool {
        let Some(ref root) = self.zone.folder else {
            return false;
        };
        let Some(ref cur) = self.current_folder else {
            return false;
        };
        !cur.eq_ignore_ascii_case(root)
            && cur
                .to_lowercase()
                .starts_with(&format!("{}\\", root.trim_end_matches('\\').to_lowercase()))
    }

    fn subfolder_crumbs(&self) -> Vec<(String, String)> {
        let Some(ref root) = self.zone.folder else {
            return Vec::new();
        };
        let Some(ref cur) = self.current_folder else {
            return Vec::new();
        };
        let r_trim = root.trim_end_matches('\\');
        let c_trim = cur.trim_end_matches('\\');
        if c_trim.len() <= r_trim.len()
            || !c_trim.to_lowercase().starts_with(&r_trim.to_lowercase())
        {
            return Vec::new();
        }
        let rel = c_trim[r_trim.len()..].trim_start_matches('\\');
        let mut acc = r_trim.to_string();
        let mut out = Vec::new();
        for seg in rel.split('\\').filter(|s| !s.is_empty()) {
            acc.push('\\');
            acc.push_str(seg);
            out.push((seg.to_string(), acc.clone()));
        }
        out
    }

    fn parent_folder(&self) -> Option<String> {
        let cur = self.current_folder.as_deref()?;
        let root = self.zone.folder.as_deref()?;
        if cur.eq_ignore_ascii_case(root) {
            return None;
        }
        std::path::Path::new(cur)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
    }

    fn is_symbol_font(name: &str) -> bool {
        matches!(
            name.to_ascii_lowercase().as_str(),
            "wingdings" | "wingdings 2" | "wingdings 3" | "webdings" | "symbol" | "marlett"
        )
    }

    fn item_rect(&self, idx: usize, w: f32) -> D2D_RECT_F {
        let s = self.scale();
        let bt = self.body_top();
        let pad = BODY_PAD * s;
        let view = self.zone.view;
        match view {
            View::Icons => {
                let cw = CELL_W * s;
                let ch = CELL_H * s;
                let cols = (((w - pad * 2.0) / cw).floor() as usize).max(1);
                let col = idx % cols;
                let row = idx / cols;
                D2D_RECT_F {
                    left: pad + col as f32 * cw,
                    top: bt + pad + row as f32 * ch - self.scroll_y,
                    right: pad + (col + 1) as f32 * cw,
                    bottom: bt + pad + (row + 1) as f32 * ch - self.scroll_y,
                }
            }
            View::List => {
                let rh = LIST_ROW_H * s;
                D2D_RECT_F {
                    left: pad,
                    top: bt + pad + idx as f32 * rh - self.scroll_y,
                    right: w - pad,
                    bottom: bt + pad + (idx + 1) as f32 * rh - self.scroll_y,
                }
            }
            View::Details => {
                let rh = LIST_ROW_H * s;
                let top0 = bt + DETAIL_HEADER_H * s;
                D2D_RECT_F {
                    left: pad,
                    top: top0 + idx as f32 * rh - self.scroll_y,
                    right: w - pad,
                    bottom: top0 + (idx + 1) as f32 * rh - self.scroll_y,
                }
            }
        }
    }

    fn hit_item(&self, x: f32, y: f32) -> Option<usize> {
        let min_y = self.body_top()
            + if self.zone.view == View::Details {
                DETAIL_HEADER_H * self.scale()
            } else {
                0.0
            };
        if self.collapsed || y < min_y {
            return None;
        }
        let w = self.surface.w as f32;
        let vis = self.visible_items();
        for i in 0..vis.len() {
            let r = self.item_rect(i, w);
            if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
                return Some(i);
            }
        }
        None
    }

    fn hit_resize_edge(&self, x: f32, y: f32) -> DragMode {
        if self.zone.locked {
            return DragMode::None;
        }
        let w = self.surface.w as f32;
        let h = self.surface.h as f32;
        let e = RESIZE_EDGE * self.scale();
        let left = x <= e;
        let right = x >= w - e;
        let top = y <= e && !self.collapsed;
        let bottom = y >= h - e && !self.collapsed;
        match (left, right, top, bottom) {
            (true, _, true, _) => DragMode::ResizeTopLeft,
            (_, true, true, _) => DragMode::ResizeTopRight,
            (true, _, _, true) => DragMode::ResizeBottomLeft,
            (_, true, _, true) => DragMode::ResizeBottomRight,
            (true, _, _, _) => DragMode::ResizeLeft,
            (_, true, _, _) => DragMode::ResizeRight,
            (_, _, true, _) => DragMode::ResizeTop,
            (_, _, _, true) => DragMode::ResizeBottom,
            _ => DragMode::None,
        }
    }

    fn rebuild_uia(&self, hwnd: isize) {
        let s = self.scale() as f64;
        let w = self.surface.w as f64;
        let hh = self.header_h() as f64;
        let bt = self.body_top() as f64;
        let btn_w = 26.0 * s;
        let mut children = Vec::new();
        let zid = self.zone.id;
        let collapsed = self.collapsed;

        // Bouton enrouler / dérouler
        children.push(UiaChild {
            name: if collapsed {
                t("ZoneUnroll").to_string()
            } else {
                t("ZoneRoll").to_string()
            },
            help_text: String::new(),
            is_button: true,
            rect_rel: [w - btn_w * 2.0 - 4.0 * s, 0.0, btn_w, hh],
            selected: false,
            on_select: None,
            on_invoke: Some(Arc::new(move || {
                post_event(UiEvent::ZoneToggleRoll {
                    zone_id: zid,
                    collapsed: !collapsed,
                });
            })),
        });
        // Bouton menu « … »
        children.push(UiaChild {
            name: "Plus d'options".to_string(),
            help_text: String::new(),
            is_button: true,
            rect_rel: [w - btn_w - 4.0 * s, 0.0, btn_w, hh],
            selected: false,
            on_select: None,
            on_invoke: Some(Arc::new(move || {
                let p = enclave_shell::native::cursor_pos();
                post_event(UiEvent::ZoneOpenMenu {
                    zone_id: zid,
                    x: p.x,
                    y: p.y,
                });
            })),
        });
        if self.zone.private {
            children.push(UiaChild {
                name: t("PrivateHint").to_string(),
                help_text: String::new(),
                is_button: false,
                rect_rel: [8.0 * s, 0.0, 20.0 * s, hh],
                selected: false,
                on_select: None,
                on_invoke: None,
            });
        }
        // Fil d'Ariane et bouton « Dossier parent » (zones-dossier dans un sous-dossier)
        if !collapsed && self.in_subfolder() {
            if let Some(parent) = self.parent_folder() {
                children.push(UiaChild {
                    name: t("Back").to_string(),
                    help_text: String::new(),
                    is_button: true,
                    rect_rel: [8.0 * s, hh + 2.0 * s, 26.0 * s, 24.0 * s],
                    selected: false,
                    on_select: None,
                    on_invoke: Some(Arc::new(move || {
                        post_event(UiEvent::ZoneNavigateFolder {
                            zone_id: zid,
                            folder: parent.clone(),
                        });
                    })),
                });
            }
            let mut cx = 38.0 * s;
            for (seg, full) in self.subfolder_crumbs() {
                let cw = ((seg.len() as f64 * 7.5 + 18.0) * s).clamp(40.0 * s, 140.0 * s);
                let target = full;
                children.push(UiaChild {
                    name: seg,
                    help_text: String::new(),
                    is_button: true,
                    rect_rel: [cx, hh + 2.0 * s, cw, 24.0 * s],
                    selected: false,
                    on_select: None,
                    on_invoke: Some(Arc::new(move || {
                        post_event(UiEvent::ZoneNavigateFolder {
                            zone_id: zid,
                            folder: target.clone(),
                        });
                    })),
                });
                cx += cw + 4.0 * s;
            }
        }
        // Panier : mode d'emploi si vide, bouton « Tout prendre (N) » sinon
        if let Some(ref basket) = self.zone.basket {
            if !collapsed && self.items.is_empty() {
                children.push(UiaChild {
                    name: t("BasketHint").to_string(),
                    help_text: String::new(),
                    is_button: false,
                    rect_rel: [12.0 * s, hh + 12.0 * s, (w - 24.0 * s).max(1.0), 40.0 * s],
                    selected: false,
                    on_select: None,
                    on_invoke: None,
                });
            } else if !self.items.is_empty() {
                let count_str = fmt_count_fr(self.items.len());
                let take_lbl = fmt("BasketTake", &[&count_str]).replace("{0:N0}", &count_str);
                children.push(UiaChild {
                    name: take_lbl,
                    help_text: t("BasketTakeHint").to_string(),
                    is_button: true,
                    rect_rel: [8.0 * s, hh + 2.0 * s, 146.0 * s, 24.0 * s],
                    selected: false,
                    on_select: None,
                    on_invoke: Some(Arc::new(move || {
                        let p = enclave_shell::native::cursor_pos();
                        post_event(UiEvent::ZoneTakeAllMenu {
                            zone_id: zid,
                            x: p.x,
                            y: p.y,
                        });
                    })),
                });
            }
            let total = basket.iter().filter(|x| x.is_some()).count();
            if total > self.items.len() {
                let lost = total - self.items.len();
                let lost_lbl =
                    fmt("BasketLost", &[&lost.to_string()]).replace("{0:N0}", &lost.to_string());
                children.push(UiaChild {
                    name: lost_lbl,
                    help_text: String::new(),
                    is_button: false,
                    rect_rel: [160.0 * s, hh + 2.0 * s, 140.0 * s, 24.0 * s],
                    selected: false,
                    on_select: None,
                    on_invoke: None,
                });
            }
        }
        // En-têtes de colonnes en vue Détails
        if !collapsed && self.zone.view == View::Details {
            let dh = DETAIL_HEADER_H as f64 * s;
            let cols = [
                (
                    t("ByName"),
                    Sort::Name,
                    [BODY_PAD as f64 * s, bt, (w - 178.0 * s).max(40.0), dh],
                ),
                ("Modifié", Sort::Date, [w - 170.0 * s, bt, 80.0 * s, dh]),
                (t("BySize"), Sort::Size, [w - 90.0 * s, bt, 82.0 * s, dh]),
            ];
            for (cname, sort, rect_rel) in cols {
                children.push(UiaChild {
                    name: cname.to_string(),
                    help_text: String::new(),
                    is_button: true,
                    rect_rel,
                    selected: false,
                    on_select: None,
                    on_invoke: Some(Arc::new(move || {
                        post_event(UiEvent::ZoneSetSort { zone_id: zid, sort });
                    })),
                });
            }
        }
        // Onglets
        if self.tabs.len() > 1 {
            let max_x = w - btn_w * 2.0 - 8.0 * s;
            let tab_w = ((max_x - 8.0 * s) / self.tabs.len() as f64).min(130.0 * s);
            for (i, tb) in self.tabs.iter().enumerate() {
                let tid = tb.id;
                children.push(UiaChild {
                    name: if tb.private {
                        GLYPH_PRIVATE.to_string()
                    } else {
                        tb.title.clone()
                    },
                    help_text: String::new(),
                    is_button: true,
                    rect_rel: [8.0 * s + i as f64 * tab_w, 2.0, tab_w, hh - 4.0],
                    selected: tid == zid,
                    on_select: None,
                    on_invoke: Some(Arc::new(move || {
                        post_event(UiEvent::ZoneSelectTab { zone_id: tid });
                    })),
                });
            }
        }
        // Éléments visibles (bornés à MAX_VISIBLE_CELLS = 300)
        if !collapsed {
            let vis = self.visible_items();
            let total_vis = vis.len();
            let is_basket = self.zone.basket.is_some();
            if total_vis == 0 && !self.filter_text.trim().is_empty() {
                children.push(UiaChild {
                    name: t("NoMatch").to_string(),
                    help_text: String::new(),
                    is_button: false,
                    rect_rel: [12.0 * s, bt + 12.0 * s, (w - 24.0 * s).max(1.0), 28.0 * s],
                    selected: false,
                    on_select: None,
                    on_invoke: None,
                });
            }
            for (i, it) in vis.iter().take(MAX_VISIBLE_CELLS).enumerate() {
                let r = self.item_rect(i, w as f32);
                let key = it.key.clone();
                let key_open = it.key.clone();
                let help = if is_basket {
                    std::path::Path::new(&it.key)
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                children.push(UiaChild {
                    name: it.name.clone(),
                    help_text: help,
                    is_button: false,
                    rect_rel: [
                        r.left as f64,
                        r.top as f64,
                        (r.right - r.left) as f64,
                        (r.bottom - r.top) as f64,
                    ],
                    selected: self.selected.contains(&it.key),
                    on_select: Some(Arc::new(move || {
                        post_event(UiEvent::ZoneOpenItem {
                            zone_id: zid,
                            key: key.clone(),
                        });
                    })),
                    on_invoke: Some(Arc::new(move || {
                        post_event(UiEvent::ZoneOpenItem {
                            zone_id: zid,
                            key: key_open.clone(),
                        });
                    })),
                });
            }
            if total_vis > MAX_VISIBLE_CELLS {
                let extra = fmt_count_fr(total_vis - MAX_VISIBLE_CELLS);
                let more_lbl = fmt("More", &[&extra]).replace("{0:N0}", &extra);
                children.push(UiaChild {
                    name: more_lbl,
                    help_text: String::new(),
                    is_button: false,
                    rect_rel: [
                        8.0 * s,
                        (self.surface.h as f64 - 28.0 * s).max(bt),
                        (w - 16.0 * s).max(1.0),
                        24.0 * s,
                    ],
                    selected: false,
                    on_select: None,
                    on_invoke: None,
                });
            }
        }
        let mut uia = self.uia.lock().unwrap();
        uia.hwnd = hwnd;
        uia.title = self.zone.title.clone();
        uia.children = children;
    }
}

enum HeaderHit {
    None,
    Title,
    Roll,
    More,
    Tab(Uuid),
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.Zone");
    let wc = WNDCLASSW {
        style: windows::Win32::UI::WindowsAndMessaging::CS_DBLCLKS,
        lpfnWndProc: Some(zone_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    // SAFETY: enregistrement classe Win32.
    unsafe {
        RegisterClassW(&wc);
    }
    cls
}

pub struct ZoneWindow {
    hwnd: HWND,
    state: Rc<RefCell<ZoneState>>,
}

impl ZoneWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        engine: Rc<D2dEngine>,
        zone: Zone,
        tabs: Vec<Zone>,
        items: Vec<Item>,
        wall: Option<BlurredWall>,
        monitor: Monitor,
        open_rect: BoxRect,
        collapsed: bool,
        theme: ThemeState,
        snap_enabled: bool,
    ) -> Option<Self> {
        let cls = ensure_class();
        let vis = Layout::visible(&zone, open_rect, monitor.scale, collapsed);
        let w = vis.w.max(120.0) as u32;
        let h = vis.h.max(30.0) as u32;
        let surface = Surface::new(&engine, w, h).ok()?;
        let uia: SharedUia = Arc::new(Mutex::new(UiaSnapshot {
            hwnd: 0,
            title: zone.title.clone(),
            children: Vec::new(),
        }));
        let zid = zone.id;
        let is_private = zone.private;
        let is_basket = zone.basket.is_some();
        let dest_folder = zone.folder.clone();
        let title_str = zone.title.clone();

        let state = Rc::new(RefCell::new(ZoneState {
            engine,
            surface,
            zone,
            tabs,
            items,
            current_folder: None,
            icons: HashMap::new(),
            wall,
            monitor,
            open_rect,
            vis_rect: vis,
            theme,
            selected: HashSet::new(),
            marquee_base: HashSet::new(),
            marquee_ctrl: false,
            hover_item: None,
            header_hover: false,
            drop_hover: false,
            filter_text: String::new(),
            edit_hwnd: HWND::default(),
            edit_kind: EditKind::None,
            edit_target_key: String::new(),
            drag_mode: DragMode::None,
            drag_origin_screen: POINT::default(),
            drag_origin_rect: open_rect,
            drag_cur_pt: POINT::default(),
            drag_item_key: None,
            drag_tab_id: None,
            scroll_y: 0.0,
            collapsed,
            anim_from_h: vis.h,
            anim_to_h: vis.h,
            anim_step: 0,
            anim_steps: 0,
            guarded: false,
            uia,
            snap_enabled,
            open_on_hover: true,
            hover_unrolled: false,
            tracking_mouse: false,
            other_rects: Vec::new(),
            merge_targets: Vec::new(),
        }));
        let raw = Rc::into_raw(state.clone());
        let title_w = wide(&title_str);

        // SAFETY: création fenêtre popup WS_EX_TOOLWINDOW; `guard_window` AVANT le premier affichage !
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                WS_POPUP,
                vis.x as i32,
                vis.y as i32,
                w as i32,
                h as i32,
                None,
                None,
                None,
                None,
            )
            .ok()?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
            set_rounded_corners(hwnd);
            if is_private {
                let ok = guard_window(hwnd, true);
                state.borrow_mut().guarded = ok;
                if !ok {
                    post_event(UiEvent::ZoneShowToast(t("PrivateFailed").to_string()));
                }
            }
            let edit_cls = wide("EDIT");
            let edit = CreateWindowExW(
                Default::default(),
                PCWSTR(edit_cls.as_ptr()),
                PCWSTR::null(),
                WS_CHILD
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                100,
                22,
                Some(hwnd),
                None,
                None,
                None,
            )
            .unwrap_or_default();
            let font_name = wide("Segoe UI");
            let hfont = CreateFontW(
                -13,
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
            let prev = SetWindowLongPtrW(
                edit,
                GWLP_WNDPROC,
                zone_edit_subclass_proc as *const () as isize,
            );
            if prev != 0 && ORIG_ZONE_EDIT_PROC.load(std::sync::atomic::Ordering::Relaxed) == 0 {
                ORIG_ZONE_EDIT_PROC.store(prev, std::sync::atomic::Ordering::Relaxed);
            }
            state.borrow_mut().edit_hwnd = edit;
            state.borrow().rebuild_uia(hwnd.0 as isize);

            let st_hover = state.clone();
            let st_drop = state.clone();
            let _ = register_drop_target(
                hwnd,
                DropHandler {
                    is_basket,
                    dest_folder,
                    on_hover: Box::new(move |pt| {
                        let mut st = st_hover.borrow_mut();
                        let on = pt.is_some();
                        if on != st.drop_hover {
                            st.drop_hover = on;
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }),
                    on_drop: Box::new(move |info| {
                        let mut pt = POINT {
                            x: info.pt.x,
                            y: info.pt.y,
                        };
                        let _ = ScreenToClient(hwnd, &mut pt);
                        let (index, drop_into_folder) = {
                            let st = st_drop.borrow();
                            let w = st.surface.w as f32;
                            if let Some(idx) = st.hit_item(pt.x as f32, pt.y as f32) {
                                let r = st.item_rect(idx, w);
                                let cw = (r.right - r.left).max(1.0);
                                let fx = (pt.x as f32 - r.left) / cw;
                                let into = st.visible_items().get(idx).and_then(|it| {
                                    if !(0.2..=0.8).contains(&fx) {
                                        return None;
                                    }
                                    if it.key.contains("645FF040")
                                        || it.name.eq_ignore_ascii_case("Corbeille")
                                    {
                                        return Some("__RECYCLE__".to_string());
                                    }
                                    if it.folder && std::path::Path::new(&it.key).is_dir() {
                                        if info
                                            .paths
                                            .iter()
                                            .any(|p| p.eq_ignore_ascii_case(&it.key))
                                        {
                                            return None;
                                        }
                                        return Some(it.key.clone());
                                    }
                                    if !it.target.is_empty()
                                        && std::path::Path::new(&it.target).is_dir()
                                    {
                                        return Some(it.target.clone());
                                    }
                                    None
                                });
                                (crate::dnd::cell_drop_index(idx, fx), into)
                            } else {
                                (st.items.len(), None)
                            }
                        };
                        if let Some(dir) = drop_into_folder {
                            post_event(UiEvent::ZoneDropIntoFolder {
                                folder: dir,
                                paths: info.paths,
                                copy: info.copy,
                            });
                            return;
                        }
                        post_event(UiEvent::ZoneDropFiles {
                            target_id: zid,
                            paths: info.paths,
                            from_enclave: info.from_enclave,
                            copy: info.copy,
                            index,
                        });
                    }),
                },
            );

            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(hwnd), None, false);
            hwnd
        };

        Some(Self { hwnd, state })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn set_visible(&self, visible: bool) {
        // SAFETY: affiche ou masque la fenêtre sans voler le focus.
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    pub fn has_icon(&self, key: &str) -> bool {
        self.state.borrow().icons.contains_key(&key.to_lowercase())
    }

    pub fn set_icon(&self, key: &str, icon: Arc<IconRgba>) {
        let mut st = self.state.borrow_mut();
        let kl = key.to_lowercase();
        if st.icons.contains_key(&kl) {
            return;
        }
        if st.items.iter().any(|i| i.key.eq_ignore_ascii_case(key)) {
            st.icons.insert(kl, icon);
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    pub fn set_wall(&self, wall: Option<BlurredWall>) {
        self.state.borrow_mut().wall = wall;
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn set_other_rects(&self, rects: Vec<BoxRect>) {
        self.state.borrow_mut().other_rects = rects;
    }

    pub fn set_merge_targets(&self, targets: Vec<(Uuid, String)>) {
        self.state.borrow_mut().merge_targets = targets;
    }

    pub fn set_open_on_hover(&self, on: bool) {
        self.state.borrow_mut().open_on_hover = on;
    }

    pub fn set_current_folder(&self, folder: Option<String>) {
        let mut st = self.state.borrow_mut();
        if st.current_folder != folder {
            st.current_folder = folder;
            st.scroll_y = 0.0;
            st.rebuild_uia(self.hwnd.0 as isize);
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    pub fn set_theme(&self, theme: ThemeState, snap_enabled: bool) {
        let mut st = self.state.borrow_mut();
        st.theme = theme;
        st.snap_enabled = snap_enabled;
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn update(
        &self,
        zone: Zone,
        tabs: Vec<Zone>,
        items: Vec<Item>,
        monitor: Monitor,
        open_rect: BoxRect,
        collapsed: bool,
    ) {
        let mut st = self.state.borrow_mut();
        let was_private = st.zone.private;
        let now_private = zone.private;
        let was_collapsed = st.collapsed;
        st.zone = zone.clone();
        st.tabs = tabs;
        st.items = items;
        st.monitor = monitor;
        st.open_rect = open_rect;
        st.collapsed = collapsed;

        if now_private && !was_private {
            let ok = guard_window(self.hwnd, true);
            st.guarded = ok;
            if !ok {
                post_event(UiEvent::ZoneShowToast(t("PrivateFailed").to_string()));
            }
        } else if !now_private && was_private {
            // Délai 300 ms avant de retirer WDA_EXCLUDEFROMCAPTURE.
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_UNGUARD, 300, None);
            }
        }

        let target_vis = Layout::visible(&zone, open_rect, st.monitor.scale, collapsed);
        let dur = st.theme.roll_duration_ms();
        if was_collapsed != collapsed && dur > 0 {
            st.anim_from_h = st.vis_rect.h;
            st.anim_to_h = target_vis.h;
            st.anim_step = 0;
            st.anim_steps = (dur / 16).max(2);
            st.vis_rect.x = target_vis.x;
            st.vis_rect.w = target_vis.w;
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_ROLL, 16, None);
            }
        } else {
            st.vis_rect = target_vis;
            let eng = st.engine.clone();
            let _ = st.surface.ensure_size(
                &eng,
                target_vis.w.max(120.0) as u32,
                target_vis.h.max(30.0) as u32,
            );
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    target_vis.x as i32,
                    target_vis.y as i32,
                    target_vis.w.max(120.0) as i32,
                    target_vis.h.max(30.0) as i32,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
        st.rebuild_uia(self.hwnd.0 as isize);
        drop(st);
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn start_inline_rename_zone(&self) {
        start_edit(self.hwnd, &self.state, EditKind::RenameZone, String::new());
    }

    pub fn start_inline_rename_item(&self, key: String) {
        start_edit(self.hwnd, &self.state, EditKind::RenameItem, key);
    }

    pub fn show_zone_menu(&self, x: i32, y: i32) {
        let (zone, is_tabbed) = {
            let st = self.state.borrow();
            (st.zone.clone(), st.tabs.len() > 1)
        };
        let zid = zone.id;
        // SAFETY: création/destruction d'un menu Win32 natif `#32768`.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let add = |m: HMENU, id: usize, label: &str, checked: bool, grayed: bool| {
                let lw = wide(label);
                let mut fl = MF_STRING;
                if checked {
                    fl |= MF_CHECKED;
                }
                if grayed {
                    fl |= MF_GRAYED;
                }
                let _ = AppendMenuW(m, fl, id, PCWSTR(lw.as_ptr()));
            };
            add(menu, 1, t("ZoneRename"), false, false);
            add(
                menu,
                2,
                if zone.locked {
                    t("ZoneUnlock")
                } else {
                    t("ZoneLock")
                },
                zone.locked,
                false,
            );
            add(menu, 3, t("ZonePrivate"), zone.private, false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let view_menu = CreatePopupMenu().unwrap_or_default();
            add(
                view_menu,
                10,
                t("ViewIcons"),
                zone.view == View::Icons,
                false,
            );
            add(view_menu, 11, t("ViewList"), zone.view == View::List, false);
            add(
                view_menu,
                12,
                t("ViewDetails"),
                zone.view == View::Details,
                false,
            );
            let vl = wide(t("MenuView"));
            let _ = AppendMenuW(menu, MF_POPUP, view_menu.0 as usize, PCWSTR(vl.as_ptr()));

            let sort_menu = CreatePopupMenu().unwrap_or_default();
            add(sort_menu, 20, t("ByHand"), zone.sort == Sort::Auto, false);
            add(sort_menu, 21, t("ByName"), zone.sort == Sort::Name, false);
            add(sort_menu, 22, t("ByDate"), zone.sort == Sort::Date, false);
            add(sort_menu, 23, t("BySize"), zone.sort == Sort::Size, false);
            let sl = wide(t("MenuSort"));
            let _ = AppendMenuW(menu, MF_POPUP, sort_menu.0 as usize, PCWSTR(sl.as_ptr()));

            let op_menu = CreatePopupMenu().unwrap_or_default();
            let cur_op = zone.opacity.unwrap_or(1.0);
            for (idx, pct) in [62i32, 75, 85, 100].iter().enumerate() {
                add(
                    op_menu,
                    30 + idx,
                    &format!("{pct} %"),
                    (cur_op * 100.0 - *pct as f64).abs() < 4.0,
                    false,
                );
            }
            add(
                op_menu,
                ID_OPACITY_CUSTOM,
                "Curseur libre (62–100 %)…",
                false,
                false,
            );
            let opl = wide(t("MenuOpacity"));
            let _ = AppendMenuW(menu, MF_POPUP, op_menu.0 as usize, PCWSTR(opl.as_ptr()));

            let merge_targets = self.state.borrow().merge_targets.clone();
            if !merge_targets.is_empty() {
                let merge_menu = CreatePopupMenu().unwrap_or_default();
                for (idx, (_, title)) in merge_targets.iter().take(20).enumerate() {
                    add(merge_menu, ID_MERGE_BASE + idx, title, false, false);
                }
                let ml = wide(t("MenuMerge"));
                let _ = AppendMenuW(menu, MF_POPUP, merge_menu.0 as usize, PCWSTR(ml.as_ptr()));
            }

            let tint_menu = CreatePopupMenu().unwrap_or_default();
            add(tint_menu, 40, t("TintNone"), zone.tint.is_none(), false);
            for (idx, name) in crate::theme::ZONE_TINT_NAMES.iter().enumerate() {
                add(
                    tint_menu,
                    41 + idx,
                    name,
                    zone.tint.as_deref() == Some(*name),
                    false,
                );
            }
            let tl = wide(t("MenuTint"));
            let _ = AppendMenuW(menu, MF_POPUP, tint_menu.0 as usize, PCWSTR(tl.as_ptr()));
            add(menu, 50, t("TintIcons"), zone.tint_icons, false);

            if zone.query.is_some() {
                add(menu, 60, t("MenuQuery"), false, false);
            }
            if zone.folder.is_some() {
                add(menu, 61, t("MenuExplore"), false, false);
            }
            if is_tabbed {
                add(menu, 62, t("MenuSplit"), false, false);
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(menu, 99, t("ZoneDelete"), false, zone.is_inbox);

            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_RETURNCMD | TPM_RIGHTBUTTON).0,
                x,
                y,
                self.hwnd,
                None,
            )
            .0 as usize;
            let _ = DestroyMenu(menu);

            match cmd {
                1 => self.start_inline_rename_zone(),
                2 => post_event(UiEvent::ZoneToggleLock { zone_id: zid }),
                3 => post_event(UiEvent::ZoneTogglePrivate { zone_id: zid }),
                10 => post_event(UiEvent::ZoneSetView {
                    zone_id: zid,
                    view: View::Icons,
                }),
                11 => post_event(UiEvent::ZoneSetView {
                    zone_id: zid,
                    view: View::List,
                }),
                12 => post_event(UiEvent::ZoneSetView {
                    zone_id: zid,
                    view: View::Details,
                }),
                20 => post_event(UiEvent::ZoneSetSort {
                    zone_id: zid,
                    sort: Sort::Auto,
                }),
                21 => post_event(UiEvent::ZoneSetSort {
                    zone_id: zid,
                    sort: Sort::Name,
                }),
                22 => post_event(UiEvent::ZoneSetSort {
                    zone_id: zid,
                    sort: Sort::Date,
                }),
                23 => post_event(UiEvent::ZoneSetSort {
                    zone_id: zid,
                    sort: Sort::Size,
                }),
                30 => post_event(UiEvent::ZoneSetOpacity {
                    zone_id: zid,
                    opacity: 0.62,
                }),
                31 => post_event(UiEvent::ZoneSetOpacity {
                    zone_id: zid,
                    opacity: 0.75,
                }),
                32 => post_event(UiEvent::ZoneSetOpacity {
                    zone_id: zid,
                    opacity: 0.85,
                }),
                33 => post_event(UiEvent::ZoneSetOpacity {
                    zone_id: zid,
                    opacity: 1.0,
                }),
                ID_OPACITY_CUSTOM => {
                    show_opacity_popover(self.hwnd, &self.state, x, y);
                }
                200..=219 => {
                    if let Some((target_id, _)) = merge_targets.get(cmd - ID_MERGE_BASE) {
                        post_event(UiEvent::ZoneMergeTab {
                            from_id: zid,
                            into_id: *target_id,
                        });
                    }
                }
                40 => post_event(UiEvent::ZoneSetTint {
                    zone_id: zid,
                    tint: None,
                }),
                41..=48 => {
                    let name = crate::theme::ZONE_TINT_NAMES[cmd - 41].to_string();
                    post_event(UiEvent::ZoneSetTint {
                        zone_id: zid,
                        tint: Some(name),
                    });
                }
                50 => post_event(UiEvent::ZoneSetTintIcons {
                    zone_id: zid,
                    on: !zone.tint_icons,
                }),
                60 => post_event(UiEvent::ZoneOpenQueryEditor { zone_id: zid }),
                61 => {
                    if let Some(f) = zone.folder {
                        post_event(UiEvent::ZoneOpenFolderExternal { folder: f });
                    }
                }
                62 => post_event(UiEvent::ZoneSplitTab { zone_id: zid }),
                99 => post_event(UiEvent::ZoneDelete { zone_id: zid }),
                _ => {}
            }
        }
    }
}

impl Drop for ZoneWindow {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            revoke_drop_target(self.hwnd);
            // SAFETY: destruction fenêtre zone.
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_ROLL);
                let _ = KillTimer(Some(self.hwnd), TIMER_UNGUARD);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn start_edit(_hwnd: HWND, st_rc: &Rc<RefCell<ZoneState>>, kind: EditKind, target_key: String) {
    let mut st = st_rc.borrow_mut();
    st.edit_kind = kind;
    st.edit_target_key = target_key.clone();
    let initial = match kind {
        EditKind::RenameZone => st.zone.title.clone(),
        EditKind::RenameItem => st
            .items
            .iter()
            .find(|i| i.key == target_key)
            .map(|i| i.name.clone())
            .unwrap_or_default(),
        EditKind::Filter => st.filter_text.clone(),
        EditKind::None => return,
    };
    let s = st.scale();
    let w = st.surface.w as i32;
    let hh = st.header_h() as i32;
    let (ex, ey, ew, eh) = match kind {
        EditKind::RenameZone => (8, 5, (w - 64).max(60), (hh - 10).max(20)),
        EditKind::Filter => (8, hh + 4, (w - 16).max(60), (26.0 * s) as i32),
        EditKind::RenameItem => {
            let idx = st
                .visible_items()
                .iter()
                .position(|i| i.key == target_key)
                .unwrap_or(0);
            let r = st.item_rect(idx, w as f32);
            (
                r.left as i32,
                (r.bottom - 24.0 * s).max(hh as f32) as i32,
                ((r.right - r.left) as i32).max(80),
                (22.0 * s) as i32,
            )
        }
        EditKind::None => (0, 0, 1, 1),
    };
    let edit = st.edit_hwnd;
    let iw = wide(&initial);
    drop(st);
    // SAFETY: positionnement et focus du contrôle EDIT enfant.
    unsafe {
        let _ = SetWindowTextW(edit, PCWSTR(iw.as_ptr()));
        let _ = SendMessageW(edit, 0x00B1, Some(WPARAM(0)), Some(LPARAM(-1isize))); // EM_SETSEL
        let _ = SetWindowPos(edit, None, ex, ey, ew, eh, SWP_NOZORDER);
        let _ = ShowWindow(edit, SW_SHOWNOACTIVATE);
        let _ = SetFocus(Some(edit));
    }
}

fn finish_edit(st_rc: &Rc<RefCell<ZoneState>>, commit: bool) {
    let (edit, kind, target_key, zid) = {
        let mut st = st_rc.borrow_mut();
        let k = st.edit_kind;
        if k == EditKind::None {
            return;
        }
        st.edit_kind = EditKind::None;
        (
            st.edit_hwnd,
            k,
            std::mem::take(&mut st.edit_target_key),
            st.zone.id,
        )
    };
    // SAFETY: lecture du texte EDIT et masquage.
    let text = unsafe {
        let len = GetWindowTextLengthW(edit);
        let mut buf = vec![0u16; len.max(0) as usize + 1];
        let n = GetWindowTextW(edit, &mut buf);
        let _ = ShowWindow(edit, SW_HIDE);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    };
    if !commit {
        return;
    }
    let trimmed = text.trim();
    match kind {
        EditKind::RenameZone if !trimmed.is_empty() => {
            post_event(UiEvent::ZoneRename {
                zone_id: zid,
                title: trimmed.to_string(),
            });
        }
        EditKind::RenameItem if !trimmed.is_empty() => {
            post_event(UiEvent::ZoneItemRename {
                zone_id: zid,
                key: target_key,
                new_name: trimmed.to_string(),
            });
        }
        EditKind::Filter => {
            let mut st = st_rc.borrow_mut();
            st.filter_text = text;
            let h = st.uia.lock().unwrap().hwnd;
            st.rebuild_uia(h);
        }
        _ => {}
    }
}

unsafe extern "system" fn zone_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<ZoneState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ZoneState> };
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
    let st_rc = unsafe {
        Rc::increment_strong_count(ptr);
        Rc::from_raw(ptr)
    };

    match msg {
        WM_GETOBJECT => {
            let uia = st_ref.borrow().uia.clone();
            if let Some(r) = handle_wm_getobject(hwnd, wparam, lparam, &uia) {
                return r;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER => {
            if wparam.0 == TIMER_MARQUEE_SCROLL {
                let mut st = st_ref.borrow_mut();
                if st.drag_mode != DragMode::Marquee {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_MARQUEE_SCROLL);
                    }
                    return LRESULT(0);
                }
                let s = st.scale();
                let h = st.surface.h as f32;
                let w = st.surface.w as f32;
                if st.drag_cur_pt.y as f32 > h - 10.0 * s {
                    st.scroll_y += 28.0 * s;
                    let x0 = st.drag_origin_screen.x.min(st.drag_cur_pt.x) as f32;
                    let y0 = st.drag_origin_screen.y.min(st.drag_cur_pt.y) as f32;
                    let x1 = st.drag_origin_screen.x.max(st.drag_cur_pt.x) as f32;
                    let y1 = st.drag_origin_screen.y.max(st.drag_cur_pt.y) as f32;
                    let mut touched = HashSet::new();
                    for (i, it) in st.visible_items().iter().enumerate() {
                        let r = st.item_rect(i, w);
                        if r.left < x1 && r.right > x0 && r.top < y1 && r.bottom > y0 {
                            touched.insert(it.key.clone());
                        }
                    }
                    st.selected = if st.marquee_ctrl {
                        st.marquee_base
                            .symmetric_difference(&touched)
                            .cloned()
                            .collect()
                    } else {
                        touched
                    };
                    st.rebuild_uia(hwnd.0 as isize);
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_UNGUARD {
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_UNGUARD);
                }
                let mut st = st_ref.borrow_mut();
                if !st.zone.private && st.guarded {
                    let _ = guard_window(hwnd, false);
                    st.guarded = false;
                }
                return LRESULT(0);
            }
            if wparam.0 == TIMER_ROLL {
                let mut st = st_ref.borrow_mut();
                st.anim_step += 1;
                let t_norm = (st.anim_step as f64 / st.anim_steps.max(1) as f64).min(1.0);
                let eased = 1.0 - (1.0 - t_norm).powi(3);
                let cur_h = st.anim_from_h + (st.anim_to_h - st.anim_from_h) * eased;
                let bottom_anchored = matches!(
                    st.zone.corner,
                    enclave_core::Corner::BottomLeft | enclave_core::Corner::BottomRight
                );
                let new_y = if bottom_anchored {
                    st.open_rect.bottom() - cur_h
                } else {
                    st.open_rect.y
                };
                st.vis_rect.y = new_y;
                st.vis_rect.h = cur_h;
                let eng = st.engine.clone();
                let vw = st.vis_rect.w.max(120.0) as u32;
                let _ = st.surface.ensure_size(&eng, vw, cur_h.max(30.0) as u32);
                let done = st.anim_step >= st.anim_steps;
                let vr = st.vis_rect;
                drop(st);
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        vr.x as i32,
                        vr.y as i32,
                        vr.w.max(120.0) as i32,
                        vr.h.max(30.0) as i32,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    if done {
                        let _ = KillTimer(Some(hwnd), TIMER_ROLL);
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let notif = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if notif == EN_CHANGE && st_ref.borrow().edit_kind == EditKind::Filter {
                let edit = st_ref.borrow().edit_hwnd;
                let text = unsafe {
                    let len = GetWindowTextLengthW(edit);
                    let mut buf = vec![0u16; len.max(0) as usize + 1];
                    let n = GetWindowTextW(edit, &mut buf);
                    String::from_utf16_lossy(&buf[..n.max(0) as usize])
                };
                let mut st = st_ref.borrow_mut();
                st.filter_text = text;
                st.rebuild_uia(hwnd.0 as isize);
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            } else if notif == EN_KILLFOCUS {
                finish_edit(&st_rc, true);
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if st_ref.borrow().edit_kind == EditKind::None {
                let ch = wparam.0 as u32;
                if ch == 0x08 {
                    let mut st = st_ref.borrow_mut();
                    if !st.filter_text.is_empty() {
                        st.filter_text.pop();
                        st.rebuild_uia(hwnd.0 as isize);
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                    return LRESULT(0);
                }
                if ch >= 0x20
                    && let Some(c) = char::from_u32(ch)
                {
                    let ctrl = unsafe { GetKeyState(0x11) < 0 };
                    let alt = unsafe { GetKeyState(0x12) < 0 };
                    if !ctrl || alt {
                        let mut st = st_ref.borrow_mut();
                        st.filter_text.push(c);
                        st.rebuild_uia(hwnd.0 as isize);
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                        return LRESULT(0);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEHOVER => {
            let (should_unroll, zid) = {
                let mut st = st_ref.borrow_mut();
                st.tracking_mouse = false;
                if st.open_on_hover && st.collapsed && !st.hover_unrolled {
                    st.hover_unrolled = true;
                    (true, st.zone.id)
                } else {
                    (false, st.zone.id)
                }
            };
            if should_unroll {
                post_event(UiEvent::ZoneToggleRoll {
                    zone_id: zid,
                    collapsed: false,
                });
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let (should_roll, zid) = {
                let mut st = st_ref.borrow_mut();
                st.tracking_mouse = false;
                st.header_hover = false;
                if st.hover_unrolled {
                    st.hover_unrolled = false;
                    (true, st.zone.id)
                } else {
                    (false, st.zone.id)
                }
            };
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            if should_roll {
                post_event(UiEvent::ZoneToggleRoll {
                    zone_id: zid,
                    collapsed: true,
                });
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = unsafe { GetKeyState(0x11) < 0 };
            let shift = unsafe { GetKeyState(0x10) < 0 };
            if st_ref.borrow().edit_kind != EditKind::None {
                if vk == 0x0D {
                    finish_edit(&st_rc, true);
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                } else if vk == 0x1B {
                    finish_edit(&st_rc, false);
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                return LRESULT(0);
            }
            let (zid, selected) = {
                let st = st_ref.borrow();
                (st.zone.id, st.selected.iter().cloned().collect::<Vec<_>>())
            };
            match vk {
                0x71 => {
                    // F2
                    if let Some(k) = selected.first().cloned() {
                        start_edit(hwnd, &st_rc, EditKind::RenameItem, k);
                    } else {
                        start_edit(hwnd, &st_rc, EditKind::RenameZone, String::new());
                    }
                }
                0x2E if !selected.is_empty() => {
                    let is_basket = st_ref.borrow().zone.basket.is_some();
                    if is_basket {
                        post_event(UiEvent::ZoneBasketRemove {
                            zone_id: zid,
                            keys: selected,
                        });
                    } else {
                        post_event(UiEvent::ZoneItemRecycle {
                            zone_id: zid,
                            keys: selected,
                        });
                    }
                }
                0x08 if st_ref.borrow().filter_text.is_empty() => {
                    let parent = st_ref.borrow().parent_folder();
                    if let Some(folder) = parent {
                        post_event(UiEvent::ZoneNavigateFolder {
                            zone_id: zid,
                            folder,
                        });
                    }
                }
                0x21 if ctrl && shift => {
                    post_event(UiEvent::ZoneReorderTabStep {
                        zone_id: zid,
                        delta: -1,
                    });
                }
                0x22 if ctrl && shift => {
                    post_event(UiEvent::ZoneReorderTabStep {
                        zone_id: zid,
                        delta: 1,
                    });
                }
                0x09 if ctrl => {
                    post_event(UiEvent::ZoneCycleTab { zone_id: zid });
                }
                0x0D if !selected.is_empty() => {
                    for k in selected {
                        post_event(UiEvent::ZoneOpenItem {
                            zone_id: zid,
                            key: k,
                        });
                    }
                }
                0x0D => {
                    let first = {
                        let mut st = st_ref.borrow_mut();
                        if !st.filter_text.is_empty() {
                            let k = st.visible_items().first().map(|i| i.key.clone());
                            st.filter_text.clear();
                            st.rebuild_uia(hwnd.0 as isize);
                            k
                        } else {
                            None
                        }
                    };
                    if let Some(k) = first {
                        post_event(UiEvent::ZoneOpenItem {
                            zone_id: zid,
                            key: k,
                        });
                    }
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                0x1B => {
                    let mut st = st_ref.borrow_mut();
                    if st.drag_mode != DragMode::None {
                        let was_move = st.drag_mode == DragMode::Move
                            || matches!(
                                st.drag_mode,
                                DragMode::ResizeLeft
                                    | DragMode::ResizeRight
                                    | DragMode::ResizeTop
                                    | DragMode::ResizeBottom
                                    | DragMode::ResizeTopLeft
                                    | DragMode::ResizeTopRight
                                    | DragMode::ResizeBottomLeft
                                    | DragMode::ResizeBottomRight
                            );
                        let orig = st.drag_origin_rect;
                        st.drag_mode = DragMode::None;
                        st.drag_tab_id = None;
                        st.selected.clear();
                        if was_move {
                            st.open_rect = orig;
                            st.vis_rect = orig;
                        }
                        st.rebuild_uia(hwnd.0 as isize);
                        drop(st);
                        unsafe {
                            let _ = KillTimer(Some(hwnd), TIMER_MARQUEE_SCROLL);
                            let _ = ReleaseCapture();
                            if was_move {
                                let _ = SetWindowPos(
                                    hwnd,
                                    None,
                                    orig.x as i32,
                                    orig.y as i32,
                                    orig.w.max(120.0) as i32,
                                    orig.h.max(30.0) as i32,
                                    SWP_NOACTIVATE | SWP_NOZORDER,
                                );
                            }
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                        return LRESULT(0);
                    }
                    st.selected.clear();
                    st.filter_text.clear();
                    st.rebuild_uia(hwnd.0 as isize);
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                0x41 if ctrl => {
                    let mut st = st_ref.borrow_mut();
                    let all: Vec<String> =
                        st.visible_items().iter().map(|i| i.key.clone()).collect();
                    st.selected = all.into_iter().collect();
                    st.rebuild_uia(hwnd.0 as isize);
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                0x43 if ctrl && !selected.is_empty() => {
                    post_event(UiEvent::ZoneItemCopy {
                        keys: selected,
                        cut: false,
                    });
                }
                0x58 if ctrl && !selected.is_empty() => {
                    post_event(UiEvent::ZoneItemCopy {
                        keys: selected,
                        cut: true,
                    });
                }
                0x56 if ctrl => {
                    post_event(UiEvent::ZoneItemPaste { zone_id: zid });
                }
                0x5A if ctrl => {
                    post_event(UiEvent::Undo);
                }
                0x46 if ctrl => {
                    start_edit(hwnd, &st_rc, EditKind::Filter, String::new());
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let ctrl = unsafe { GetKeyState(0x11) < 0 };
            let screen_pt = enclave_shell::native::cursor_pos();

            let edge = st_ref.borrow().hit_resize_edge(x, y);
            if edge != DragMode::None {
                let mut st = st_ref.borrow_mut();
                st.drag_mode = edge;
                st.drag_origin_screen = screen_pt;
                st.drag_origin_rect = st.open_rect;
                unsafe {
                    SetCapture(hwnd);
                }
                return LRESULT(0);
            }
            let hhit = st_ref.borrow().hit_header_buttons(x, y);
            match hhit {
                HeaderHit::Roll => {
                    let (zid, col) = {
                        let st = st_ref.borrow();
                        (st.zone.id, st.collapsed)
                    };
                    post_event(UiEvent::ZoneToggleRoll {
                        zone_id: zid,
                        collapsed: !col,
                    });
                    return LRESULT(0);
                }
                HeaderHit::More => {
                    let zid = st_ref.borrow().zone.id;
                    post_event(UiEvent::ZoneOpenMenu {
                        zone_id: zid,
                        x: screen_pt.x,
                        y: screen_pt.y,
                    });
                    return LRESULT(0);
                }
                HeaderHit::Tab(tid) => {
                    let mut st = st_ref.borrow_mut();
                    st.drag_mode = DragMode::TabPending;
                    st.drag_tab_id = Some(tid);
                    st.drag_origin_screen = screen_pt;
                    st.drag_cur_pt = POINT {
                        x: x as i32,
                        y: y as i32,
                    };
                    st.drag_origin_rect = st.open_rect;
                    unsafe {
                        SetCapture(hwnd);
                    }
                    return LRESULT(0);
                }
                HeaderHit::Title => {
                    let mut st = st_ref.borrow_mut();
                    if !st.zone.locked {
                        st.drag_mode = DragMode::Move;
                        st.drag_origin_screen = screen_pt;
                        st.drag_origin_rect = st.open_rect;
                        unsafe {
                            SetCapture(hwnd);
                        }
                    }
                    return LRESULT(0);
                }
                HeaderHit::None => {}
            }
            let hit_subbar = {
                let st = st_ref.borrow();
                let s = st.scale();
                let hh = st.header_h();
                let sh = st.subbar_h();
                if sh > 0.0 && y >= hh && y < hh + sh {
                    if st.in_subfolder() {
                        if x >= 8.0 * s && x <= 34.0 * s {
                            st.parent_folder().map(|f| (1u8, st.zone.id, f, screen_pt))
                        } else {
                            let mut cx = 38.0 * s;
                            let mut hit_crumb = None;
                            for (seg, full) in st.subfolder_crumbs() {
                                let cw = ((seg.len() as f32 * 7.5 + 18.0) * s)
                                    .clamp(40.0 * s, 140.0 * s);
                                if x >= cx && x <= cx + cw {
                                    hit_crumb = Some((1u8, st.zone.id, full, screen_pt));
                                    break;
                                }
                                cx += cw + 4.0 * s;
                            }
                            hit_crumb
                        }
                    } else if st.zone.basket.is_some()
                        && !st.items.is_empty()
                        && x >= 8.0 * s
                        && x <= 154.0 * s
                    {
                        Some((2u8, st.zone.id, String::new(), screen_pt))
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some((kind, zid, folder, sp)) = hit_subbar {
                if kind == 1 {
                    post_event(UiEvent::ZoneNavigateFolder {
                        zone_id: zid,
                        folder,
                    });
                } else {
                    let mut st = st_ref.borrow_mut();
                    st.drag_mode = DragMode::TakeAllPending;
                    st.drag_origin_screen = sp;
                    unsafe {
                        SetCapture(hwnd);
                    }
                }
                return LRESULT(0);
            }
            let hit_details_col = {
                let st = st_ref.borrow();
                let s = st.scale();
                let bt = st.body_top();
                if st.zone.view == View::Details
                    && !st.collapsed
                    && y >= bt
                    && y <= bt + DETAIL_HEADER_H * s
                {
                    let w = st.surface.w as f32;
                    let sort = if x >= w - 90.0 * s {
                        Sort::Size
                    } else if x >= w - 170.0 * s {
                        Sort::Date
                    } else {
                        Sort::Name
                    };
                    Some((st.zone.id, sort))
                } else {
                    None
                }
            };
            if let Some((zid, sort)) = hit_details_col {
                post_event(UiEvent::ZoneSetSort { zone_id: zid, sort });
                return LRESULT(0);
            }
            let hit = st_ref.borrow().hit_item(x, y);
            let mut st = st_ref.borrow_mut();
            if let Some(idx) = hit {
                let key = st.visible_items().get(idx).map(|i| i.key.clone());
                if let Some(k) = key {
                    if !ctrl && !st.selected.contains(&k) {
                        st.selected.clear();
                    }
                    st.selected.insert(k.clone());
                    st.drag_mode = DragMode::ItemPending;
                    st.drag_origin_screen = screen_pt;
                    st.drag_item_key = Some(k);
                    st.rebuild_uia(hwnd.0 as isize);
                    unsafe {
                        SetCapture(hwnd);
                    }
                }
            } else {
                st.marquee_ctrl = ctrl;
                if ctrl {
                    st.marquee_base = st.selected.clone();
                } else {
                    st.selected.clear();
                    st.marquee_base.clear();
                }
                st.drag_mode = DragMode::Marquee;
                st.drag_origin_screen = POINT {
                    x: x as i32,
                    y: y as i32,
                };
                st.drag_cur_pt = POINT {
                    x: x as i32,
                    y: y as i32,
                };
                st.rebuild_uia(hwnd.0 as isize);
                unsafe {
                    SetCapture(hwnd);
                    SetTimer(Some(hwnd), TIMER_MARQUEE_SCROLL, 45, None);
                }
            }
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let (zid, hit_key, is_title) = {
                let st = st_ref.borrow();
                let is_t = matches!(st.hit_header_buttons(x, y), HeaderHit::Title);
                let hk = st
                    .hit_item(x, y)
                    .and_then(|i| st.visible_items().get(i).map(|it| it.key.clone()));
                (st.zone.id, hk, is_t)
            };
            if is_title {
                let col = st_ref.borrow().collapsed;
                post_event(UiEvent::ZoneToggleRoll {
                    zone_id: zid,
                    collapsed: !col,
                });
            } else if let Some(k) = hit_key {
                post_event(UiEvent::ZoneOpenItem {
                    zone_id: zid,
                    key: k,
                });
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let cur_screen = enclave_shell::native::cursor_pos();
            let mode = st_ref.borrow().drag_mode;
            if mode == DragMode::None {
                let need_track = {
                    let mut st = st_ref.borrow_mut();
                    if !st.tracking_mouse {
                        st.tracking_mouse = true;
                        true
                    } else {
                        false
                    }
                };
                if need_track {
                    let mut tme = windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<
                            windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT,
                        >() as u32,
                        dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::TME_HOVER
                            | windows::Win32::UI::Input::KeyboardAndMouse::TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 250,
                    };
                    unsafe {
                        let _ =
                            windows::Win32::UI::Input::KeyboardAndMouse::TrackMouseEvent(&mut tme);
                    }
                }
                let h = st_ref.borrow().hit_item(x, y);
                let mut st = st_ref.borrow_mut();
                let hh_now = y >= 0.0 && y <= st.header_h();
                if h != st.hover_item || hh_now != st.header_hover {
                    st.hover_item = h;
                    st.header_hover = hh_now;
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                return LRESULT(0);
            }
            if mode == DragMode::TabPending {
                let mut st = st_ref.borrow_mut();
                st.drag_cur_pt = POINT {
                    x: x as i32,
                    y: y as i32,
                };
                return LRESULT(0);
            }
            if mode == DragMode::TakeAllPending {
                let (ox, oy, zid, all_keys) = {
                    let st = st_ref.borrow();
                    (
                        st.drag_origin_screen.x,
                        st.drag_origin_screen.y,
                        st.zone.id,
                        st.items.iter().map(|i| i.key.clone()).collect::<Vec<_>>(),
                    )
                };
                if (cur_screen.x - ox).abs() > 5 || (cur_screen.y - oy).abs() > 5 {
                    st_ref.borrow_mut().drag_mode = DragMode::None;
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    let eff = start_drag(all_keys.clone());
                    if eff == windows::Win32::System::Ole::DROPEFFECT_MOVE
                        || eff == windows::Win32::System::Ole::DROPEFFECT_COPY
                    {
                        post_event(UiEvent::ZoneBasketDragOut {
                            zone_id: zid,
                            keys: all_keys,
                            copy: eff == windows::Win32::System::Ole::DROPEFFECT_COPY,
                        });
                    }
                }
                return LRESULT(0);
            }
            if mode == DragMode::ItemPending {
                let (ox, oy, selected) = {
                    let st = st_ref.borrow();
                    (
                        st.drag_origin_screen.x,
                        st.drag_origin_screen.y,
                        st.selected.iter().cloned().collect::<Vec<_>>(),
                    )
                };
                if (cur_screen.x - ox).abs() > 5 || (cur_screen.y - oy).abs() > 5 {
                    st_ref.borrow_mut().drag_mode = DragMode::None;
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    let _ = start_drag(selected);
                }
                return LRESULT(0);
            }
            if mode == DragMode::Marquee {
                let mut st = st_ref.borrow_mut();
                st.drag_cur_pt = POINT {
                    x: x as i32,
                    y: y as i32,
                };
                let x0 = st.drag_origin_screen.x.min(st.drag_cur_pt.x) as f32;
                let y0 = st.drag_origin_screen.y.min(st.drag_cur_pt.y) as f32;
                let x1 = st.drag_origin_screen.x.max(st.drag_cur_pt.x) as f32;
                let y1 = st.drag_origin_screen.y.max(st.drag_cur_pt.y) as f32;
                let w = st.surface.w as f32;
                let mut touched = HashSet::new();
                for (i, it) in st.visible_items().iter().enumerate() {
                    let r = st.item_rect(i, w);
                    if r.left < x1 && r.right > x0 && r.top < y1 && r.bottom > y0 {
                        touched.insert(it.key.clone());
                    }
                }
                st.selected = if st.marquee_ctrl {
                    st.marquee_base
                        .symmetric_difference(&touched)
                        .cloned()
                        .collect()
                } else {
                    touched
                };
                st.rebuild_uia(hwnd.0 as isize);
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                return LRESULT(0);
            }
            // Déplacement / redimensionnement (magnétisme contournable via Alt)
            let alt = unsafe { GetKeyState(0x12) < 0 };
            let mut st = st_ref.borrow_mut();
            let dx = (cur_screen.x - st.drag_origin_screen.x) as f64;
            let dy = (cur_screen.y - st.drag_origin_screen.y) as f64;
            let o = st.drag_origin_rect;
            let min_w = Layout::MIN_W * st.monitor.scale;
            let min_h = Layout::MIN_H * st.monitor.scale;
            let mut next = match mode {
                DragMode::Move => BoxRect::new(o.x + dx, o.y + dy, o.w, o.h),
                DragMode::ResizeRight => BoxRect::new(o.x, o.y, (o.w + dx).max(min_w), o.h),
                DragMode::ResizeBottom => BoxRect::new(o.x, o.y, o.w, (o.h + dy).max(min_h)),
                DragMode::ResizeLeft => {
                    let nw = (o.w - dx).max(min_w);
                    BoxRect::new(o.right() - nw, o.y, nw, o.h)
                }
                DragMode::ResizeTop => {
                    let nh = (o.h - dy).max(min_h);
                    BoxRect::new(o.x, o.bottom() - nh, o.w, nh)
                }
                DragMode::ResizeBottomRight => {
                    BoxRect::new(o.x, o.y, (o.w + dx).max(min_w), (o.h + dy).max(min_h))
                }
                DragMode::ResizeBottomLeft => {
                    let nw = (o.w - dx).max(min_w);
                    BoxRect::new(o.right() - nw, o.y, nw, (o.h + dy).max(min_h))
                }
                DragMode::ResizeTopRight => {
                    let nh = (o.h - dy).max(min_h);
                    BoxRect::new(o.x, o.bottom() - nh, (o.w + dx).max(min_w), nh)
                }
                DragMode::ResizeTopLeft => {
                    let nw = (o.w - dx).max(min_w);
                    let nh = (o.h - dy).max(min_h);
                    BoxRect::new(o.right() - nw, o.bottom() - nh, nw, nh)
                }
                _ => o,
            };
            if st.snap_enabled && !alt {
                let gap = Layout::GAP * st.monitor.scale;
                let reach = 10.0 * st.monitor.scale;
                next = if mode == DragMode::Move {
                    Layout::snap_move(next, &st.other_rects, st.monitor.work, gap, reach)
                } else {
                    Layout::snap_size(next, &st.other_rects, st.monitor.work, gap, reach)
                };
            }
            st.open_rect = next;
            let vr = Layout::visible(&st.zone, next, st.monitor.scale, st.collapsed);
            st.vis_rect = vr;
            let eng = st.engine.clone();
            let _ = st
                .surface
                .ensure_size(&eng, vr.w.max(120.0) as u32, vr.h.max(30.0) as u32);
            drop(st);
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    vr.x as i32,
                    vr.y as i32,
                    vr.w.max(120.0) as i32,
                    vr.h.max(30.0) as i32,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let sp = enclave_shell::native::cursor_pos();
            let (
                mode,
                zid,
                rect,
                orig_rect,
                tab_id,
                orig_sp,
                cur_client,
                tabs_snapshot,
                s_scale,
                w_px,
            ) = {
                let mut st = st_ref.borrow_mut();
                let m = st.drag_mode;
                st.drag_mode = DragMode::None;
                let tid = st.drag_tab_id.take();
                let osp = st.drag_origin_screen;
                let orect = st.drag_origin_rect;
                let ccp = st.drag_cur_pt;
                let ts: Vec<Uuid> = st.tabs.iter().map(|z| z.id).collect();
                (
                    m,
                    st.zone.id,
                    st.open_rect,
                    orect,
                    tid,
                    osp,
                    ccp,
                    ts,
                    st.scale(),
                    st.surface.w as f32,
                )
            };
            let rect_changed = (rect.x - orig_rect.x).abs() > 1.0
                || (rect.y - orig_rect.y).abs() > 1.0
                || (rect.w - orig_rect.w).abs() > 1.0
                || (rect.h - orig_rect.h).abs() > 1.0;
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_MARQUEE_SCROLL);
                let _ = ReleaseCapture();
            }
            if mode == DragMode::TakeAllPending {
                post_event(UiEvent::ZoneTakeAllMenu {
                    zone_id: zid,
                    x: sp.x,
                    y: sp.y,
                });
            } else if mode == DragMode::TabPending
                && let Some(tid) = tab_id
            {
                let dy = (sp.y - orig_sp.y).abs();
                let dx = (sp.x - orig_sp.x).abs();
                if dy > (38.0 * s_scale) as i32 && tabs_snapshot.len() > 1 {
                    let nr = BoxRect::new(
                        (sp.x - 100).max(0) as f64,
                        (sp.y - 16).max(0) as f64,
                        rect.w,
                        rect.h,
                    );
                    post_event(UiEvent::ZoneSplitTabAt {
                        zone_id: tid,
                        rect: nr,
                    });
                } else if dx > (18.0 * s_scale) as i32 && tabs_snapshot.len() > 1 {
                    let btn_w = 26.0 * s_scale;
                    let max_x = w_px - btn_w * 2.0 - 8.0 * s_scale;
                    let tab_w =
                        ((max_x - 8.0 * s_scale) / tabs_snapshot.len() as f32).min(130.0 * s_scale);
                    let idx = ((cur_client.x as f32 - 8.0 * s_scale) / tab_w).floor() as isize;
                    let before_id = if idx < 0 {
                        tabs_snapshot.first().copied()
                    } else if (idx as usize) >= tabs_snapshot.len() {
                        None
                    } else {
                        tabs_snapshot.get(idx as usize).copied()
                    };
                    if before_id != Some(tid) {
                        post_event(UiEvent::ZoneReorderTab {
                            zone_id: tid,
                            before_id,
                        });
                    }
                } else {
                    post_event(UiEvent::ZoneSelectTab { zone_id: tid });
                }
            } else if mode == DragMode::Move {
                if rect_changed {
                    post_event(UiEvent::ZoneMoveOrSize {
                        zone_id: zid,
                        rect,
                        is_resize: false,
                    });
                    post_event(UiEvent::ZoneMergeAtPoint {
                        from_id: zid,
                        x: sp.x,
                        y: sp.y,
                    });
                }
            } else if matches!(
                mode,
                DragMode::ResizeLeft
                    | DragMode::ResizeRight
                    | DragMode::ResizeTop
                    | DragMode::ResizeBottom
                    | DragMode::ResizeTopLeft
                    | DragMode::ResizeTopRight
                    | DragMode::ResizeBottomLeft
                    | DragMode::ResizeBottomRight
            ) && rect_changed
            {
                post_event(UiEvent::ZoneMoveOrSize {
                    zone_id: zid,
                    rect,
                    is_resize: true,
                });
            }
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let sp = enclave_shell::native::cursor_pos();
            let shift = unsafe { GetKeyState(0x10) < 0 };
            let (zid, hit_key, selected) = {
                let mut st = st_ref.borrow_mut();
                let hk = st
                    .hit_item(x, y)
                    .and_then(|i| st.visible_items().get(i).map(|it| it.key.clone()));
                if let Some(ref k) = hk
                    && !st.selected.contains(k)
                {
                    st.selected.clear();
                    st.selected.insert(k.clone());
                }
                (
                    st.zone.id,
                    hk,
                    st.selected.iter().cloned().collect::<Vec<_>>(),
                )
            };
            if hit_key.is_some() && !selected.is_empty() {
                post_event(UiEvent::ZoneItemMenu {
                    zone_id: zid,
                    keys: selected,
                    x: sp.x,
                    y: sp.y,
                    extended: shift,
                });
            } else {
                post_event(UiEvent::ZoneOpenMenu {
                    zone_id: zid,
                    x: sp.x,
                    y: sp.y,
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
            paint_zone(&mut st_ref.borrow_mut(), rc);
            let _ = st_ref.borrow_mut().surface.present(hdc, None);
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_zone(st: &mut ZoneState, rc: RECT) {
    let w = (rc.right - rc.left).max(1) as f32;
    let h = (rc.bottom - rc.top).max(1) as f32;
    let s = st.scale();
    let pal = st.theme.palette;
    let hh = st.header_h();
    let opacity = st.zone.opacity.unwrap_or(1.0).clamp(0.62, 1.0) as f32;
    let tint = st
        .zone
        .tint
        .as_deref()
        .and_then(|n| zone_tint_color(n, pal.dark));
    let raw_fam = st.theme.title_font.as_deref().unwrap_or("Segoe UI");
    let title_fam = if ZoneState::is_symbol_font(raw_fam) {
        "Segoe UI"
    } else {
        raw_fam
    };
    let title_align = match st.theme.title_align {
        TitleAlign::Left => 0,
        TitleAlign::Center => 1,
        TitleAlign::Right => 2,
    };

    let title_fmt = st
        .engine
        .text_format(
            title_fam,
            13.0 * s,
            st.theme.title_bold,
            st.theme.title_italic,
            false,
            title_align,
            true,
        )
        .ok();
    let tab_fmt = st
        .engine
        .text_format(
            title_fam,
            13.0 * s,
            st.theme.title_bold,
            st.theme.title_italic,
            false,
            0,
            true,
        )
        .ok();
    let title_left_fmt = st
        .engine
        .text_format(
            title_fam,
            13.0 * s,
            st.theme.title_bold,
            st.theme.title_italic,
            false,
            0,
            true,
        )
        .ok();
    let icon_fmt = st
        .engine
        .text_format("Segoe Fluent Icons", 12.0 * s, false, false, false, 1, true)
        .ok();
    let label_fmt = st
        .engine
        .text_format("Segoe UI", 11.5 * s, false, false, true, 1, false)
        .ok();
    let row_fmt = st
        .engine
        .text_format("Segoe UI", 12.0 * s, false, false, false, 0, true)
        .ok();
    let meta_fmt = st
        .engine
        .text_format("Segoe UI", 11.0 * s, false, false, false, 2, true)
        .ok();

    let rt = st.surface.rt.clone();
    let full = D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: w,
        bottom: h,
    };
    let header_r = D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: w,
        bottom: hh,
    };
    let body_r = D2D_RECT_F {
        left: 0.0,
        top: hh,
        right: w,
        bottom: h,
    };

    // SAFETY: BeginDraw/EndDraw appariés sur render target logiciel WIC.
    unsafe {
        rt.BeginDraw();
        rt.Clear(Some(&pal.window.to_d2d()));

        // Fond d'écran flouté partagé + grain 1,8 %
        if !pal.high_contrast
            && let Some(ref wall) = st.wall
        {
            draw_wall_slice(&st.engine, &rt, wall, st.monitor.bounds, st.vis_rect, full);
        }

        // Voiles de contraste (opacité personnalisable 62-100 %)
        fill_rect(&rt, header_r, pal.zone_header_scrim.mul_alpha(opacity));
        if !st.collapsed {
            fill_rect(&rt, body_r, pal.zone_body_scrim.mul_alpha(opacity));
        }
        if let Some(tc) = tint {
            fill_rect(&rt, full, tc.mul_alpha(0.10));
            fill_rect(
                &rt,
                D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: w,
                    bottom: 2.0 * s,
                },
                tc,
            );
        }
        if st.zone.is_inbox {
            fill_rect(
                &rt,
                D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: w,
                    bottom: 2.5 * s,
                },
                Rgba::rgb(0xFB, 0xBF, 0x24),
            );
        }
        if st.drop_hover {
            fill_rect(&rt, full, pal.zone_drop_fill);
        }

        // Barre de titre / onglets
        let btn_w = 26.0 * s;
        let more_x0 = w - btn_w - 4.0 * s;
        let roll_x0 = more_x0 - btn_w;
        let idle_right_limit = if st.header_hover {
            roll_x0 - 4.0 * s
        } else {
            w - btn_w - 4.0 * s
        };
        if st.tabs.len() > 1 {
            let max_x = roll_x0 - 4.0 * s;
            let tab_w = ((max_x - 8.0 * s) / st.tabs.len() as f32).min(130.0 * s);
            for (i, tb) in st.tabs.iter().enumerate() {
                let tr = D2D_RECT_F {
                    left: 8.0 * s + i as f32 * tab_w,
                    top: 3.0 * s,
                    right: 8.0 * s + (i + 1) as f32 * tab_w - 2.0 * s,
                    bottom: hh - 3.0 * s,
                };
                if tb.id == st.zone.id {
                    fill_round_rect(&rt, tr, 4.0 * s, pal.zone_selection_fill);
                }
                if let Some(ref f) = tab_fmt {
                    draw_text(&rt, &tb.title, f, tr, pal.text);
                }
            }
        } else {
            let mut tx = 10.0 * s;
            let glyph = if st.zone.private {
                Some(GLYPH_PRIVATE)
            } else if st.zone.is_inbox {
                Some(GLYPH_INBOX)
            } else if st.zone.folder.is_some() {
                Some(GLYPH_FOLDER)
            } else if st.zone.query.is_some() {
                Some(GLYPH_SMART)
            } else if st.zone.basket.is_some() {
                Some(GLYPH_BASKET)
            } else {
                None
            };
            if let (Some(g), Some(gf)) = (glyph, icon_fmt.as_ref()) {
                draw_text(
                    &rt,
                    g,
                    gf,
                    D2D_RECT_F {
                        left: tx,
                        top: 0.0,
                        right: tx + 18.0 * s,
                        bottom: hh,
                    },
                    pal.zone_accent_text,
                );
                tx += 20.0 * s;
            }
            if st.zone.locked
                && let Some(ref gf) = icon_fmt
            {
                draw_text(
                    &rt,
                    GLYPH_LOCKED,
                    gf,
                    D2D_RECT_F {
                        left: tx,
                        top: 0.0,
                        right: tx + 16.0 * s,
                        bottom: hh,
                    },
                    pal.zone_muted,
                );
                tx += 18.0 * s;
            }
            let title_r = match st.theme.title_align {
                TitleAlign::Center => {
                    let est_w = st.zone.title.chars().count() as f32 * 7.2 * s;
                    let safe_w = (w - 2.0 * tx.max(w - idle_right_limit)).max(0.0);
                    if est_w <= safe_w {
                        D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: w,
                            bottom: hh,
                        }
                    } else {
                        D2D_RECT_F {
                            left: tx,
                            top: 0.0,
                            right: idle_right_limit,
                            bottom: hh,
                        }
                    }
                }
                TitleAlign::Right => D2D_RECT_F {
                    left: tx,
                    top: 0.0,
                    right: idle_right_limit,
                    bottom: hh,
                },
                TitleAlign::Left => D2D_RECT_F {
                    left: tx,
                    top: 0.0,
                    right: idle_right_limit,
                    bottom: hh,
                },
            };
            let is_clipped_center =
                st.theme.title_align == TitleAlign::Center && title_r.left > 0.0;
            if let Some(tf) = if is_clipped_center {
                title_left_fmt.as_ref()
            } else {
                title_fmt.as_ref()
            } {
                draw_text(&rt, &st.zone.title, tf, title_r, pal.text);
            }
        }
        if let Some(ref gf) = icon_fmt {
            let roll_draw_x0 = if st.header_hover {
                roll_x0
            } else {
                w - btn_w - 4.0 * s
            };
            let roll_draw_x1 = roll_draw_x0 + btn_w;
            draw_text(
                &rt,
                if st.collapsed {
                    GLYPH_CHEVRON_DOWN
                } else {
                    GLYPH_CHEVRON_UP
                },
                gf,
                D2D_RECT_F {
                    left: roll_draw_x0,
                    top: 0.0,
                    right: roll_draw_x1,
                    bottom: hh,
                },
                if st.header_hover {
                    pal.zone_muted
                } else {
                    pal.zone_muted.mul_alpha(0.35)
                },
            );
            if st.header_hover {
                draw_text(
                    &rt,
                    GLYPH_MORE,
                    gf,
                    D2D_RECT_F {
                        left: more_x0,
                        top: 0.0,
                        right: w - 4.0 * s,
                        bottom: hh,
                    },
                    pal.zone_muted,
                );
            }
        }

        // Corps (Icônes / Liste / Détails)
        if !st.collapsed {
            let bt = st.body_top();
            draw_line(&rt, 0.0, hh, w, hh, pal.zone_inner_highlight, 1.0);
            if st.in_subfolder() {
                let back_r = D2D_RECT_F {
                    left: 8.0 * s,
                    top: hh + 2.0 * s,
                    right: 34.0 * s,
                    bottom: bt - 2.0 * s,
                };
                fill_round_rect(&rt, back_r, 4.0 * s, pal.subtle);
                if let Some(ref rf) = row_fmt {
                    draw_text(&rt, "←", rf, back_r, pal.text);
                }
                let mut cx = 38.0 * s;
                for (seg, _) in st.subfolder_crumbs() {
                    let cw = ((seg.len() as f32 * 7.5 + 18.0) * s).clamp(40.0 * s, 140.0 * s);
                    let cr = D2D_RECT_F {
                        left: cx,
                        top: hh + 2.0 * s,
                        right: cx + cw,
                        bottom: bt - 2.0 * s,
                    };
                    fill_round_rect(&rt, cr, 4.0 * s, pal.subtle);
                    if let Some(ref rf) = row_fmt {
                        draw_text(&rt, &seg, rf, cr, pal.text);
                    }
                    cx += cw + 4.0 * s;
                }
            } else if st.zone.basket.is_some() && !st.items.is_empty() {
                let count_str = fmt_count_fr(st.items.len());
                let take_lbl = fmt("BasketTake", &[&count_str]).replace("{0:N0}", &count_str);
                let br = D2D_RECT_F {
                    left: 8.0 * s,
                    top: hh + 2.0 * s,
                    right: 154.0 * s,
                    bottom: bt - 2.0 * s,
                };
                fill_round_rect(&rt, br, 4.0 * s, pal.accent_primary_fill);
                if let Some(ref rf) = row_fmt {
                    draw_text(&rt, &take_lbl, rf, br, pal.on_accent);
                }
            }
            if st.zone.view == View::Details {
                let hdr = D2D_RECT_F {
                    left: BODY_PAD * s,
                    top: bt,
                    right: w - BODY_PAD * s,
                    bottom: bt + DETAIL_HEADER_H * s,
                };
                if let Some(ref mf) = meta_fmt {
                    draw_text(
                        &rt,
                        t("ByName"),
                        &row_fmt.clone().unwrap(),
                        hdr,
                        pal.zone_muted,
                    );
                    draw_text(
                        &rt,
                        "Modifié",
                        mf,
                        D2D_RECT_F {
                            left: hdr.right - 165.0 * s,
                            top: hdr.top,
                            right: hdr.right - 88.0 * s,
                            bottom: hdr.bottom,
                        },
                        pal.zone_muted,
                    );
                    draw_text(
                        &rt,
                        t("BySize"),
                        mf,
                        D2D_RECT_F {
                            left: hdr.right - 90.0 * s,
                            top: hdr.top,
                            right: hdr.right - 4.0 * s,
                            bottom: hdr.bottom,
                        },
                        pal.zone_muted,
                    );
                }
                draw_line(
                    &rt,
                    hdr.left,
                    hdr.bottom,
                    hdr.right,
                    hdr.bottom,
                    pal.divider,
                    1.0,
                );
            }

            let all_vis: Vec<Item> = st.visible_items().into_iter().cloned().collect();
            if all_vis.is_empty()
                && st.zone.basket.is_some()
                && st.filter_text.trim().is_empty()
                && let Some(ref rf) = row_fmt
            {
                draw_text(
                    &rt,
                    t("BasketHint"),
                    rf,
                    D2D_RECT_F {
                        left: BODY_PAD * s + 8.0 * s,
                        top: bt + 16.0 * s,
                        right: (w - BODY_PAD * s - 8.0 * s).max(40.0),
                        bottom: bt + 72.0 * s,
                    },
                    pal.zone_muted,
                );
            } else if all_vis.is_empty()
                && !st.filter_text.trim().is_empty()
                && let Some(ref rf) = row_fmt
            {
                draw_text(
                    &rt,
                    t("NoMatch"),
                    rf,
                    D2D_RECT_F {
                        left: BODY_PAD * s + 8.0 * s,
                        top: bt + 16.0 * s,
                        right: w - BODY_PAD * s,
                        bottom: bt + 48.0 * s,
                    },
                    pal.zone_muted,
                );
            }
            let total_vis = all_vis.len();
            let vis: Vec<(usize, Item)> = all_vis
                .into_iter()
                .take(MAX_VISIBLE_CELLS)
                .enumerate()
                .collect();
            for (i, it) in vis {
                let r = st.item_rect(i, w);
                if r.bottom < hh || r.top > h {
                    continue;
                }
                let is_sel = st.selected.contains(&it.key);
                let is_hov = st.hover_item == Some(i);
                if is_sel {
                    fill_round_rect(&rt, r, 5.0 * s, pal.zone_selection_fill);
                } else if is_hov {
                    fill_round_rect(&rt, r, 5.0 * s, pal.zone_hover_fill);
                }
                let icon = st.icons.get(&it.key.to_lowercase()).cloned();
                match st.zone.view {
                    View::Icons => {
                        let ix = r.left + ((r.right - r.left) - ICON_SIZE * s) / 2.0;
                        let iy = r.top + 8.0 * s;
                        let ir = D2D_RECT_F {
                            left: ix,
                            top: iy,
                            right: ix + ICON_SIZE * s,
                            bottom: iy + ICON_SIZE * s,
                        };
                        if let Some(ic) = icon
                            && let Ok(bmp) = st.engine.bitmap_from_icon(&rt, &ic)
                        {
                            rt.DrawBitmap(
                                &bmp,
                                Some(&ir),
                                1.0,
                                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                None,
                            );
                        } else {
                            fill_round_rect(
                                &rt,
                                ir,
                                6.0 * s,
                                tint.unwrap_or(pal.accent).mul_alpha(0.35),
                            );
                        }
                        if let Some(ref lf) = label_fmt {
                            let lr = D2D_RECT_F {
                                left: r.left + 2.0 * s,
                                top: iy + ICON_SIZE * s + 4.0 * s,
                                right: r.right - 2.0 * s,
                                bottom: r.bottom - 2.0 * s,
                            };
                            draw_text(&rt, &it.name, lf, lr, pal.text);
                        }
                    }
                    View::List | View::Details => {
                        let iy = r.top + ((r.bottom - r.top) - LIST_ICON * s) / 2.0;
                        let ir = D2D_RECT_F {
                            left: r.left + 4.0 * s,
                            top: iy,
                            right: r.left + 4.0 * s + LIST_ICON * s,
                            bottom: iy + LIST_ICON * s,
                        };
                        if let Some(ic) = icon
                            && let Ok(bmp) = st.engine.bitmap_from_icon(&rt, &ic)
                        {
                            rt.DrawBitmap(
                                &bmp,
                                Some(&ir),
                                1.0,
                                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                None,
                            );
                        } else {
                            fill_round_rect(
                                &rt,
                                ir,
                                3.0 * s,
                                tint.unwrap_or(pal.accent).mul_alpha(0.35),
                            );
                        }
                        let right_pad = if st.zone.view == View::Details {
                            160.0 * s
                        } else {
                            6.0 * s
                        };
                        if let Some(ref rf) = row_fmt {
                            draw_text(
                                &rt,
                                &it.name,
                                rf,
                                D2D_RECT_F {
                                    left: ir.right + 8.0 * s,
                                    top: r.top,
                                    right: (r.right - right_pad).max(ir.right + 24.0),
                                    bottom: r.bottom,
                                },
                                pal.text,
                            );
                        }
                        if st.zone.view == View::Details
                            && let Some(ref mf) = meta_fmt
                        {
                            let sz = if it.folder {
                                String::new()
                            } else {
                                format_size(it.size)
                            };
                            draw_text(
                                &rt,
                                &sz,
                                mf,
                                D2D_RECT_F {
                                    left: r.right - 85.0 * s,
                                    top: r.top,
                                    right: r.right - 4.0 * s,
                                    bottom: r.bottom,
                                },
                                pal.zone_muted,
                            );
                            if let Some(dt) = it.modified {
                                let dstr = format_date_time_short(dt);
                                draw_text(
                                    &rt,
                                    &dstr,
                                    mf,
                                    D2D_RECT_F {
                                        left: r.right - 165.0 * s,
                                        top: r.top,
                                        right: r.right - 88.0 * s,
                                        bottom: r.bottom,
                                    },
                                    pal.zone_muted,
                                );
                            }
                        }
                    }
                }
            }

            if total_vis > MAX_VISIBLE_CELLS
                && let Some(ref mf) = meta_fmt
            {
                let extra = total_vis - MAX_VISIBLE_CELLS;
                let more_txt =
                    fmt("More", &[&extra.to_string()]).replace("{0:N0}", &extra.to_string());
                draw_text(
                    &rt,
                    &more_txt,
                    mf,
                    D2D_RECT_F {
                        left: BODY_PAD * s,
                        top: h - 22.0 * s,
                        right: w - BODY_PAD * s,
                        bottom: h - 2.0 * s,
                    },
                    pal.zone_muted,
                );
            }

            // Rectangle de sélection lasso
            if st.drag_mode == DragMode::Marquee {
                let mr = D2D_RECT_F {
                    left: st.drag_origin_screen.x.min(st.drag_cur_pt.x) as f32,
                    top: st.drag_origin_screen.y.min(st.drag_cur_pt.y) as f32,
                    right: st.drag_origin_screen.x.max(st.drag_cur_pt.x) as f32,
                    bottom: st.drag_origin_screen.y.max(st.drag_cur_pt.y) as f32,
                };
                fill_rect(&rt, mr, pal.zone_selection_fill);
                draw_rect_dashed(
                    &rt,
                    mr,
                    pal.zone_active_border,
                    1.0,
                    st.engine.dashed_stroke.as_ref(),
                );
            }
        }

        // Double bordure (ou pointillée pour une zone discrète, 2 px en contraste élevé)
        let lw = pal.zone_line_px;
        let outer_col = if st.zone.private {
            pal.accent
        } else if st.drop_hover {
            pal.zone_active_border
        } else {
            pal.zone_outer_border
        };
        if st.zone.private {
            draw_round_rect(
                &rt,
                D2D_RECT_F {
                    left: lw / 2.0,
                    top: lw / 2.0,
                    right: w - lw / 2.0,
                    bottom: h - lw / 2.0,
                },
                8.0 * s,
                outer_col,
                lw.max(1.2),
                st.engine.dashed_stroke.as_ref(),
            );
        } else {
            draw_round_rect(
                &rt,
                D2D_RECT_F {
                    left: lw / 2.0,
                    top: lw / 2.0,
                    right: w - lw / 2.0,
                    bottom: h - lw / 2.0,
                },
                8.0 * s,
                outer_col,
                lw,
                None,
            );
            if !pal.high_contrast {
                draw_round_rect(
                    &rt,
                    D2D_RECT_F {
                        left: 1.5,
                        top: 1.5,
                        right: w - 1.5,
                        bottom: h - 1.5,
                    },
                    7.0 * s,
                    pal.zone_inner_highlight,
                    1.0,
                    None,
                );
            }
        }

        let _ = rt.EndDraw(None, None);
    }
}

struct OpacityPopState {
    owner: HWND,
    zone_rc: Rc<RefCell<ZoneState>>,
    slider: HWND,
    zone_id: Uuid,
    initial_pct: i32,
    committed: bool,
}

unsafe extern "system" fn opacity_pop_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<OpacityPopState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<OpacityPopState> };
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
        WM_HSCROLL => {
            let st = st_ref.borrow();
            let pos = unsafe { SendMessageW(st.slider, TBM_GETPOS, None, None).0 as i32 };
            let pct = clamp_opacity_pct(pos);
            st.zone_rc.borrow_mut().zone.opacity = Some(pct as f64 / 100.0);
            unsafe {
                let _ = InvalidateRect(Some(st.owner), None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == 0x1B || wparam.0 == 0x0D => {
            let (commit, zid, pct) = {
                let mut st = st_ref.borrow_mut();
                let pos = unsafe { SendMessageW(st.slider, TBM_GETPOS, None, None).0 as i32 };
                let p = clamp_opacity_pct(pos);
                let first = !st.committed;
                st.committed = true;
                (
                    first,
                    st.zone_id,
                    if wparam.0 == 0x1B { st.initial_pct } else { p },
                )
            };
            if commit {
                if wparam.0 == 0x1B {
                    st_ref.borrow().zone_rc.borrow_mut().zone.opacity = Some(pct as f64 / 100.0);
                    unsafe {
                        let _ = InvalidateRect(Some(st_ref.borrow().owner), None, false);
                    }
                } else {
                    post_event(UiEvent::ZoneSetOpacity {
                        zone_id: zid,
                        opacity: pct as f64 / 100.0,
                    });
                }
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            let (commit, zid, pct) = {
                let mut st = st_ref.borrow_mut();
                let pos = unsafe { SendMessageW(st.slider, TBM_GETPOS, None, None).0 as i32 };
                let p = clamp_opacity_pct(pos);
                let first = !st.committed;
                st.committed = true;
                (first && p != st.initial_pct, st.zone_id, p)
            };
            if commit {
                post_event(UiEvent::ZoneSetOpacity {
                    zone_id: zid,
                    opacity: pct as f64 / 100.0,
                });
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn show_opacity_popover(owner: HWND, zone_rc: &Rc<RefCell<ZoneState>>, x: i32, y: i32) {
    let cls = wide("Enclave.Opacity");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(opacity_pop_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(
            (windows::Win32::Graphics::Gdi::COLOR_WINDOW.0 + 1) as *mut _,
        ),
        ..Default::default()
    };
    let (zid, cur_pct) = {
        let z = zone_rc.borrow();
        (
            z.zone.id,
            clamp_opacity_pct((z.zone.opacity.unwrap_or(1.0) * 100.0).round() as i32),
        )
    };
    // SAFETY: fenêtre popup temporaire contenant un contrôle natif msctls_trackbar32 (UIA Slider).
    unsafe {
        RegisterClassW(&wc);
        let title = wide("Opacité");
        let Ok(pop) = CreateWindowExW(
            WS_EX_TOOLWINDOW | windows::Win32::UI::WindowsAndMessaging::WS_EX_TOPMOST,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | windows::Win32::UI::WindowsAndMessaging::WS_BORDER,
            x,
            y,
            240,
            46,
            Some(owner),
            None,
            None,
            None,
        ) else {
            return;
        };
        set_rounded_corners(pop);
        let tb_cls = wide("msctls_trackbar32");
        let slider = CreateWindowExW(
            Default::default(),
            PCWSTR(tb_cls.as_ptr()),
            PCWSTR::null(),
            WS_CHILD | windows::Win32::UI::WindowsAndMessaging::WS_VISIBLE,
            10,
            8,
            220,
            30,
            Some(pop),
            None,
            None,
            None,
        )
        .unwrap_or_default();
        let _ = SendMessageW(slider, TBM_SETRANGEMIN, Some(WPARAM(1)), Some(LPARAM(62)));
        let _ = SendMessageW(slider, TBM_SETRANGEMAX, Some(WPARAM(1)), Some(LPARAM(100)));
        let _ = SendMessageW(
            slider,
            TBM_SETPOS,
            Some(WPARAM(1)),
            Some(LPARAM(cur_pct as isize)),
        );
        let state = Rc::new(RefCell::new(OpacityPopState {
            owner,
            zone_rc: zone_rc.clone(),
            slider,
            zone_id: zid,
            initial_pct: cur_pct,
            committed: false,
        }));
        SetWindowLongPtrW(pop, GWLP_USERDATA, Rc::into_raw(state) as isize);
        let _ = ShowWindow(pop, windows::Win32::UI::WindowsAndMessaging::SW_SHOW);
        let _ = SetFocus(Some(slider));
    }
}
