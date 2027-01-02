//! Événements internes postés vers la boucle de la `Session` (thread UI unique).

use std::sync::{Mutex, OnceLock};

use enclave_core::{BoxRect, Config, Filter, Rule, Settings, Sort, View};
use enclave_shell::{IconRgba, ReaderEvent};
use uuid::Uuid;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_ENCLAVE_EVENT: u32 = 0x8000 + 42;

#[derive(Debug, Clone)]
pub enum UiEvent {
    // Tray
    TrayLeftClick,
    TrayRightClick {
        x: i32,
        y: i32,
    },
    QuitRequested,
    TaskbarCreated,

    // Display / system
    DisplayChanged,
    SettingChanged,
    WallpaperReady(std::collections::HashMap<String, enclave_shell::BlurredWall>),
    ReaderMsg {
        zone_id: Option<Uuid>,
        event: ReaderEvent,
    },
    IconReady {
        key: String,
        size: i32,
        icon: std::sync::Arc<IconRgba>,
    },

    // Zone interactions
    ZoneOpenItem {
        zone_id: Uuid,
        key: String,
    },
    ZoneMoveOrSize {
        zone_id: Uuid,
        rect: BoxRect,
        is_resize: bool,
    },
    ZoneToggleRoll {
        zone_id: Uuid,
        collapsed: bool,
    },
    ZoneToggleLock {
        zone_id: Uuid,
    },
    ZoneTogglePrivate {
        zone_id: Uuid,
    },
    ZoneRename {
        zone_id: Uuid,
        title: String,
    },
    ZoneDelete {
        zone_id: Uuid,
    },
    ZoneSetView {
        zone_id: Uuid,
        view: View,
    },
    ZoneSetSort {
        zone_id: Uuid,
        sort: Sort,
    },
    ZoneSetTint {
        zone_id: Uuid,
        tint: Option<String>,
    },
    ZoneSetOpacity {
        zone_id: Uuid,
        opacity: f64,
    },
    ZoneSetTintIcons {
        zone_id: Uuid,
        on: bool,
    },
    ZoneSelectTab {
        zone_id: Uuid,
    },
    ZoneCycleTab {
        zone_id: Uuid,
    },
    ZoneSplitTab {
        zone_id: Uuid,
    },
    ZoneMergeTab {
        from_id: Uuid,
        into_id: Uuid,
    },
    ZoneReorderTab {
        zone_id: Uuid,
        before_id: Option<Uuid>,
    },
    ZoneReorderTabStep {
        zone_id: Uuid,
        delta: isize,
    },
    ZoneMergeAtPoint {
        from_id: Uuid,
        x: i32,
        y: i32,
    },
    ZoneSplitTabAt {
        zone_id: Uuid,
        rect: BoxRect,
    },
    ZoneAssignItems {
        keys: Vec<String>,
        target_id: Uuid,
        index: usize,
    },
    ZoneDropFiles {
        target_id: Uuid,
        paths: Vec<String>,
        from_enclave: bool,
        copy: bool,
        index: usize,
    },
    ZoneDropIntoFolder {
        folder: String,
        paths: Vec<String>,
        copy: bool,
    },
    ZoneTakeAll {
        zone_id: Uuid,
    },
    ZoneTakeAllMenu {
        zone_id: Uuid,
        x: i32,
        y: i32,
    },
    ZoneBasketDragOut {
        zone_id: Uuid,
        keys: Vec<String>,
        copy: bool,
    },
    ZoneBasketRemove {
        zone_id: Uuid,
        keys: Vec<String>,
    },
    ZoneNavigateFolder {
        zone_id: Uuid,
        folder: String,
    },
    ZoneOpenFolderExternal {
        folder: String,
    },
    ZoneOpenMenu {
        zone_id: Uuid,
        x: i32,
        y: i32,
    },
    ZoneItemMenu {
        zone_id: Uuid,
        keys: Vec<String>,
        x: i32,
        y: i32,
        extended: bool,
    },
    ZoneItemRename {
        zone_id: Uuid,
        key: String,
        new_name: String,
    },
    ZoneItemRecycle {
        zone_id: Uuid,
        keys: Vec<String>,
    },
    ZoneItemCopy {
        keys: Vec<String>,
        cut: bool,
    },
    ZoneItemPaste {
        zone_id: Uuid,
    },
    ZoneWhy {
        zone_id: Uuid,
        key: String,
    },
    ZoneOpenQueryEditor {
        zone_id: Uuid,
    },
    ZoneCreateNew,
    ZoneCreateFolder,
    ZoneCreateSmart,
    ZoneCreateBasket,
    ZoneCreateFolderZone(String),
    ZoneShowToast(String),
    ZoneDropPrivateDisable {
        zone_id: Uuid,
    },
    ZoneRuleAlso {
        keys: Vec<String>,
    },

    // Draft / Note / Search / DialogBar
    DraftPick {
        kind: u8,
        rect: BoxRect,
    },
    SearchQuery(String),
    SearchPick {
        zone_id: Uuid,
        key: String,
    },
    SearchClose,
    DialogGo {
        dialog_hwnd: isize,
        folder: String,
    },
    DialogFocusZone(Uuid),
    NoteOfferAnswer {
        rule: Rule,
        accept: bool,
    },

    // Global commands
    Undo,
    ToggleVisible,
    SaveSnapshot(String),
    OpenSettings,
    OpenSettingsPage(usize),
    OpenSearch,
    TogglePeek,

    // FirstRun / Settings / Query
    FirstRunFinish {
        zones: Option<Vec<enclave_core::Zone>>,
    },
    SettingsApply(Settings),
    SettingsApplyRules(Vec<Rule>),
    SettingsApplyContexts(Vec<enclave_core::Context>),
    SettingsRestoreSnapshot(Config, String),
    SettingsBringSnapshot(Config, String),
    SettingsRecycle(Vec<String>),
    SettingsPeekChanged(enclave_core::Shortcut),
    QuerySave {
        zone_id: Uuid,
        title: String,
        folder: String,
        deep: bool,
        filter: Filter,
    },

    // Raw mouse / anchor / hotkey
    DesktopDoubleClick,
    DesktopPressed,
    DesktopDrawing(BoxRect),
    DesktopDrawn(BoxRect),
    ForegroundPid(u32),
    DesktopHostChanged,
    HotkeyPeek,
}

static SESSION_HWND: OnceLock<Mutex<isize>> = OnceLock::new();

pub fn set_session_hwnd(hwnd: HWND) {
    let slot = SESSION_HWND.get_or_init(|| Mutex::new(0));
    *slot.lock().unwrap() = hwnd.0 as isize;
}

pub fn post_event(ev: UiEvent) {
    let raw = SESSION_HWND.get().map(|m| *m.lock().unwrap()).unwrap_or(0);
    if raw == 0 {
        return;
    }
    let ptr = Box::into_raw(Box::new(ev));
    // SAFETY: le receveur (`Session::wnd_proc`) reprend possession via `Box::from_raw`.
    let res = unsafe {
        PostMessageW(
            Some(HWND(raw as *mut std::ffi::c_void)),
            WM_ENCLAVE_EVENT,
            WPARAM(0),
            LPARAM(ptr as isize),
        )
    };
    if res.is_err() {
        // SAFETY: évite toute fuite mémoire si la fenêtre cible est déjà fermée.
        unsafe {
            drop(Box::from_raw(ptr));
        }
    }
}
