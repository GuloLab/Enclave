//! Fenêtre de réglages (`Enclave.Settings`) à 5 pages entièrement interactives :
//! Options (thème, titres, survol, magnétisme, dialogues, autostart, capture clavier Peek) /
//! Règles (brouillons, ajout/édition/ordre/suppression, aperçu `Config::effect`, Appliquer/Abandonner, « Les ranger aussi ») /
//! Contextes (ajout/édition/actif/app/bureau virtuel/écrans/actions par zone/statut live) /
//! Dispositions (enregistrement, diff prévisualisé, restaurer, ramener les absentes) /
//! Ménage (scan asynchrone 4 groupes ordonnés, cases individuelles, Corbeille).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use chrono::Local;
use enclave_core::{
    Act, Cleanup, Config, Context, Filter, Finding, Flaw, Item, Kind, Rule, Settings, Shortcut,
    Situation, Snapshot, ThemeChoice, TitleAlign, Zone,
};
use enclave_shell::VirtualDesktops;
use enclave_shell::native::{guard_window, set_dark_titlebar, set_rounded_corners};
use uuid::Uuid;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL,
    CBN_SELCHANGE, CBS_DROPDOWNLIST, CallWindowProcW, CreateWindowExW, DefWindowProcW,
    DestroyWindow, EN_CHANGE, ES_READONLY, GWLP_USERDATA, GWLP_WNDPROC, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, HMENU, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT,
    LB_SETCURSEL, LBN_DBLCLK, LBN_SELCHANGE, PostMessageW, RegisterClassW, SW_HIDE, SW_SHOW,
    SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_STYLE, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_KEYDOWN, WM_SYSKEYDOWN, WNDCLASSW, WNDPROC, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::PCWSTR;

use crate::events::{UiEvent, post_event};
use crate::strings::{
    describe_filter, fmt, format_date_long, format_date_time_short, format_keys, t,
};
use crate::theme::{Palette, validate_title_font};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const WM_CLEANUP_DONE: u32 = WM_APP + 77;
const TIMER_CLEANUP_DELAY: usize = 78;

const ID_TAB_BASE: usize = 10;

// Page 0 : Options
const ID_CHK_HOVER: usize = 99;
const ID_CHK_SNAP: usize = 100;
const ID_CHK_DIALOGS: usize = 101;
const ID_CHK_AUTOSTART: usize = 102;
const ID_BTN_THEME_AUTO: usize = 110;
const ID_BTN_THEME_DARK: usize = 111;
const ID_BTN_THEME_LIGHT: usize = 112;
const ID_BTN_TITLE_LEFT: usize = 113;
const ID_BTN_TITLE_CENTER: usize = 114;
const ID_BTN_TITLE_RIGHT: usize = 115;
const ID_CHK_TITLE_BOLD: usize = 116;
const ID_CHK_TITLE_ITALIC: usize = 117;
const ID_CMB_TITLE_FONT: usize = 118;
const ID_EDT_PEEK: usize = 119;

// Page 1 : Règles
const ID_LIST_RULES: usize = 400;
const ID_BTN_RULE_ADD: usize = 410;
const ID_BTN_RULE_UP: usize = 411;
const ID_BTN_RULE_DOWN: usize = 412;
const ID_BTN_RULE_DEL: usize = 413;
const ID_BTN_RULE_APPLY: usize = 414;
const ID_BTN_RULE_DROP: usize = 415;
const ID_BTN_RULE_ALSO: usize = 416;
const ID_CMB_RULE_ZONE: usize = 420;
const ID_CMB_RULE_KIND: usize = 421;
const ID_EDT_RULE_EXT: usize = 422;
const ID_EDT_RULE_NAME: usize = 423;
const ID_CMB_RULE_DAYS: usize = 424;
const ID_CMB_RULE_SIZE: usize = 425;
const ID_EDT_RULE_TARGET: usize = 426;

// Page 2 : Contextes
const ID_LIST_CTXS: usize = 500;
const ID_BTN_CTX_ADD: usize = 510;
const ID_BTN_CTX_DEL: usize = 511;
const ID_CHK_CTX_ON: usize = 512;
const ID_EDT_CTX_TITLE: usize = 513;
const ID_EDT_CTX_APP: usize = 514;
const ID_CMB_CTX_DESK: usize = 515;
const ID_CMB_CTX_SCREEN: usize = 516;
const ID_CMB_CTX_ZONE: usize = 517;
const ID_CMB_CTX_ACT: usize = 518;

// Page 3 : Dispositions
const ID_EDT_SNAP_NAME: usize = 600;
const ID_BTN_SNAP_SAVE: usize = 601;
const ID_LIST_SNAPS: usize = 602;
const ID_BTN_RESTORE_SNAP: usize = 603;
const ID_BTN_BRING_SNAP: usize = 604;

// Page 4 : Ménage
const ID_BTN_SCAN: usize = 700;
const ID_BTN_RECYCLE_PICKED: usize = 701;
const ID_BTN_CLEAN_ALL: usize = 702;
const ID_CHK_CLEAN_BASE: usize = 800;
const MAX_CLEAN_ROWS: usize = 12;

const TITLE_FONTS: &[&str] = &[
    "Segoe UI",
    "Segoe UI Variable Display",
    "Cascadia Mono",
    "Consolas",
    "Georgia",
    "Trebuchet MS",
    "Verdana",
];

const DAY_CHOICES: &[(i32, &str)] = &[
    (0, "AnyDate"),
    (1, "SinceDay"),
    (7, "Since7"),
    (30, "Since30"),
    (-30, "Before30"),
    (-90, "Before90"),
    (-365, "Before365"),
];

const SIZE_CHOICES: &[(i32, &str)] = &[
    (0, "AnySize"),
    (-1, "Under1"),
    (10, "Over10"),
    (100, "Over100"),
    (1000, "Over1000"),
];

fn day_label(code: &str) -> String {
    match code {
        "Since7" => fmt("Since", &["7"]),
        "Since30" => fmt("Since", &["30"]),
        "Before30" => fmt("Before", &["30"]),
        "Before90" => fmt("Before", &["90"]),
        "Before365" => fmt("Before", &["365"]),
        other => t(other).to_string(),
    }
}

fn size_label(code: &str) -> String {
    match code {
        "Under1" => fmt("Under", &["1"]),
        "Over10" => fmt("Over", &["10"]),
        "Over100" => fmt("Over", &["100"]),
        "Over1000" => fmt("Over", &["1000"]),
        other => t(other).to_string(),
    }
}

/// Résultat lisible de `Config::effect` pour l'aperçu des règles en brouillon.
pub fn format_rules_effect(
    config: &Config,
    next_rules: &[Rule],
    items: &[Item],
    now: chrono::NaiveDateTime,
) -> String {
    let moves = config.effect(next_rules, items, now);
    if moves.is_empty() {
        return t("EffectNone").to_string();
    }
    let header = if moves.len() == 1 {
        t("EffectOne").to_string()
    } else {
        fmt("Effect", &[&moves.len().to_string()])
    };
    let mut lines = vec![header];
    for (item, from, to) in moves.iter().take(6) {
        lines.push(fmt("EffectLine", &[&item.name, &from.title, &to.title]));
    }
    if moves.len() > 6 {
        lines.push(fmt("EffectMore", &[&(moves.len() - 6).to_string()]));
    }
    lines.join("\n")
}

/// Regroupe et trie les résultats de ménage dans l'ordre produit :
/// `Broken` → `Unreachable` → `Twin` → `Old`.
pub fn format_cleanup_groups(findings: &[Finding]) -> Vec<(String, Vec<(String, String)>)> {
    let order = [Flaw::Broken, Flaw::Unreachable, Flaw::Twin, Flaw::Old];
    let mut out = Vec::new();
    for flaw in order {
        let items: Vec<&Finding> = findings.iter().filter(|f| f.flaw == flaw).collect();
        if items.is_empty() {
            continue;
        }
        let title_key = match flaw {
            Flaw::Broken => "CleanBroken",
            Flaw::Unreachable => "CleanLost",
            Flaw::Twin => "CleanTwin",
            Flaw::Old => "CleanOld",
        };
        let header = format!(
            "{} ({})",
            fmt(title_key, &[&Cleanup::DAYS.to_string()]),
            items.len()
        );
        let rows = items
            .into_iter()
            .map(|f| {
                let detail = match flaw {
                    Flaw::Broken => fmt("CleanBrokenLine", &[&f.detail]),
                    Flaw::Unreachable => fmt("CleanLostLine", &[&f.detail]),
                    Flaw::Twin => fmt("CleanTwinLine", &[&f.detail]),
                    Flaw::Old => {
                        let d = f.item.modified.map(format_date_long).unwrap_or_default();
                        t("CleanOldLine").replace("{0:d MMMM yyyy}", &d)
                    }
                };
                (f.item.key.clone(), format!("{}, {detail}", f.item.name))
            })
            .collect();
        out.push((header, rows));
    }
    out
}

/// Valide et interprète une touche capturée pour le raccourci Peek.
/// Retourne `Ok(Some(shortcut))` si acceptée, `Ok(None)` si modificateur seul à ignorer,
/// `Err(())` si le raccourci est refusé (`Ctrl+Alt` / `AltGr`, `Win+Espace`, etc.).
#[allow(clippy::result_unit_err)]
pub fn interpret_peek_key(vk: u32, mods: i32) -> Result<Option<Shortcut>, ()> {
    // Ignorer les modificateurs seuls
    if matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C) {
        return Ok(None);
    }
    // Échap, Retour arrière ou Suppr : effacer le raccourci
    if matches!(vk, 0x1B | 0x08 | 0x2E) {
        return Ok(Some(Shortcut::default()));
    }
    let sc = Shortcut::new(mods, vk as i32);
    if sc.allowed() { Ok(Some(sc)) } else { Err(()) }
}

/// Formate la différence d'un instantané par rapport à la configuration courante.
pub fn format_snapshot_diff(now: &Config, then: &Config) -> String {
    let cur = now.zones_vec();
    let old = then.zones_vec();
    let count_items: usize = old.iter().map(|z| z.items_slice().len()).sum();
    let mut parts = vec![fmt(
        "PastCount",
        &[&old.len().to_string(), &count_items.to_string()],
    )];
    let back = now.missing(then);
    if !back.is_empty() {
        let names = back
            .iter()
            .map(|z| z.title.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        parts.push(fmt("PastBack", &[&names]));
    }
    let gone: Vec<&str> = cur
        .iter()
        .filter(|z| !old.iter().any(|o| o.id == z.id))
        .map(|z| z.title.as_str())
        .collect();
    if !gone.is_empty() {
        parts.push(fmt("PastGone", &[&gone.join(", ")]));
    }
    let moved = old
        .iter()
        .filter(|z| {
            cur.iter().find(|o| o.id == z.id).is_some_and(|o| {
                (&o.monitor_id, o.corner, o.dx, o.dy, o.w, o.h, o.collapsed)
                    != (&z.monitor_id, z.corner, z.dx, z.dy, z.w, z.h, z.collapsed)
            })
        })
        .count();
    if moved > 0 {
        parts.push(fmt("PastMoved", &[&moved.to_string()]));
    }
    if back.is_empty() && gone.is_empty() && moved == 0 {
        parts.push(t("PastSame").to_string());
    }
    parts.join(" ")
}

struct SettingsState {
    settings: Settings,
    config: Config,
    desktop_items: Vec<Item>,
    snapshots: Vec<Snapshot>,
    findings: Vec<Finding>,
    clean_keys: Vec<String>,
    page: usize,
    page_ctrls: [Vec<HWND>; 5],
    // Options
    chk_hover: HWND,
    chk_snap: HWND,
    chk_dialogs: HWND,
    chk_autostart: HWND,
    chk_title_bold: HWND,
    chk_title_italic: HWND,
    cmb_title_font: HWND,
    edt_peek: HWND,
    lbl_peek_hint: HWND,
    // Règles
    draft_rules: BTreeMap<Uuid, Rule>,
    target_zones: Vec<Zone>,
    list_rules: HWND,
    cmb_rule_zone: HWND,
    cmb_rule_kind: HWND,
    edt_rule_ext: HWND,
    edt_rule_name: HWND,
    cmb_rule_days: HWND,
    cmb_rule_size: HWND,
    edt_rule_target: HWND,
    lbl_rule_preview: HWND,
    btn_rule_apply: HWND,
    btn_rule_drop: HWND,
    btn_rule_also: HWND,
    suppress_rule_sync: bool,
    // Contextes
    list_ctxs: HWND,
    chk_ctx_on: HWND,
    edt_ctx_title: HWND,
    edt_ctx_app: HWND,
    cmb_ctx_desk: HWND,
    cmb_ctx_screen: HWND,
    cmb_ctx_zone: HWND,
    cmb_ctx_act: HWND,
    lbl_ctx_status: HWND,
    desks: Vec<(Uuid, Option<String>)>,
    screens: Vec<String>,
    suppress_ctx_sync: bool,
    // Dispositions
    edt_snap_name: HWND,
    list_snaps: HWND,
    lbl_snap_diff: HWND,
    btn_bring: HWND,
    // Ménage
    clean_checks: Vec<HWND>,
    btn_recycle: HWND,
    status_lbl: HWND,
    scanning: bool,
}

static PEEK_ORIG_PROC: std::sync::OnceLock<WNDPROC> = std::sync::OnceLock::new();
static PEEK_SETTINGS_PTR: std::sync::Mutex<isize> = std::sync::Mutex::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn get_text(h: HWND) -> String {
    // SAFETY: lecture contrôle EDIT enfant.
    unsafe {
        let len = GetWindowTextLengthW(h);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn set_text(h: HWND, s: &str) {
    let w = wide(s);
    // SAFETY: HWND enfant valide.
    unsafe {
        let _ = SetWindowTextW(h, PCWSTR(w.as_ptr()));
    }
}

fn cb_add(cb: HWND, s: &str) {
    let w = wide(s);
    // SAFETY: ComboBox enfant valide.
    unsafe {
        let _ = SendMessageW(cb, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
    }
}

fn lb_add(lb: HWND, s: &str) {
    let w = wide(s);
    // SAFETY: ListBox enfant valide.
    unsafe {
        let _ = SendMessageW(lb, LB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
    }
}

pub fn is_autostart_enabled() -> bool {
    let sub = wide(RUN_KEY);
    let val = wide("Enclave");
    let mut hkey = HKEY::default();
    // SAFETY: lecture registre HKCU.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            None,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut sz = 0u32;
        let ok =
            RegQueryValueExW(hkey, PCWSTR(val.as_ptr()), None, None, None, Some(&mut sz)).is_ok();
        let _ = RegCloseKey(hkey);
        ok && sz > 0
    }
}

pub fn set_autostart_enabled(on: bool) {
    let sub = wide(RUN_KEY);
    let val = wide("Enclave");
    let mut hkey = HKEY::default();
    // SAFETY: écriture/suppression clé Run HKCU uniquement.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            None,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return;
        }
        if on {
            if let Ok(exe) = std::env::current_exe() {
                let data = wide(&format!("\"{}\"", exe.display()));
                let bytes: Vec<u8> = data.iter().flat_map(|u| u.to_le_bytes()).collect();
                let _ = RegSetValueExW(hkey, PCWSTR(val.as_ptr()), None, REG_SZ, Some(&bytes));
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val.as_ptr()));
        }
        let _ = RegCloseKey(hkey);
    }
}

unsafe extern "system" fn peek_edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN) {
        let vk = wparam.0 as u32;
        if vk == 0x09 {
            // Tab laisse la navigation standard
            let orig = PEEK_ORIG_PROC.get().copied().flatten();
            return unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) };
        }
        // SAFETY: lecture modificateurs clavier.
        let mut mods = 0i32;
        unsafe {
            if GetKeyState(VK_CONTROL.0 as i32) < 0 {
                mods |= Shortcut::CTRL;
            }
            if GetKeyState(VK_MENU.0 as i32) < 0 {
                mods |= Shortcut::ALT;
            }
            if GetKeyState(VK_SHIFT.0 as i32) < 0 {
                mods |= Shortcut::SHIFT;
            }
            if GetKeyState(0x5B) < 0 || GetKeyState(0x5C) < 0 {
                mods |= Shortcut::WIN;
            }
        }
        let ptr = *PEEK_SETTINGS_PTR.lock().unwrap() as *const RefCell<SettingsState>;
        if !ptr.is_null() {
            let st_ref = unsafe { &*ptr };
            match interpret_peek_key(vk, mods) {
                Ok(None) => return LRESULT(0),
                Ok(Some(sc)) => {
                    let mut st = st_ref.borrow_mut();
                    st.settings.peek = sc;
                    set_text(hwnd, &format_keys(sc));
                    set_text(st.lbl_peek_hint, t("PeekSettingHint"));
                    post_event(UiEvent::SettingsPeekChanged(sc));
                    return LRESULT(0);
                }
                Err(()) => {
                    let st = st_ref.borrow();
                    set_text(hwnd, &format_keys(st.settings.peek));
                    set_text(st.lbl_peek_hint, t("PeekRefused"));
                    return LRESULT(0);
                }
            }
        }
    }
    let orig = PEEK_ORIG_PROC.get().copied().flatten();
    unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
}

fn ensure_class() -> Vec<u16> {
    let cls = wide("Enclave.Settings");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(settings_proc),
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

pub struct SettingsWindow {
    hwnd: HWND,
    state: Rc<RefCell<SettingsState>>,
}

impl SettingsWindow {
    pub fn show(
        pal: Palette,
        config: Config,
        desktop_items: Vec<Item>,
        snapshots: Vec<Snapshot>,
        any_private: bool,
    ) -> Option<Self> {
        Self::show_on_page(pal, config, desktop_items, snapshots, any_private, 0)
    }

    pub fn show_on_page(
        pal: Palette,
        config: Config,
        desktop_items: Vec<Item>,
        snapshots: Vec<Snapshot>,
        any_private: bool,
        page: usize,
    ) -> Option<Self> {
        let cls = ensure_class();
        let settings = config.settings().clone();
        let target_zones: Vec<Zone> = config
            .zones_owned()
            .into_iter()
            .filter(|z| !z.is_feed())
            .collect();
        let desks = VirtualDesktops::all();
        let screens: Vec<String> = enclave_shell::Screens::read()
            .into_iter()
            .map(|m| m.id)
            .collect();
        let state = Rc::new(RefCell::new(SettingsState {
            settings: settings.clone(),
            config: config.clone(),
            desktop_items,
            snapshots: snapshots.clone(),
            findings: Vec::new(),
            clean_keys: Vec::new(),
            page: page.min(4),
            page_ctrls: Default::default(),
            chk_hover: HWND::default(),
            chk_snap: HWND::default(),
            chk_dialogs: HWND::default(),
            chk_autostart: HWND::default(),
            chk_title_bold: HWND::default(),
            chk_title_italic: HWND::default(),
            cmb_title_font: HWND::default(),
            edt_peek: HWND::default(),
            lbl_peek_hint: HWND::default(),
            draft_rules: BTreeMap::new(),
            target_zones: target_zones.clone(),
            list_rules: HWND::default(),
            cmb_rule_zone: HWND::default(),
            cmb_rule_kind: HWND::default(),
            edt_rule_ext: HWND::default(),
            edt_rule_name: HWND::default(),
            cmb_rule_days: HWND::default(),
            cmb_rule_size: HWND::default(),
            edt_rule_target: HWND::default(),
            lbl_rule_preview: HWND::default(),
            btn_rule_apply: HWND::default(),
            btn_rule_drop: HWND::default(),
            btn_rule_also: HWND::default(),
            suppress_rule_sync: false,
            list_ctxs: HWND::default(),
            chk_ctx_on: HWND::default(),
            edt_ctx_title: HWND::default(),
            edt_ctx_app: HWND::default(),
            cmb_ctx_desk: HWND::default(),
            cmb_ctx_screen: HWND::default(),
            cmb_ctx_zone: HWND::default(),
            cmb_ctx_act: HWND::default(),
            lbl_ctx_status: HWND::default(),
            desks: desks.clone(),
            screens: screens.clone(),
            suppress_ctx_sync: false,
            edt_snap_name: HWND::default(),
            list_snaps: HWND::default(),
            lbl_snap_diff: HWND::default(),
            btn_bring: HWND::default(),
            clean_checks: Vec::new(),
            btn_recycle: HWND::default(),
            status_lbl: HWND::default(),
            scanning: false,
        }));
        let raw = Rc::into_raw(state.clone());
        *PEEK_SETTINGS_PTR.lock().unwrap() = raw as isize;
        let title = wide(t("SettingsTitle"));

        // SAFETY: création fenêtre réglages native Win32 (détruite à la fermeture -> 0 Mo RAM).
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                160,
                100,
                820,
                560,
                None,
                None,
                None,
                None,
            )
            .ok()?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
            set_dark_titlebar(hwnd, pal.dark);
            set_rounded_corners(hwnd);

            let btn = wide("BUTTON");
            let sta = wide("STATIC");
            let edt = wide("EDIT");
            let lb = wide("LISTBOX");
            let cb = wide("COMBOBOX");
            let mk = |cls_w: &[u16], text: &str, style: WINDOW_STYLE, x, y, w, h, id: usize| {
                let tw = wide(text);
                CreateWindowExW(
                    Default::default(),
                    PCWSTR(cls_w.as_ptr()),
                    PCWSTR(tw.as_ptr()),
                    WS_CHILD | WS_VISIBLE | style,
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

            let tabs = [
                t("PageOptions"),
                t("PageRules"),
                t("PageContexts"),
                t("PageHistory"),
                t("PageClean"),
            ];
            for (i, label) in tabs.iter().enumerate() {
                let _ = mk(
                    &btn,
                    label,
                    WINDOW_STYLE(0),
                    14,
                    18 + (i as i32) * 38,
                    140,
                    30,
                    ID_TAB_BASE + i,
                );
            }

            let mut st = state.borrow_mut();

            // ---- Page 0 : Options ----
            let b_auto = mk(
                &btn,
                t("ThemeAuto"),
                WINDOW_STYLE(0),
                178,
                22,
                130,
                28,
                ID_BTN_THEME_AUTO,
            );
            let b_dark = mk(
                &btn,
                t("ThemeDark"),
                WINDOW_STYLE(0),
                316,
                22,
                110,
                28,
                ID_BTN_THEME_DARK,
            );
            let b_light = mk(
                &btn,
                t("ThemeLight"),
                WINDOW_STYLE(0),
                434,
                22,
                110,
                28,
                ID_BTN_THEME_LIGHT,
            );

            let lbl_t = mk(
                &sta,
                t("TitleSetting"),
                WINDOW_STYLE(0),
                178,
                66,
                120,
                22,
                0,
            );
            let b_tl = mk(
                &btn,
                t("TitleLeft"),
                WINDOW_STYLE(0),
                302,
                62,
                84,
                26,
                ID_BTN_TITLE_LEFT,
            );
            let b_tc = mk(
                &btn,
                t("TitleCenter"),
                WINDOW_STYLE(0),
                392,
                62,
                84,
                26,
                ID_BTN_TITLE_CENTER,
            );
            let b_tr = mk(
                &btn,
                t("TitleRight"),
                WINDOW_STYLE(0),
                482,
                62,
                84,
                26,
                ID_BTN_TITLE_RIGHT,
            );
            let chk_bold = mk(
                &btn,
                t("TitleBold"),
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                576,
                62,
                80,
                26,
                ID_CHK_TITLE_BOLD,
            );
            let chk_ital = mk(
                &btn,
                t("TitleItalic"),
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                662,
                62,
                90,
                26,
                ID_CHK_TITLE_ITALIC,
            );
            let _ = SendMessageW(
                chk_bold,
                BM_SETCHECK,
                Some(WPARAM(usize::from(settings.title_bold))),
                Some(LPARAM(0)),
            );
            let _ = SendMessageW(
                chk_ital,
                BM_SETCHECK,
                Some(WPARAM(usize::from(settings.title_italic))),
                Some(LPARAM(0)),
            );

            let lbl_f = mk(&sta, t("TitleFont"), WINDOW_STYLE(0), 178, 102, 110, 22, 0);
            let cmb_font = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                302,
                98,
                264,
                180,
                ID_CMB_TITLE_FONT,
            );
            cb_add(cmb_font, t("TitleFontDefault"));
            let mut font_sel = 0usize;
            for (idx, f) in TITLE_FONTS.iter().enumerate() {
                cb_add(cmb_font, f);
                if settings.title_font.as_deref() == Some(*f) {
                    font_sel = idx + 1;
                }
            }
            let _ = SendMessageW(
                cmb_font,
                CB_SETCURSEL,
                Some(WPARAM(font_sel)),
                Some(LPARAM(0)),
            );

            let chk_hover = mk(
                &btn,
                t("Hover"),
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                178,
                140,
                440,
                26,
                ID_CHK_HOVER,
            );
            let chk_snap = mk(
                &btn,
                t("SnapTitle"),
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                178,
                174,
                440,
                26,
                ID_CHK_SNAP,
            );
            let chk_dlg = mk(
                &btn,
                t("DialogSetting"),
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                178,
                208,
                520,
                26,
                ID_CHK_DIALOGS,
            );
            let chk_as = mk(
                &btn,
                t("AutoStart"),
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                178,
                242,
                440,
                26,
                ID_CHK_AUTOSTART,
            );
            let _ = SendMessageW(
                chk_hover,
                BM_SETCHECK,
                Some(WPARAM(usize::from(settings.open_on_hover))),
                Some(LPARAM(0)),
            );
            let _ = SendMessageW(
                chk_snap,
                BM_SETCHECK,
                Some(WPARAM(usize::from(settings.snap))),
                Some(LPARAM(0)),
            );
            let _ = SendMessageW(
                chk_dlg,
                BM_SETCHECK,
                Some(WPARAM(usize::from(settings.dialogs))),
                Some(LPARAM(0)),
            );
            let _ = SendMessageW(
                chk_as,
                BM_SETCHECK,
                Some(WPARAM(usize::from(is_autostart_enabled()))),
                Some(LPARAM(0)),
            );

            let lbl_peek = mk(
                &sta,
                t("PeekSetting"),
                WINDOW_STYLE(0),
                178,
                288,
                300,
                22,
                0,
            );
            let edt_peek = mk(
                &edt,
                &format_keys(settings.peek),
                WS_BORDER | WINDOW_STYLE(ES_READONLY as u32),
                178,
                314,
                260,
                26,
                ID_EDT_PEEK,
            );
            let orig =
                SetWindowLongPtrW(edt_peek, GWLP_WNDPROC, peek_edit_proc as *const () as isize);
            let _ = PEEK_ORIG_PROC.set(std::mem::transmute::<isize, WNDPROC>(orig));
            let lbl_peek_hint = mk(
                &sta,
                t("PeekSettingHint"),
                WINDOW_STYLE(0),
                178,
                348,
                590,
                54,
                0,
            );

            st.chk_hover = chk_hover;
            st.chk_snap = chk_snap;
            st.chk_dialogs = chk_dlg;
            st.chk_autostart = chk_as;
            st.chk_title_bold = chk_bold;
            st.chk_title_italic = chk_ital;
            st.cmb_title_font = cmb_font;
            st.edt_peek = edt_peek;
            st.lbl_peek_hint = lbl_peek_hint;
            st.page_ctrls[0] = vec![
                b_auto,
                b_dark,
                b_light,
                lbl_t,
                b_tl,
                b_tc,
                b_tr,
                chk_bold,
                chk_ital,
                lbl_f,
                cmb_font,
                chk_hover,
                chk_snap,
                chk_dlg,
                chk_as,
                lbl_peek,
                edt_peek,
                lbl_peek_hint,
            ];

            // ---- Page 1 : Règles ----
            let list_rules = mk(
                &lb,
                "",
                WS_BORDER | WS_VSCROLL | WINDOW_STYLE(0x0001),
                178,
                20,
                590,
                126,
                ID_LIST_RULES,
            );
            let b_r_add = mk(
                &btn,
                t("RuleAdd"),
                WINDOW_STYLE(0),
                178,
                154,
                148,
                28,
                ID_BTN_RULE_ADD,
            );
            let b_r_up = mk(&btn, "↑", WINDOW_STYLE(0), 334, 154, 42, 28, ID_BTN_RULE_UP);
            let b_r_dn = mk(
                &btn,
                "↓",
                WINDOW_STYLE(0),
                382,
                154,
                42,
                28,
                ID_BTN_RULE_DOWN,
            );
            let b_r_del = mk(
                &btn,
                t("RuleDelete"),
                WINDOW_STYLE(0),
                432,
                154,
                150,
                28,
                ID_BTN_RULE_DEL,
            );
            let b_r_also = mk(
                &btn,
                t("RuleAlso"),
                WINDOW_STYLE(0),
                590,
                154,
                178,
                28,
                ID_BTN_RULE_ALSO,
            );

            let lz = mk(&sta, t("RuleZone"), WINDOW_STYLE(0), 178, 198, 110, 20, 0);
            let cmb_rz = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                178,
                220,
                186,
                180,
                ID_CMB_RULE_ZONE,
            );
            for z in &target_zones {
                cb_add(cmb_rz, &z.title);
            }
            let lk = mk(&sta, t("IfKind"), WINDOW_STYLE(0), 378, 198, 110, 20, 0);
            let cmb_rk = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                378,
                220,
                186,
                180,
                ID_CMB_RULE_KIND,
            );
            for k in [
                Kind::Any,
                Kind::Programs,
                Kind::Documents,
                Kind::Media,
                Kind::Archives,
                Kind::Folders,
            ] {
                cb_add(cmb_rk, crate::strings::format_kind(k));
            }
            let le = mk(
                &sta,
                t("IfExtensions"),
                WINDOW_STYLE(0),
                578,
                198,
                110,
                20,
                0,
            );
            let edt_re = mk(&edt, "", WS_BORDER, 578, 220, 190, 24, ID_EDT_RULE_EXT);

            let ln = mk(&sta, t("IfName"), WINDOW_STYLE(0), 178, 256, 160, 20, 0);
            let edt_rn = mk(&edt, "", WS_BORDER, 178, 278, 186, 24, ID_EDT_RULE_NAME);
            let ld = mk(&sta, t("IfDate"), WINDOW_STYLE(0), 378, 256, 120, 20, 0);
            let cmb_rd = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                378,
                278,
                186,
                180,
                ID_CMB_RULE_DAYS,
            );
            for (_, code) in DAY_CHOICES {
                cb_add(cmb_rd, &day_label(code));
            }
            let ls = mk(&sta, t("IfSize"), WINDOW_STYLE(0), 578, 256, 120, 20, 0);
            let cmb_rs = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                578,
                278,
                190,
                180,
                ID_CMB_RULE_SIZE,
            );
            for (_, code) in SIZE_CHOICES {
                cb_add(cmb_rs, &size_label(code));
            }
            let lt = mk(&sta, t("IfTarget"), WINDOW_STYLE(0), 178, 314, 180, 20, 0);
            let edt_rt = mk(&edt, "", WS_BORDER, 178, 336, 386, 24, ID_EDT_RULE_TARGET);

            let lbl_prev = mk(&sta, "", WINDOW_STYLE(0), 178, 374, 590, 88, 0);
            let b_r_apply = mk(
                &btn,
                t("RuleApply"),
                WINDOW_STYLE(0),
                178,
                470,
                140,
                30,
                ID_BTN_RULE_APPLY,
            );
            let b_r_drop = mk(
                &btn,
                t("RuleDrop"),
                WINDOW_STYLE(0),
                328,
                470,
                140,
                30,
                ID_BTN_RULE_DROP,
            );

            st.list_rules = list_rules;
            st.cmb_rule_zone = cmb_rz;
            st.cmb_rule_kind = cmb_rk;
            st.edt_rule_ext = edt_re;
            st.edt_rule_name = edt_rn;
            st.cmb_rule_days = cmb_rd;
            st.cmb_rule_size = cmb_rs;
            st.edt_rule_target = edt_rt;
            st.lbl_rule_preview = lbl_prev;
            st.btn_rule_apply = b_r_apply;
            st.btn_rule_drop = b_r_drop;
            st.btn_rule_also = b_r_also;
            st.page_ctrls[1] = vec![
                list_rules, b_r_add, b_r_up, b_r_dn, b_r_del, b_r_also, lz, cmb_rz, lk, cmb_rk, le,
                edt_re, ln, edt_rn, ld, cmb_rd, ls, cmb_rs, lt, edt_rt, lbl_prev, b_r_apply,
                b_r_drop,
            ];

            // ---- Page 2 : Contextes ----
            let list_ctxs = mk(
                &lb,
                "",
                WS_BORDER | WS_VSCROLL | WINDOW_STYLE(0x0001),
                178,
                20,
                590,
                118,
                ID_LIST_CTXS,
            );
            let b_c_add = mk(
                &btn,
                t("CtxAdd"),
                WINDOW_STYLE(0),
                178,
                146,
                170,
                28,
                ID_BTN_CTX_ADD,
            );
            let b_c_del = mk(
                &btn,
                t("CtxDelete"),
                WINDOW_STYLE(0),
                358,
                146,
                170,
                28,
                ID_BTN_CTX_DEL,
            );
            let chk_c_on = mk(
                &btn,
                t("CtxOn"),
                WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                548,
                148,
                110,
                24,
                ID_CHK_CTX_ON,
            );

            let lct = mk(&sta, t("CtxTitle"), WINDOW_STYLE(0), 178, 188, 140, 20, 0);
            let edt_ct = mk(&edt, "", WS_BORDER, 178, 210, 240, 24, ID_EDT_CTX_TITLE);
            let lca = mk(&sta, t("CtxApp"), WINDOW_STYLE(0), 432, 188, 160, 20, 0);
            let edt_ca = mk(&edt, "", WS_BORDER, 432, 210, 336, 24, ID_EDT_CTX_APP);

            let lcd = mk(&sta, t("CtxDesktop"), WINDOW_STYLE(0), 178, 246, 160, 20, 0);
            let cmb_cd = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                178,
                268,
                240,
                180,
                ID_CMB_CTX_DESK,
            );
            cb_add(cmb_cd, t("AnyDate"));
            for (idx, (_, nm)) in desks.iter().enumerate() {
                let dname = nm
                    .clone()
                    .unwrap_or_else(|| fmt("CtxDesk", &[&(idx + 1).to_string()]));
                cb_add(cmb_cd, &dname);
            }
            let lcs = mk(&sta, t("CtxScreen"), WINDOW_STYLE(0), 432, 246, 160, 20, 0);
            let cmb_cs = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                432,
                268,
                336,
                180,
                ID_CMB_CTX_SCREEN,
            );
            cb_add(cmb_cs, t("AnyDate"));
            cb_add(cmb_cs, t("CtxOneScreen"));
            cb_add(cmb_cs, t("CtxManyScreens"));
            for sc in &screens {
                let short = sc.split('#').nth(1).unwrap_or(sc.as_str());
                cb_add(cmb_cs, &fmt("CtxThisScreen", &[short]));
            }

            let lcz = mk(&sta, t("CtxThen"), WINDOW_STYLE(0), 178, 306, 240, 20, 0);
            let cmb_cz = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                178,
                328,
                240,
                180,
                ID_CMB_CTX_ZONE,
            );
            for z in config.zones_vec() {
                cb_add(cmb_cz, &z.title);
            }
            let cmb_cact = mk(
                &cb,
                "",
                WINDOW_STYLE(CBS_DROPDOWNLIST as u32) | WS_VSCROLL,
                432,
                328,
                220,
                160,
                ID_CMB_CTX_ACT,
            );
            cb_add(cmb_cact, t("ActNone"));
            cb_add(cmb_cact, t("ActShow"));
            cb_add(cmb_cact, t("ActHide"));
            cb_add(cmb_cact, t("ActRoll"));

            let lbl_cst = mk(&sta, "", WINDOW_STYLE(0), 178, 372, 590, 48, 0);

            st.list_ctxs = list_ctxs;
            st.chk_ctx_on = chk_c_on;
            st.edt_ctx_title = edt_ct;
            st.edt_ctx_app = edt_ca;
            st.cmb_ctx_desk = cmb_cd;
            st.cmb_ctx_screen = cmb_cs;
            st.cmb_ctx_zone = cmb_cz;
            st.cmb_ctx_act = cmb_cact;
            st.lbl_ctx_status = lbl_cst;
            st.page_ctrls[2] = vec![
                list_ctxs, b_c_add, b_c_del, chk_c_on, lct, edt_ct, lca, edt_ca, lcd, cmb_cd, lcs,
                cmb_cs, lcz, cmb_cz, cmb_cact, lbl_cst,
            ];

            // ---- Page 3 : Dispositions ----
            let default_snap = t("SnapshotManual")
                .replace("{0:d MMMM}", &format_date_long(Local::now().naive_local()));
            let edt_sn = mk(
                &edt,
                &default_snap,
                WS_BORDER,
                178,
                22,
                430,
                26,
                ID_EDT_SNAP_NAME,
            );
            let b_sn_save = mk(
                &btn,
                t("Save"),
                WINDOW_STYLE(0),
                618,
                21,
                150,
                28,
                ID_BTN_SNAP_SAVE,
            );
            let list_snaps = mk(
                &lb,
                "",
                WS_BORDER | WS_VSCROLL | WINDOW_STYLE(0x0001),
                178,
                58,
                590,
                300,
                ID_LIST_SNAPS,
            );
            for s in &snapshots {
                let label = if s.name.is_empty() {
                    format!(
                        "{} — {}",
                        format_date_time_short(s.date),
                        t("SnapshotBackup")
                    )
                } else {
                    format!("{} — {}", format_date_time_short(s.date), s.name)
                };
                lb_add(list_snaps, &label);
            }
            let lbl_sd = mk(&sta, "", WINDOW_STYLE(0), 178, 370, 590, 56, 0);
            let b_restore = mk(
                &btn,
                t("Restore"),
                WINDOW_STYLE(0),
                178,
                438,
                160,
                30,
                ID_BTN_RESTORE_SNAP,
            );
            let b_bring = mk(
                &btn,
                t("BringOne"),
                WINDOW_STYLE(0),
                348,
                438,
                280,
                30,
                ID_BTN_BRING_SNAP,
            );
            st.edt_snap_name = edt_sn;
            st.list_snaps = list_snaps;
            st.lbl_snap_diff = lbl_sd;
            st.btn_bring = b_bring;
            st.page_ctrls[3] = vec![edt_sn, b_sn_save, list_snaps, lbl_sd, b_restore, b_bring];

            // ---- Page 4 : Ménage ----
            let status_lbl = mk(&sta, t("CleanText"), WINDOW_STYLE(0), 178, 20, 590, 42, 0);
            let b_scan = mk(
                &btn,
                "Analyser",
                WINDOW_STYLE(0),
                178,
                68,
                120,
                28,
                ID_BTN_SCAN,
            );
            let b_all = mk(
                &btn,
                t("CleanAll"),
                WINDOW_STYLE(0),
                308,
                68,
                190,
                28,
                ID_BTN_CLEAN_ALL,
            );
            let b_rec = mk(
                &btn,
                t("DoRecycle"),
                WINDOW_STYLE(0),
                508,
                68,
                260,
                28,
                ID_BTN_RECYCLE_PICKED,
            );
            let mut clean_checks = Vec::new();
            let mut p4 = vec![status_lbl, b_scan, b_all, b_rec];
            for i in 0..MAX_CLEAN_ROWS {
                let c = mk(
                    &btn,
                    "",
                    WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                    178,
                    108 + (i as i32) * 30,
                    590,
                    26,
                    ID_CHK_CLEAN_BASE + i,
                );
                let _ = ShowWindow(c, SW_HIDE);
                clean_checks.push(c);
                p4.push(c);
            }
            st.status_lbl = status_lbl;
            st.btn_recycle = b_rec;
            st.clean_checks = clean_checks;
            st.page_ctrls[4] = p4;

            refresh_rules_ui(&mut st);
            refresh_contexts_ui(&mut st);
            let initial_page = st.page;
            switch_page(&st, initial_page);
            if initial_page == 4 {
                schedule_cleanup_scan(hwnd);
            }
            drop(st);
            if any_private {
                let _ = guard_window(hwnd, true);
            }
            let _ = ShowWindow(hwnd, SW_SHOW);
            hwnd
        };
        Some(Self { hwnd, state })
    }

    pub fn open_on_page(&self, page: usize) {
        let mut st = self.state.borrow_mut();
        st.page = page.min(4);
        switch_page(&st, st.page);
        if st.page == 4 {
            schedule_cleanup_scan(self.hwnd);
        }
    }

    pub fn set_guarded(&self, on: bool) {
        let _ = guard_window(self.hwnd, on);
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        *PEEK_SETTINGS_PTR.lock().unwrap() = 0;
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction fenêtre réglages -> 0 Mo RAM.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn switch_page(st: &SettingsState, target: usize) {
    for (p, ctrls) in st.page_ctrls.iter().enumerate() {
        let cmd = if p == target { SW_SHOW } else { SW_HIDE };
        for &h in ctrls {
            // SAFETY: HWND enfant valide.
            unsafe {
                let _ = ShowWindow(h, cmd);
            }
        }
    }
    if target == 4 {
        for (i, &c) in st.clean_checks.iter().enumerate() {
            // SAFETY: affiche uniquement les lignes de ménage remplies.
            unsafe {
                let _ = ShowWindow(
                    c,
                    if i < st.clean_keys.len() {
                        SW_SHOW
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
    }
}

fn schedule_cleanup_scan(hwnd: HWND) {
    // SAFETY: timer Win32 court (400 ms) pour laisser le bureau se relire.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetTimer(
            Some(hwnd),
            TIMER_CLEANUP_DELAY,
            400,
            None,
        );
    }
}

fn all_rules(st: &SettingsState) -> Vec<Rule> {
    let mut out = st.config.rules_owned();
    for d in st.draft_rules.values() {
        if !out.iter().any(|r| r.id == d.id) {
            out.push(d.clone());
        }
    }
    out
}

fn refresh_rules_ui(st: &mut SettingsState) {
    st.suppress_rule_sync = true;
    let sel = unsafe { SendMessageW(st.list_rules, LB_GETCURSEL, None, None).0 }.max(0) as usize;
    unsafe {
        let _ = SendMessageW(st.list_rules, LB_RESETCONTENT, None, None);
    }
    let rules = all_rules(st);
    for (i, saved) in rules.iter().enumerate() {
        let r = st.draft_rules.get(&saved.id).unwrap_or(saved);
        let zname = st
            .config
            .zone_by_id(r.zone)
            .map(|z| z.title.as_str())
            .unwrap_or("?");
        let star = if st.draft_rules.contains_key(&saved.id) {
            " *"
        } else {
            ""
        };
        let line = format!(
            "{}. {}{} → {}",
            i + 1,
            r.cond().map(describe_filter).unwrap_or_default(),
            star,
            zname
        );
        lb_add(st.list_rules, &line);
    }
    if !rules.is_empty() {
        let idx = sel.min(rules.len() - 1);
        unsafe {
            let _ = SendMessageW(
                st.list_rules,
                LB_SETCURSEL,
                Some(WPARAM(idx)),
                Some(LPARAM(0)),
            );
        }
        load_rule_fields(st, idx);
    } else {
        set_text(st.lbl_rule_preview, t("NoRule"));
    }
    st.suppress_rule_sync = false;
}

fn load_rule_fields(st: &mut SettingsState, idx: usize) {
    st.suppress_rule_sync = true;
    let rules = all_rules(st);
    let Some(saved) = rules.get(idx) else {
        st.suppress_rule_sync = false;
        return;
    };
    let r = st.draft_rules.get(&saved.id).unwrap_or(saved).clone();
    let f = r.cond().cloned().unwrap_or_default();
    let zpos = st
        .target_zones
        .iter()
        .position(|z| z.id == r.zone)
        .unwrap_or(0);
    unsafe {
        let _ = SendMessageW(
            st.cmb_rule_zone,
            CB_SETCURSEL,
            Some(WPARAM(zpos)),
            Some(LPARAM(0)),
        );
        let kpos = match f.kind {
            Kind::Any => 0,
            Kind::Programs => 1,
            Kind::Documents => 2,
            Kind::Media => 3,
            Kind::Archives => 4,
            Kind::Folders => 5,
        };
        let _ = SendMessageW(
            st.cmb_rule_kind,
            CB_SETCURSEL,
            Some(WPARAM(kpos)),
            Some(LPARAM(0)),
        );
        let dpos = DAY_CHOICES
            .iter()
            .position(|(v, _)| *v == f.days)
            .unwrap_or(0);
        let _ = SendMessageW(
            st.cmb_rule_days,
            CB_SETCURSEL,
            Some(WPARAM(dpos)),
            Some(LPARAM(0)),
        );
        let spos = SIZE_CHOICES
            .iter()
            .position(|(v, _)| *v == f.megabytes)
            .unwrap_or(0);
        let _ = SendMessageW(
            st.cmb_rule_size,
            CB_SETCURSEL,
            Some(WPARAM(spos)),
            Some(LPARAM(0)),
        );
    }
    set_text(st.edt_rule_ext, &f.extensions);
    set_text(st.edt_rule_name, &f.name);
    set_text(st.edt_rule_target, &f.target);

    let next_rules: Vec<Rule> = rules
        .iter()
        .map(|o| st.draft_rules.get(&o.id).unwrap_or(o).clone())
        .collect();
    let preview = format_rules_effect(
        &st.config,
        &next_rules,
        &st.desktop_items,
        Local::now().naive_local(),
    );
    let is_draft = st.draft_rules.contains_key(&r.id);
    let desc = describe_filter(&f);
    set_text(st.lbl_rule_preview, if is_draft { &preview } else { &desc });
    st.suppress_rule_sync = false;
}

fn edit_selected_rule(st: &mut SettingsState) {
    if st.suppress_rule_sync {
        return;
    }
    let idx = unsafe { SendMessageW(st.list_rules, LB_GETCURSEL, None, None).0 };
    if idx < 0 {
        return;
    }
    let rules = all_rules(st);
    let Some(saved) = rules.get(idx as usize).cloned() else {
        return;
    };
    let mut draft = st.draft_rules.get(&saved.id).unwrap_or(&saved).clone();
    let zpos = unsafe { SendMessageW(st.cmb_rule_zone, CB_GETCURSEL, None, None).0 };
    if zpos >= 0
        && let Some(z) = st.target_zones.get(zpos as usize)
    {
        draft.zone = z.id;
    }
    let kpos = unsafe { SendMessageW(st.cmb_rule_kind, CB_GETCURSEL, None, None).0 };
    let kind = match kpos {
        1 => Kind::Programs,
        2 => Kind::Documents,
        3 => Kind::Media,
        4 => Kind::Archives,
        5 => Kind::Folders,
        _ => Kind::Any,
    };
    let dpos = unsafe { SendMessageW(st.cmb_rule_days, CB_GETCURSEL, None, None).0 };
    let days = DAY_CHOICES.get(dpos as usize).map(|x| x.0).unwrap_or(0);
    let spos = unsafe { SendMessageW(st.cmb_rule_size, CB_GETCURSEL, None, None).0 };
    let megabytes = SIZE_CHOICES.get(spos as usize).map(|x| x.0).unwrap_or(0);
    draft.filter = Some(Filter {
        kind,
        extensions: get_text(st.edt_rule_ext).trim().to_string(),
        name: get_text(st.edt_rule_name).trim().to_string(),
        days,
        megabytes,
        target: get_text(st.edt_rule_target).trim().to_string(),
    });
    st.draft_rules.insert(draft.id, draft);
    let next_rules: Vec<Rule> = rules
        .iter()
        .map(|o| st.draft_rules.get(&o.id).unwrap_or(o).clone())
        .collect();
    let preview = format_rules_effect(
        &st.config,
        &next_rules,
        &st.desktop_items,
        Local::now().naive_local(),
    );
    set_text(st.lbl_rule_preview, &preview);
}

fn refresh_contexts_ui(st: &mut SettingsState) {
    st.suppress_ctx_sync = true;
    let sel = unsafe { SendMessageW(st.list_ctxs, LB_GETCURSEL, None, None).0 }.max(0) as usize;
    unsafe {
        let _ = SendMessageW(st.list_ctxs, LB_RESETCONTENT, None, None);
    }
    let ctxs: Vec<Context> = st.config.contexts_vec().into_iter().cloned().collect();
    for c in &ctxs {
        lb_add(
            st.list_ctxs,
            &format!("{} ({})", c.title, if c.on { "actif" } else { "inactif" }),
        );
    }
    if ctxs.is_empty() {
        set_text(st.lbl_ctx_status, t("NoContext"));
    } else {
        let idx = sel.min(ctxs.len() - 1);
        unsafe {
            let _ = SendMessageW(
                st.list_ctxs,
                LB_SETCURSEL,
                Some(WPARAM(idx)),
                Some(LPARAM(0)),
            );
        }
        load_context_fields(st, idx);
    }
    st.suppress_ctx_sync = false;
}

fn load_context_fields(st: &mut SettingsState, idx: usize) {
    st.suppress_ctx_sync = true;
    let Some(c) = st.config.contexts_vec().into_iter().nth(idx).cloned() else {
        st.suppress_ctx_sync = false;
        return;
    };
    unsafe {
        let _ = SendMessageW(
            st.chk_ctx_on,
            BM_SETCHECK,
            Some(WPARAM(usize::from(c.on))),
            Some(LPARAM(0)),
        );
    }
    set_text(st.edt_ctx_title, &c.title);
    set_text(st.edt_ctx_app, c.app_str());
    let dpos = if c.desktop.is_nil() {
        0
    } else {
        st.desks
            .iter()
            .position(|(id, _)| *id == c.desktop)
            .map(|i| i + 1)
            .unwrap_or(0)
    };
    let spos = match c.screen_str() {
        "" => 0,
        Context::ONE_SCREEN => 1,
        Context::MANY_SCREENS => 2,
        other => st
            .screens
            .iter()
            .position(|s| s == other)
            .map(|i| i + 3)
            .unwrap_or(0),
    };
    unsafe {
        let _ = SendMessageW(
            st.cmb_ctx_desk,
            CB_SETCURSEL,
            Some(WPARAM(dpos)),
            Some(LPARAM(0)),
        );
        let _ = SendMessageW(
            st.cmb_ctx_screen,
            CB_SETCURSEL,
            Some(WPARAM(spos)),
            Some(LPARAM(0)),
        );
        let zcur = SendMessageW(st.cmb_ctx_zone, CB_GETCURSEL, None, None)
            .0
            .max(0) as usize;
        let _ = SendMessageW(
            st.cmb_ctx_zone,
            CB_SETCURSEL,
            Some(WPARAM(zcur)),
            Some(LPARAM(0)),
        );
        let act_pos = st
            .config
            .zones_vec()
            .get(zcur)
            .and_then(|z| c.zones_map().get(&z.id).copied())
            .map(|a| match a {
                Act::Show => 1,
                Act::Hide => 2,
                Act::Roll => 3,
            })
            .unwrap_or(0);
        let _ = SendMessageW(
            st.cmb_ctx_act,
            CB_SETCURSEL,
            Some(WPARAM(act_pos)),
            Some(LPARAM(0)),
        );
    }
    let sit = Situation {
        app: String::new(),
        desktop: VirtualDesktops::current(),
        screens: st.screens.clone(),
    };
    let status = if c.is_empty() {
        t("CtxEmpty")
    } else if !c.on {
        t("CtxOff")
    } else if c.matches(&sit) {
        t("CtxActive")
    } else {
        t("CtxIdle")
    };
    let now_info = fmt("CtxNow", &[t("CtxNoApp"), &st.screens.len().to_string()]);
    set_text(st.lbl_ctx_status, &format!("{status}\n{now_info}"));
    st.suppress_ctx_sync = false;
}

fn edit_selected_context(st: &mut SettingsState) {
    if st.suppress_ctx_sync {
        return;
    }
    let idx = unsafe { SendMessageW(st.list_ctxs, LB_GETCURSEL, None, None).0 };
    if idx < 0 {
        return;
    }
    let mut ctxs: Vec<Context> = st.config.contexts_vec().into_iter().cloned().collect();
    let Some(c) = ctxs.get_mut(idx as usize) else {
        return;
    };
    c.on = unsafe { SendMessageW(st.chk_ctx_on, BM_GETCHECK, None, None).0 != 0 };
    c.title = get_text(st.edt_ctx_title).trim().to_string();
    c.app = Some(get_text(st.edt_ctx_app).trim().to_string());
    let dpos = unsafe { SendMessageW(st.cmb_ctx_desk, CB_GETCURSEL, None, None).0 };
    c.desktop = if dpos > 0 {
        st.desks
            .get(dpos as usize - 1)
            .map(|(id, _)| *id)
            .unwrap_or_default()
    } else {
        Uuid::nil()
    };
    let spos = unsafe { SendMessageW(st.cmb_ctx_screen, CB_GETCURSEL, None, None).0 };
    c.screen = Some(match spos {
        1 => Context::ONE_SCREEN.to_string(),
        2 => Context::MANY_SCREENS.to_string(),
        n if n >= 3 => st.screens.get(n as usize - 3).cloned().unwrap_or_default(),
        _ => String::new(),
    });
    let zpos = unsafe { SendMessageW(st.cmb_ctx_zone, CB_GETCURSEL, None, None).0 };
    let apos = unsafe { SendMessageW(st.cmb_ctx_act, CB_GETCURSEL, None, None).0 };
    if zpos >= 0
        && let Some(z) = st.config.zones_vec().get(zpos as usize)
    {
        match apos {
            1 => {
                c.zones_mut().insert(z.id, Act::Show);
            }
            2 => {
                c.zones_mut().insert(z.id, Act::Hide);
            }
            3 => {
                c.zones_mut().insert(z.id, Act::Roll);
            }
            _ => {
                c.zones_mut().remove(&z.id);
            }
        }
    }
    st.config.set_contexts(ctxs.clone());
    post_event(UiEvent::SettingsApplyContexts(ctxs));
}

fn update_clean_button(st: &SettingsState) {
    let n = st
        .clean_checks
        .iter()
        .take(st.clean_keys.len())
        .filter(|&&c| unsafe { SendMessageW(c, BM_GETCHECK, None, None).0 != 0 })
        .count();
    let label = if n > 0 {
        fmt("CleanGo", &[&n.to_string()])
    } else {
        t("DoRecycle").to_string()
    };
    set_text(st.btn_recycle, &label);
}

fn start_cleanup_scan(hwnd: HWND, st: &mut SettingsState) {
    if st.scanning {
        return;
    }
    st.scanning = true;
    set_text(st.status_lbl, t("CleanScan"));
    let items = st.desktop_items.clone();
    let hraw = hwnd.0 as isize;
    thread::spawn(move || {
        let res = Cleanup::scan(&items, Local::now().naive_local(), Duration::from_secs(5));
        let ptr = Box::into_raw(Box::new(res));
        // SAFETY: `ptr` libéré par WM_CLEANUP_DONE dans settings_proc.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hraw as *mut _)),
                WM_CLEANUP_DONE,
                WPARAM(0),
                LPARAM(ptr as isize),
            );
        }
    });
}

unsafe extern "system" fn settings_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: lecture pointeur Rc<RefCell<SettingsState>>.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState> };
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
        WM_KEYDOWN if wparam.0 == 0x5A && unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 } => {
            post_event(UiEvent::Undo);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_TIMER if wparam.0 == TIMER_CLEANUP_DELAY => {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                    Some(hwnd),
                    TIMER_CLEANUP_DELAY,
                );
            }
            start_cleanup_scan(hwnd, &mut st_ref.borrow_mut());
            LRESULT(0)
        }
        WM_CLEANUP_DONE => {
            // SAFETY: `lparam` alloué par start_cleanup_scan via Box::into_raw.
            let found = unsafe { *Box::from_raw(lparam.0 as *mut Vec<Finding>) };
            let mut st = st_ref.borrow_mut();
            st.scanning = false;
            st.clean_keys.clear();
            let groups = format_cleanup_groups(&found);
            let mut row_idx = 0usize;
            for (hdr, rows) in &groups {
                for (key, line) in rows {
                    if row_idx >= MAX_CLEAN_ROWS {
                        break;
                    }
                    let c = st.clean_checks[row_idx];
                    set_text(c, &format!("[{hdr}] {line}"));
                    unsafe {
                        let _ = SendMessageW(c, BM_SETCHECK, Some(WPARAM(0)), Some(LPARAM(0)));
                        if st.page == 4 {
                            let _ = ShowWindow(c, SW_SHOW);
                        }
                    }
                    st.clean_keys.push(key.clone());
                    row_idx += 1;
                }
            }
            for &chk in st.clean_checks.iter().take(MAX_CLEAN_ROWS).skip(row_idx) {
                unsafe {
                    let _ = ShowWindow(chk, SW_HIDE);
                }
            }
            set_text(
                st.status_lbl,
                if found.is_empty() {
                    t("CleanNone")
                } else {
                    t("CleanText")
                },
            );
            st.findings = found;
            update_clean_button(&st);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let notif = ((wparam.0 >> 16) & 0xFFFF) as u32;
            match id {
                10..=14 => {
                    let mut st = st_ref.borrow_mut();
                    st.page = id - ID_TAB_BASE;
                    switch_page(&st, st.page);
                    if st.page == 4 {
                        schedule_cleanup_scan(hwnd);
                    }
                }
                ID_CHK_HOVER | ID_CHK_SNAP | ID_CHK_DIALOGS | ID_CHK_TITLE_BOLD
                | ID_CHK_TITLE_ITALIC => {
                    let mut st = st_ref.borrow_mut();
                    st.settings.open_on_hover =
                        unsafe { SendMessageW(st.chk_hover, BM_GETCHECK, None, None).0 != 0 };
                    st.settings.snap =
                        unsafe { SendMessageW(st.chk_snap, BM_GETCHECK, None, None).0 != 0 };
                    st.settings.dialogs =
                        unsafe { SendMessageW(st.chk_dialogs, BM_GETCHECK, None, None).0 != 0 };
                    st.settings.title_bold =
                        unsafe { SendMessageW(st.chk_title_bold, BM_GETCHECK, None, None).0 != 0 };
                    st.settings.title_italic = unsafe {
                        SendMessageW(st.chk_title_italic, BM_GETCHECK, None, None).0 != 0
                    };
                    post_event(UiEvent::SettingsApply(st.settings.clone()));
                }
                ID_CHK_AUTOSTART => {
                    let on = unsafe {
                        SendMessageW(st_ref.borrow().chk_autostart, BM_GETCHECK, None, None).0 != 0
                    };
                    set_autostart_enabled(on);
                }
                ID_BTN_THEME_AUTO | ID_BTN_THEME_DARK | ID_BTN_THEME_LIGHT => {
                    let mut st = st_ref.borrow_mut();
                    st.settings.theme = match id {
                        ID_BTN_THEME_DARK => ThemeChoice::Dark,
                        ID_BTN_THEME_LIGHT => ThemeChoice::Light,
                        _ => ThemeChoice::Auto,
                    };
                    post_event(UiEvent::SettingsApply(st.settings.clone()));
                }
                ID_BTN_TITLE_LEFT | ID_BTN_TITLE_CENTER | ID_BTN_TITLE_RIGHT => {
                    let mut st = st_ref.borrow_mut();
                    st.settings.title_align = match id {
                        ID_BTN_TITLE_CENTER => TitleAlign::Center,
                        ID_BTN_TITLE_RIGHT => TitleAlign::Right,
                        _ => TitleAlign::Left,
                    };
                    post_event(UiEvent::SettingsApply(st.settings.clone()));
                }
                ID_CMB_TITLE_FONT if notif == CBN_SELCHANGE => {
                    let mut st = st_ref.borrow_mut();
                    let sel =
                        unsafe { SendMessageW(st.cmb_title_font, CB_GETCURSEL, None, None).0 };
                    st.settings.title_font = if sel > 0 {
                        TITLE_FONTS
                            .get(sel as usize - 1)
                            .and_then(|f| validate_title_font(f))
                    } else {
                        None
                    };
                    post_event(UiEvent::SettingsApply(st.settings.clone()));
                }
                // Règles
                ID_LIST_RULES if notif == LBN_SELCHANGE => {
                    let mut st = st_ref.borrow_mut();
                    let idx = unsafe { SendMessageW(st.list_rules, LB_GETCURSEL, None, None).0 };
                    if idx >= 0 {
                        load_rule_fields(&mut st, idx as usize);
                    }
                }
                ID_BTN_RULE_ADD => {
                    let mut st = st_ref.borrow_mut();
                    if let Some(z) = st
                        .target_zones
                        .iter()
                        .find(|z| !z.is_inbox)
                        .or_else(|| st.target_zones.first())
                        .cloned()
                    {
                        let r = Rule::new(z.id, Filter::default());
                        st.draft_rules.insert(r.id, r);
                        refresh_rules_ui(&mut st);
                    }
                }
                ID_BTN_RULE_APPLY => {
                    let mut st = st_ref.borrow_mut();
                    let next: Vec<Rule> = all_rules(&st)
                        .into_iter()
                        .map(|o| st.draft_rules.remove(&o.id).unwrap_or(o))
                        .collect();
                    st.config.set_rules(next.clone());
                    refresh_rules_ui(&mut st);
                    post_event(UiEvent::SettingsApplyRules(next));
                }
                ID_BTN_RULE_DROP => {
                    let mut st = st_ref.borrow_mut();
                    st.draft_rules.clear();
                    refresh_rules_ui(&mut st);
                }
                ID_BTN_RULE_UP | ID_BTN_RULE_DOWN | ID_BTN_RULE_DEL => {
                    let mut st = st_ref.borrow_mut();
                    let idx = unsafe { SendMessageW(st.list_rules, LB_GETCURSEL, None, None).0 };
                    let mut rules = st.config.rules_owned();
                    if idx >= 0 && (idx as usize) < rules.len() {
                        let i = idx as usize;
                        if id == ID_BTN_RULE_UP && i > 0 {
                            rules.swap(i, i - 1);
                        } else if id == ID_BTN_RULE_DOWN && i + 1 < rules.len() {
                            rules.swap(i, i + 1);
                        } else if id == ID_BTN_RULE_DEL {
                            let removed = rules.remove(i);
                            st.draft_rules.remove(&removed.id);
                        }
                        st.config.set_rules(rules.clone());
                        refresh_rules_ui(&mut st);
                        post_event(UiEvent::SettingsApplyRules(rules));
                    }
                }
                ID_BTN_RULE_ALSO => {
                    let st = st_ref.borrow();
                    let idx = unsafe { SendMessageW(st.list_rules, LB_GETCURSEL, None, None).0 };
                    if idx >= 0
                        && let Some(r) = st.config.rules_vec().get(idx as usize)
                        && let Some(f) = r.cond()
                    {
                        let now = Local::now().naive_local();
                        let kept: Vec<String> = st
                            .desktop_items
                            .iter()
                            .filter(|it| {
                                !f.is_empty()
                                    && f.matches(it, now)
                                    && st.config.zone_of(&it.key).is_some()
                            })
                            .map(|it| it.key.clone())
                            .collect();
                        if !kept.is_empty() {
                            post_event(UiEvent::ZoneRuleAlso { keys: kept });
                        }
                    }
                }
                ID_CMB_RULE_ZONE | ID_CMB_RULE_KIND | ID_CMB_RULE_DAYS | ID_CMB_RULE_SIZE
                    if notif == CBN_SELCHANGE =>
                {
                    edit_selected_rule(&mut st_ref.borrow_mut());
                }
                ID_EDT_RULE_EXT | ID_EDT_RULE_NAME | ID_EDT_RULE_TARGET if notif == EN_CHANGE => {
                    edit_selected_rule(&mut st_ref.borrow_mut());
                }
                // Contextes
                ID_LIST_CTXS if notif == LBN_SELCHANGE => {
                    let mut st = st_ref.borrow_mut();
                    let idx = unsafe { SendMessageW(st.list_ctxs, LB_GETCURSEL, None, None).0 };
                    if idx >= 0 {
                        load_context_fields(&mut st, idx as usize);
                    }
                }
                ID_BTN_CTX_ADD => {
                    let mut st = st_ref.borrow_mut();
                    let mut ctxs: Vec<Context> =
                        st.config.contexts_vec().into_iter().cloned().collect();
                    let title = fmt("CtxNew", &[&(ctxs.len() + 1).to_string()]);
                    ctxs.push(Context {
                        title,
                        ..Default::default()
                    });
                    st.config.set_contexts(ctxs.clone());
                    refresh_contexts_ui(&mut st);
                    post_event(UiEvent::SettingsApplyContexts(ctxs));
                }
                ID_BTN_CTX_DEL => {
                    let mut st = st_ref.borrow_mut();
                    let idx = unsafe { SendMessageW(st.list_ctxs, LB_GETCURSEL, None, None).0 };
                    let mut ctxs: Vec<Context> =
                        st.config.contexts_vec().into_iter().cloned().collect();
                    if idx >= 0 && (idx as usize) < ctxs.len() {
                        ctxs.remove(idx as usize);
                        st.config.set_contexts(ctxs.clone());
                        refresh_contexts_ui(&mut st);
                        post_event(UiEvent::SettingsApplyContexts(ctxs));
                    }
                }
                ID_CHK_CTX_ON => {
                    if let Ok(mut st) = st_ref.try_borrow_mut()
                        && !st.suppress_ctx_sync
                    {
                        edit_selected_context(&mut st);
                    }
                }
                ID_EDT_CTX_TITLE | ID_EDT_CTX_APP if notif == EN_CHANGE => {
                    if let Ok(mut st) = st_ref.try_borrow_mut()
                        && !st.suppress_ctx_sync
                    {
                        edit_selected_context(&mut st);
                    }
                }
                ID_CMB_CTX_DESK | ID_CMB_CTX_SCREEN | ID_CMB_CTX_ZONE | ID_CMB_CTX_ACT
                    if notif == CBN_SELCHANGE =>
                {
                    if let Ok(mut st) = st_ref.try_borrow_mut()
                        && !st.suppress_ctx_sync
                    {
                        edit_selected_context(&mut st);
                    }
                }
                // Dispositions
                ID_BTN_SNAP_SAVE => {
                    let name = get_text(st_ref.borrow().edt_snap_name).trim().to_string();
                    if !name.is_empty() {
                        post_event(UiEvent::SaveSnapshot(name));
                    }
                }
                ID_LIST_SNAPS if notif == LBN_SELCHANGE => {
                    let st = st_ref.borrow();
                    let idx = unsafe { SendMessageW(st.list_snaps, LB_GETCURSEL, None, None).0 };
                    if idx >= 0
                        && let Some(s) = st.snapshots.get(idx as usize)
                    {
                        if let Ok(text) = std::fs::read_to_string(&s.file)
                            && let Ok(then) = enclave_core::Store::read(&text)
                        {
                            set_text(st.lbl_snap_diff, &format_snapshot_diff(&st.config, &then));
                            let missing = st.config.missing(&then);
                            let bl = if missing.len() == 1 {
                                t("BringOne").to_string()
                            } else {
                                fmt("BringMany", &[&missing.len().to_string()])
                            };
                            set_text(st.btn_bring, &bl);
                        } else {
                            set_text(st.lbl_snap_diff, t("SnapshotBad"));
                        }
                    }
                }
                ID_LIST_SNAPS if notif == LBN_DBLCLK => {
                    let snap = {
                        let st = st_ref.borrow();
                        let idx =
                            unsafe { SendMessageW(st.list_snaps, LB_GETCURSEL, None, None).0 };
                        st.snapshots.get(idx as usize).cloned()
                    };
                    if let Some(s) = snap
                        && let Ok(text) = std::fs::read_to_string(&s.file)
                        && let Ok(cfg) = enclave_core::Store::read(&text)
                    {
                        let label = if s.name.is_empty() {
                            format_date_time_short(s.date)
                        } else {
                            s.name
                        };
                        post_event(UiEvent::SettingsRestoreSnapshot(cfg, label));
                    }
                }
                ID_BTN_RESTORE_SNAP | ID_BTN_BRING_SNAP => {
                    let snap = {
                        let st = st_ref.borrow();
                        let idx =
                            unsafe { SendMessageW(st.list_snaps, LB_GETCURSEL, None, None).0 };
                        if idx >= 0 {
                            st.snapshots.get(idx as usize).cloned()
                        } else {
                            None
                        }
                    };
                    if let Some(s) = snap
                        && let Ok(text) = std::fs::read_to_string(&s.file)
                        && let Ok(cfg) = enclave_core::Store::read(&text)
                    {
                        let label = if s.name.is_empty() {
                            format_date_time_short(s.date)
                        } else {
                            s.name
                        };
                        if id == ID_BTN_RESTORE_SNAP {
                            post_event(UiEvent::SettingsRestoreSnapshot(cfg, label));
                        } else {
                            post_event(UiEvent::SettingsBringSnapshot(cfg, label));
                        }
                    }
                }
                // Ménage
                ID_BTN_SCAN => start_cleanup_scan(hwnd, &mut st_ref.borrow_mut()),
                ID_BTN_CLEAN_ALL => {
                    let st = st_ref.borrow();
                    let any_off = st
                        .clean_checks
                        .iter()
                        .take(st.clean_keys.len())
                        .any(|&c| unsafe { SendMessageW(c, BM_GETCHECK, None, None).0 == 0 });
                    let val = usize::from(any_off);
                    for &c in st.clean_checks.iter().take(st.clean_keys.len()) {
                        unsafe {
                            let _ =
                                SendMessageW(c, BM_SETCHECK, Some(WPARAM(val)), Some(LPARAM(0)));
                        }
                    }
                    update_clean_button(&st);
                }
                ID_BTN_RECYCLE_PICKED => {
                    let picked: Vec<String> = {
                        let st = st_ref.borrow();
                        st.clean_checks
                            .iter()
                            .enumerate()
                            .take(st.clean_keys.len())
                            .filter(|(_, c)| unsafe {
                                SendMessageW(**c, BM_GETCHECK, None, None).0 != 0
                            })
                            .map(|(i, _)| st.clean_keys[i].clone())
                            .collect()
                    };
                    if !picked.is_empty() {
                        post_event(UiEvent::SettingsRecycle(picked));
                        schedule_cleanup_scan(hwnd);
                    }
                }
                800..=811 => update_clean_button(&st_ref.borrow()),
                _ => {}
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
