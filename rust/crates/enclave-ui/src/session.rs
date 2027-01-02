//! Orchestrateur principal d'Enclave (`run_app`) : boucle Win32 unique,
//! instance unique `Local\Enclave-<sha256_16>`, persistance atomique, timers,
//! `Anchor`, `DesktopMouse`, `Hotkey`, `MenuClient`, `Watchdog`, `Reader`s et `erreurs.log`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use enclave_core::{
    BoxRect, Config, Context, Filter, History, Item, Layout, Monitor, Query, Reason, Rule, Search,
    Shortcut, Situation, Sort, Starter, Step, Store, View, Zone,
};
use enclave_shell::{
    Anchor, Backdrop, BlurredWall, Desktop, DesktopMouse, FileBox, Files, FrontApp, Hotkey,
    IconLoader, MenuClient, MenuRequest, Reader, ReaderEvent, Screens, VirtualDesktops, Wallpaper,
    Watchdog,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowExW, GetForegroundWindow, GetMessageW, HWND_MESSAGE, KillTimer,
    MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING, MSG, MessageBoxW, PostMessageW, PostQuitMessage,
    RegisterClassW, SetForegroundWindow, SetTimer, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenuEx, TranslateMessage, WINDOW_STYLE, WM_DISPLAYCHANGE, WM_NULL, WM_SETTINGCHANGE,
    WNDCLASSW,
};
use windows::core::PCWSTR;

use crate::d2d::D2dEngine;
use crate::dialog_bar::{DialogBar, DialogTarget};
use crate::dnd::{clipboard_get_files, clipboard_put_files};
use crate::draft::DraftWindow;
use crate::events::{UiEvent, WM_ENCLAVE_EVENT, post_event, set_session_hwnd};
use crate::first_run::FirstRunWindow;
use crate::note::NoteWindow;
use crate::query_window::QueryWindow;
use crate::search_bar::{SearchBar, SearchHit};
use crate::settings_window::SettingsWindow;
use crate::strings::{describe_filter, fmt, format_restored, format_why_hand, t, t_owned};
use crate::theme::ThemeState;
use crate::tray::Tray;
use crate::zone_window::ZoneWindow;

const TIMER_SAVE: usize = 1;
const TIMER_DISPLAY: usize = 2;
const TIMER_DATES: usize = 3;
const TIMER_REAP_HOST: usize = 4;
const TIMER_DIALOG_RETRY: usize = 5;
const WM_ENCLAVE_OPEN_SETTINGS: u32 = 0x8000 + 43;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn log_error(dir: &Path, msg: &str) {
    let path = dir.join("erreurs.log");
    if let Ok(meta) = fs::metadata(&path)
        && meta.len() > 1_048_576
    {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

struct ParsedArgs {
    config_dir: PathBuf,
    desktop_root: Option<String>,
}

fn parse_args(args: &[String]) -> Result<ParsedArgs, i32> {
    let default_dir = std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Enclave"))
        .unwrap_or_else(|| PathBuf::from("."));
    let mut config_dir = default_dir;
    let mut desktop_root = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                let Some(val) = args.get(i + 1) else {
                    return Err(2);
                };
                config_dir = PathBuf::from(val);
                i += 2;
            }
            "--desktop-root" => {
                let Some(val) = args.get(i + 1) else {
                    return Err(2);
                };
                desktop_root = Some(val.clone());
                i += 2;
            }
            _ => i += 1,
        }
    }
    Ok(ParsedArgs {
        config_dir,
        desktop_root,
    })
}

fn instance_mutex_name(config_dir: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(config_dir.to_string_lossy().to_lowercase().as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    format!("Local\\Enclave-{hex}")
}

struct Session {
    config_dir: PathBuf,
    desktop_root: Option<String>,
    store: Store,
    config: Config,
    history: History,
    theme: ThemeState,
    engine: Rc<D2dEngine>,
    monitors: Vec<Monitor>,
    walls: HashMap<String, BlurredWall>,
    desktop_items: Vec<Item>,
    feed_items: HashMap<Uuid, Vec<Item>>,
    feed_sigs: HashMap<Uuid, String>,
    folder_nav: HashMap<Uuid, String>,
    desktop_reader: Option<Reader>,
    feed_readers: HashMap<Uuid, Reader>,
    dialog_retry_left: u8,
    icons: IconLoader,
    tray: Tray,
    anchor: Option<Anchor>,
    front_app: FrontApp,
    desktop_mouse: Option<DesktopMouse>,
    hotkey: Option<Hotkey>,
    menu_client: MenuClient,
    backdrop: Option<Backdrop>,
    peeking: bool,
    hidden_all: bool,
    hid_native_icons: bool,
    zones_ui: BTreeMap<Uuid, ZoneWindow>,
    zone_hwnds: std::sync::Arc<std::sync::Mutex<Vec<isize>>>,
    search_bar: Option<SearchBar>,
    dialog_bar: Option<DialogBar>,
    draft_win: Option<DraftWindow>,
    note_win: Option<NoteWindow>,
    first_run: Option<FirstRunWindow>,
    settings_win: Option<SettingsWindow>,
    query_win: Option<QueryWindow>,
    dirty_save: bool,
    started_at: Instant,
    msg_hwnd: HWND,
}

impl Session {
    fn main_monitor(&self) -> Monitor {
        self.monitors
            .iter()
            .find(|m| m.primary)
            .or_else(|| self.monitors.first())
            .cloned()
            .unwrap_or_else(|| Monitor {
                id: "primary".into(),
                bounds: BoxRect::new(0.0, 0.0, 1920.0, 1080.0),
                work: BoxRect::new(0.0, 0.0, 1920.0, 1040.0),
                scale: 1.0,
                primary: true,
            })
    }

    fn monitor_for(&self, id: &str) -> Monitor {
        self.monitors
            .iter()
            .find(|m| m.id == id)
            .cloned()
            .unwrap_or_else(|| self.main_monitor())
    }

    fn schedule_save(&mut self) {
        self.dirty_save = true;
        // SAFETY: redémarre le timer de sauvegarde différée 500 ms.
        unsafe {
            SetTimer(Some(self.msg_hwnd), TIMER_SAVE, 500, None);
        }
    }

    fn flush_save(&mut self) {
        if !self.dirty_save {
            return;
        }
        self.dirty_save = false;
        if let Err(e) = self.store.save(&self.config) {
            log_error(&self.config_dir, &format!("save config: {e}"));
            self.show_note(fmt("SaveFailed", &[&e.to_string()]), None, false);
        }
        let kept = self.history.kept();
        if let Err(e) = self.store.save_history(&kept) {
            log_error(&self.config_dir, &format!("save history: {e}"));
        }
    }

    fn modify<F: FnOnce(&mut Config)>(&mut self, label: String, f: F) {
        if let Ok(before) = Store::write(&self.config) {
            self.history.push(Step::new(label, before));
        }
        f(&mut self.config);
        self.schedule_save();
        self.sync_feed_readers();
        self.sync_windows();
    }

    fn undo(&mut self) {
        let Some(step) = self.history.pop() else {
            return;
        };
        if let Some(undo_fn) = step.undo_files
            && !undo_fn()
        {
            self.show_note(fmt("UndoPartial", &[&step.label]), None, false);
        }
        if let Ok(restored) = Store::read(&step.before) {
            self.config = restored;
            self.schedule_save();
            self.sync_feed_readers();
            self.sync_windows();
        }
    }

    fn refresh_wallpapers_async(&self) {
        let mons = self.monitors.clone();
        thread::spawn(move || {
            let walls = Wallpaper::read(&mons);
            post_event(UiEvent::WallpaperReady(walls));
        });
    }

    fn show_note(&mut self, text: String, rule: Option<Rule>, secret: bool) {
        let m = self.main_monitor();
        self.note_win = NoteWindow::show(
            self.engine.clone(),
            self.theme.palette,
            text,
            rule,
            m.work.right() as i32,
            m.work.bottom() as i32,
            secret,
        );
    }

    fn current_situation(&mut self) -> Situation {
        Situation {
            app: self.front_app.name(),
            desktop: VirtualDesktops::current(),
            screens: self.monitors.iter().map(|m| m.id.clone()).collect(),
        }
    }

    fn items_for_zone(&self, z: &Zone, dist: &BTreeMap<Uuid, Vec<Item>>) -> Vec<Item> {
        if z.is_feed() {
            let raw = self.feed_items.get(&z.id).cloned().unwrap_or_default();
            let ord = z.order();
            if ord != Sort::Auto {
                Sorting_apply(&raw, ord)
            } else {
                raw
            }
        } else {
            dist.get(&z.id).cloned().unwrap_or_default()
        }
    }

    fn ensure_inbox_and_icons(&mut self) {
        if !self.config.zones_vec().iter().any(|z| z.is_inbox) {
            let m = self.main_monitor();
            let mut inbox = Zone {
                title: t("Inbox").to_string(),
                is_inbox: true,
                ..Default::default()
            };
            Layout::remember(
                &mut inbox,
                BoxRect::new(
                    m.work.x + 24.0,
                    m.work.y + 24.0,
                    380.0 * m.scale,
                    260.0 * m.scale,
                ),
                &m,
            );
            self.config.zones_slice_mut().insert(0, Some(inbox));
        }
        if !self.hid_native_icons && self.desktop_root.is_none() {
            let marker = self.config_dir.join("icones-masquees");
            let _ = fs::write(&marker, b"1");
            self.hid_native_icons = Desktop::set_icons(false, 10);
            Watchdog::start(&self.config_dir);
        }
    }

    fn sync_feed_readers(&mut self) {
        let wanted: HashMap<Uuid, Zone> = self
            .config
            .zones_vec()
            .into_iter()
            .filter(|z| z.is_feed())
            .map(|z| (z.id, z.clone()))
            .collect();
        self.feed_readers.retain(|id, _| wanted.contains_key(id));
        self.feed_sigs.retain(|id, _| wanted.contains_key(id));
        self.feed_items.retain(|id, _| wanted.contains_key(id));
        self.folder_nav.retain(|id, _| wanted.contains_key(id));
        for (id, z) in wanted {
            let effective_folder = self
                .folder_nav
                .get(&id)
                .cloned()
                .or_else(|| z.folder.clone());
            let basket_vec = z.basket_strings();
            let sig = format!(
                "f={}|q={}|b={}",
                effective_folder.as_deref().unwrap_or(""),
                serde_json::to_string(&z.query).unwrap_or_default(),
                basket_vec.as_deref().unwrap_or(&[]).join("\n"),
            );
            if self.feed_readers.contains_key(&id)
                && self.feed_sigs.get(&id).is_some_and(|prev| prev == &sig)
            {
                continue;
            }
            self.feed_readers.remove(&id);
            let r = Reader::new(
                effective_folder,
                z.query.clone(),
                basket_vec,
                z.ids.clone().map(|m| m.into_iter().collect()),
                move |event| {
                    post_event(UiEvent::ReaderMsg {
                        zone_id: Some(id),
                        event,
                    });
                },
            );
            self.feed_sigs.insert(id, sig);
            self.feed_readers.insert(id, r);
        }
    }

    fn sync_zone_hwnds(&self) {
        if let Ok(mut list) = self.zone_hwnds.lock() {
            *list = self
                .zones_ui
                .values()
                .map(|w| w.hwnd().0 as isize)
                .collect();
        }
    }

    fn sync_windows(&mut self) {
        let all_zones = self.config.zones_owned();
        if all_zones.is_empty() {
            self.zones_ui.clear();
            self.sync_zone_hwnds();
            return;
        }
        let fronts = self.config.fronts();
        let front_ids: Vec<Uuid> = fronts.iter().map(|z| z.id).collect();
        self.zones_ui.retain(|id, _| front_ids.contains(id));

        let placements = Layout::place(&fronts, &self.monitors);
        let now = Local::now().naive_local();
        let dist = self.config.distribute(&self.desktop_items, now, None);
        let sit = self.current_situation();

        let all_vis_rects: Vec<(Uuid, BoxRect)> = fronts
            .iter()
            .filter_map(|z| {
                let p = placements.get(&z.id)?;
                let mon = self.monitor_for(&z.monitor_id);
                let (_, ctx_roll) = self.config.shape(z, &sit);
                let vis = Layout::visible(
                    z,
                    p.rect,
                    mon.scale,
                    z.collapsed || p.forced_collapsed || ctx_roll,
                );
                Some((z.id, vis))
            })
            .collect();

        let mut icons_to_load: Vec<(String, i32)> = Vec::new();
        let mut icons_seen: std::collections::HashSet<(String, i32)> =
            std::collections::HashSet::new();
        for z in fronts {
            let Some(p) = placements.get(&z.id) else {
                continue;
            };
            let mon = self.monitor_for(&z.monitor_id);
            let (away, ctx_roll) = self.config.shape(&z, &sit);
            let collapsed = z.collapsed || p.forced_collapsed || ctx_roll;
            let tabs = self.config.tabs(z.id);
            let items = self.items_for_zone(&z, &dist);
            let wall = self.walls.get(&mon.id).cloned();
            let icon_sz = if z.view == View::Icons {
                (40.0 * mon.scale) as i32
            } else {
                (20.0 * mon.scale) as i32
            };
            if let Some(win) = self.zones_ui.get(&z.id) {
                win.set_theme(self.theme.clone(), self.config.settings().snap);
                win.update(z.clone(), tabs, items.clone(), mon, p.rect, collapsed);
                win.set_visible(!self.hidden_all && !away);
            } else if let Some(win) = ZoneWindow::new(
                self.engine.clone(),
                z.clone(),
                tabs,
                items.clone(),
                wall,
                mon,
                p.rect,
                collapsed,
                self.theme.clone(),
                self.config.settings().snap,
            ) {
                win.set_visible(!self.hidden_all && !away);
                self.zones_ui.insert(z.id, win);
            }
            if !collapsed
                && !self.hidden_all
                && !away
                && let Some(win) = self.zones_ui.get(&z.id)
            {
                for it in items.iter().take(300) {
                    if !win.has_icon(&it.key) && icons_seen.insert((it.key.to_lowercase(), icon_sz))
                    {
                        icons_to_load.push((it.key.clone(), icon_sz));
                    }
                }
            }
            if let Some(win) = self.zones_ui.get(&z.id) {
                win.set_current_folder(self.folder_nav.get(&z.id).cloned());
                let others: Vec<BoxRect> = all_vis_rects
                    .iter()
                    .filter(|(oid, _)| *oid != z.id)
                    .map(|(_, r)| *r)
                    .collect();
                win.set_other_rects(others);
                win.set_open_on_hover(self.config.settings().open_on_hover);
                let merge_targets: Vec<(Uuid, String)> = self
                    .config
                    .fronts()
                    .into_iter()
                    .filter(|o| o.id != z.id && (z.group.is_none() || o.group != z.group))
                    .map(|o| (o.id, o.title))
                    .collect();
                win.set_merge_targets(merge_targets);
            }
        }
        self.sync_zone_hwnds();
        Anchor::settle();
        for (key, sz) in icons_to_load {
            let k2 = key.clone();
            self.icons.load(key, sz, move |icon| {
                post_event(UiEvent::IconReady {
                    key: k2,
                    size: sz,
                    icon,
                });
            });
        }
    }

    fn check_dialog_bar(&mut self, reset_retries: bool) {
        if !self.config.settings().dialogs {
            if let Some(ref db) = self.dialog_bar {
                db.hide();
            }
            return;
        }
        if reset_retries {
            self.dialog_retry_left = 4;
        }
        // SAFETY: lecture de la fenêtre au premier plan.
        let fg = unsafe { GetForegroundWindow() };
        if FileBox::is_file_box(fg) {
            self.dialog_retry_left = 0;
            let targets: Vec<DialogTarget> = self
                .config
                .zones_vec()
                .into_iter()
                .filter_map(|z| {
                    let folder = self
                        .folder_nav
                        .get(&z.id)
                        .cloned()
                        .or_else(|| z.folder.clone())
                        .or_else(|| z.query.as_ref().and_then(|q| q.folder.clone()))?;
                    if !Path::new(&folder).is_dir() {
                        return None;
                    }
                    Some(DialogTarget {
                        zone_id: z.id,
                        title: z.title.clone(),
                        folder,
                        private: z.private,
                    })
                })
                .collect();
            if self.dialog_bar.is_none() {
                self.dialog_bar = DialogBar::new(self.engine.clone(), self.theme.palette);
            }
            if let Some(ref db) = self.dialog_bar {
                db.follow(fg, targets, self.theme.palette);
            }
        } else {
            if let Some(ref db) = self.dialog_bar {
                db.hide();
            }
            if enclave_shell::native::class_name(fg) == "#32770" && self.dialog_retry_left > 0 {
                self.dialog_retry_left -= 1;
                // SAFETY: réessai court (250 ms) pendant la construction de `Breadcrumb Parent`.
                unsafe {
                    SetTimer(Some(self.msg_hwnd), TIMER_DIALOG_RETRY, 250, None);
                }
            } else {
                self.dialog_retry_left = 0;
            }
        }
    }

    fn show_tray_menu(&mut self, x: i32, y: i32) {
        let hwnd = self.tray.hwnd();
        let undo_lbl = self
            .history
            .next_label()
            .map(|l| fmt("MenuUndo", &[l]))
            .unwrap_or_else(|| t("MenuUndoNone").to_string());
        let has_undo = self.history.next_label().is_some();
        // SAFETY: menu Win32 `#32768` natif depuis la notification.
        let cmd = unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let add = |id: usize, lbl: &str, grayed: bool| {
                let w = wide(lbl);
                let mut f = MF_STRING;
                if grayed {
                    f |= windows::Win32::UI::WindowsAndMessaging::MF_GRAYED;
                }
                let _ = AppendMenuW(menu, f, id, PCWSTR(w.as_ptr()));
            };
            add(
                1,
                if self.hidden_all {
                    t("MenuShow")
                } else {
                    t("MenuHide")
                },
                false,
            );
            add(2, t("MenuNew"), false);
            add(10, t("MenuNewFolder"), false);
            add(11, t("MenuNewSmart"), false);
            add(12, t("MenuNewBasket"), false);
            add(3, &undo_lbl, !has_undo);
            add(4, t("MenuSnapshot"), false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(5, t("MenuSettings"), false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(9, t("MenuQuit"), false);
            let _ = SetForegroundWindow(hwnd);
            let c = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, hwnd, None).0
                as usize;
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            c
        };
        match cmd {
            1 => self.handle_event(UiEvent::ToggleVisible),
            2 => self.handle_event(UiEvent::ZoneCreateNew),
            10 => self.handle_event(UiEvent::ZoneCreateFolder),
            11 => self.handle_event(UiEvent::ZoneCreateSmart),
            12 => self.handle_event(UiEvent::ZoneCreateBasket),
            3 => self.handle_event(UiEvent::Undo),
            4 => self.handle_event(UiEvent::SaveSnapshot(format!(
                "Disposition {}",
                Local::now().format("%d/%m %H:%M")
            ))),
            5 => self.handle_event(UiEvent::OpenSettings),
            9 => self.handle_event(UiEvent::QuitRequested),
            _ => {}
        }
    }

    fn toggle_peek(&mut self) {
        self.peeking = !self.peeking;
        Anchor::set_peeking(self.peeking);
        if self.peeking {
            self.backdrop = Some(Backdrop::new(0.42));
            if self.hidden_all {
                for w in self.zones_ui.values() {
                    w.set_visible(true);
                }
            }
            self.open_search();
        } else {
            if let Some(ref sb) = self.search_bar {
                sb.hide();
            }
            self.backdrop = None;
            if self.hidden_all {
                for w in self.zones_ui.values() {
                    w.set_visible(false);
                }
            }
        }
        self.sync_zone_hwnds();
        Anchor::settle();
    }

    fn open_search(&mut self) {
        let m = self.main_monitor();
        if self.search_bar.is_none() {
            self.search_bar = SearchBar::new(self.engine.clone(), self.theme.palette);
        }
        if let Some(ref sb) = self.search_bar {
            sb.open(m.bounds, m.scale, self.theme.palette);
        }
    }

    fn handle_event(&mut self, ev: UiEvent) {
        match ev {
            UiEvent::TrayLeftClick => self.handle_event(UiEvent::ToggleVisible),
            UiEvent::TrayRightClick { x, y } => self.show_tray_menu(x, y),
            UiEvent::TaskbarCreated => self.tray.re_add("Enclave"),
            UiEvent::QuitRequested => {
                self.flush_save();
                // SAFETY: sortie propre de la boucle Win32.
                unsafe {
                    PostQuitMessage(0);
                }
            }
            UiEvent::DisplayChanged => {
                // SAFETY: regroupe les changements d'écran sur 600 ms.
                unsafe {
                    SetTimer(Some(self.msg_hwnd), TIMER_DISPLAY, 600, None);
                }
            }
            UiEvent::SettingChanged => {
                self.theme = ThemeState::from_settings(self.config.settings());
                self.tray.update("Enclave", self.hidden_all);
                self.sync_windows();
            }
            UiEvent::WallpaperReady(walls) => {
                self.walls = walls;
                for z in self.config.fronts() {
                    let mon = self.monitor_for(&z.monitor_id);
                    if let Some(win) = self.zones_ui.get(&z.id) {
                        win.set_wall(self.walls.get(&mon.id).cloned());
                    }
                }
            }
            UiEvent::ReaderMsg { zone_id, event } => match event {
                ReaderEvent::Changed(Some(items)) => {
                    if let Some(zid) = zone_id {
                        self.feed_items.insert(zid, items);
                    } else {
                        self.desktop_items = items;
                        if !self.config.welcomed
                            && self.config.zones_vec().is_empty()
                            && self.first_run.is_none()
                        {
                            let m = self.main_monitor();
                            let proposed = Starter::propose(&self.desktop_items, &m, t_owned);
                            self.first_run = FirstRunWindow::show(
                                self.engine.clone(),
                                self.theme.palette,
                                proposed,
                                &self.monitors,
                                &self.walls,
                            );
                        }
                    }
                    self.sync_windows();
                }
                ReaderEvent::Changed(None) | ReaderEvent::Touched(_) => {}
                ReaderEvent::Renamed { old, new_path } => {
                    let baskets_only = zone_id.is_some();
                    if self.config.rename(&old, &new_path, baskets_only) {
                        self.history.rename(old, new_path);
                        self.schedule_save();
                        self.sync_windows();
                    }
                }
                ReaderEvent::Followed(pairs) => {
                    for (old, now) in pairs {
                        let _ = self.config.rename(&old, &now, true);
                    }
                    if let Some(zid) = zone_id
                        && let Some(r) = self.feed_readers.get(&zid)
                        && let Some(z) = self.config.zone_by_id_mut(zid)
                    {
                        z.ids = Some(r.ids().into_iter().collect());
                    }
                    self.schedule_save();
                }
            },
            UiEvent::IconReady { key, icon, .. } => {
                for w in self.zones_ui.values() {
                    w.set_icon(&key, icon.clone());
                }
            }
            UiEvent::ZoneOpenItem { zone_id, key } => {
                let is_folder_zone = self
                    .config
                    .zone_by_id(zone_id)
                    .is_some_and(|z| z.folder.is_some());
                let is_dir = Path::new(&key).is_dir();
                if is_folder_zone && is_dir {
                    self.handle_event(UiEvent::ZoneNavigateFolder {
                        zone_id,
                        folder: key,
                    });
                } else {
                    Files::open(key);
                }
            }
            UiEvent::ZoneMoveOrSize {
                zone_id,
                rect,
                is_resize,
            } => {
                let title = self
                    .config
                    .zone_by_id(zone_id)
                    .map(|z| z.title.clone())
                    .unwrap_or_default();
                let mon = self
                    .monitors
                    .iter()
                    .find(|m| {
                        m.bounds
                            .contains(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
                    })
                    .cloned()
                    .unwrap_or_else(|| self.main_monitor());
                let lbl = fmt(if is_resize { "DoSize" } else { "DoMove" }, &[&title]);
                self.modify(lbl, |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        Layout::remember(z, rect, &mon);
                    }
                    c.share(zone_id);
                });
            }
            UiEvent::ZoneToggleRoll { zone_id, collapsed } => {
                let title = self
                    .config
                    .zone_by_id(zone_id)
                    .map(|z| z.title.clone())
                    .unwrap_or_default();
                let lbl = fmt(if collapsed { "DoRoll" } else { "DoUnroll" }, &[&title]);
                self.modify(lbl, |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.collapsed = collapsed;
                    }
                    c.share(zone_id);
                });
            }
            UiEvent::ZoneToggleLock { zone_id } => {
                let (title, cur) = self
                    .config
                    .zone_by_id(zone_id)
                    .map(|z| (z.title.clone(), z.locked))
                    .unwrap_or_default();
                let lbl = fmt(if cur { "DoUnlock" } else { "DoLock" }, &[&title]);
                self.modify(lbl, |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.locked = !cur;
                    }
                    c.share(zone_id);
                });
            }
            UiEvent::ZoneTogglePrivate { zone_id } => {
                let (title, cur) = self
                    .config
                    .zone_by_id(zone_id)
                    .map(|z| (z.title.clone(), z.private))
                    .unwrap_or_default();
                let now_private = !cur;
                self.modify(fmt("DoPrivate", &[&title]), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.private = now_private;
                    }
                });
                let any_private = self.config.zones_vec().iter().any(|z| z.private);
                if let Some(ref sw) = self.settings_win {
                    sw.set_guarded(any_private);
                }
                if let Some(ref sb) = self.search_bar {
                    sb.set_guarded(any_private);
                }
                if let Some(ref qw) = self.query_win
                    && qw.zone_id() == zone_id
                {
                    qw.set_private(now_private, &title);
                }
                if now_private {
                    self.show_note(t("PrivateHint").to_string(), None, true);
                }
            }
            UiEvent::ZoneRename { zone_id, title } => {
                let old = self
                    .config
                    .zone_by_id(zone_id)
                    .map(|z| z.title.clone())
                    .unwrap_or_default();
                self.modify(fmt("DoRenameZone", &[&old]), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.title = title;
                    }
                });
            }
            UiEvent::ZoneDelete { zone_id } => {
                if self.config.zone_by_id(zone_id).is_some_and(|z| z.is_inbox) {
                    return;
                }
                let title = self
                    .config
                    .zone_by_id(zone_id)
                    .map(|z| z.title.clone())
                    .unwrap_or_default();
                self.modify(fmt("DoDeleteZone", &[&title]), |c| c.remove(zone_id));
            }
            UiEvent::ZoneSetView { zone_id, view } => {
                self.modify("Affichage".into(), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.view = view;
                    }
                });
            }
            UiEvent::ZoneSetSort { zone_id, sort } => {
                self.modify("Tri".into(), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.sort = sort;
                    }
                });
            }
            UiEvent::ZoneSetTint { zone_id, tint } => {
                self.modify("Teinte".into(), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.tint = tint;
                    }
                });
            }
            UiEvent::ZoneSetOpacity { zone_id, opacity } => {
                self.modify("Opacité".into(), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.opacity = Some(opacity.clamp(0.62, 1.0));
                    }
                });
            }
            UiEvent::ZoneSetTintIcons { zone_id, on } => {
                self.modify("Teinte icônes".into(), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        z.tint_icons = on;
                    }
                });
            }
            UiEvent::ZoneSelectTab { zone_id } => {
                self.config.show(zone_id);
                self.schedule_save();
                self.sync_windows();
            }
            UiEvent::ZoneCycleTab { zone_id } => {
                let tabs = self.config.tabs(zone_id);
                if tabs.len() > 1
                    && let Some(pos) = tabs.iter().position(|z| z.id == zone_id)
                {
                    let next = tabs[(pos + 1) % tabs.len()].id;
                    self.config.show(next);
                    self.schedule_save();
                    self.sync_windows();
                }
            }
            UiEvent::ZoneBasketRemove { zone_id, keys } => {
                self.modify("Retirer du panier".into(), |c| {
                    c.release(&keys, Some(zone_id));
                });
            }
            UiEvent::ZoneRuleAlso { keys } => {
                self.modify(t("DoRule").to_string(), |c| {
                    for z in c.zones_slice_mut().iter_mut().filter_map(|z| z.as_mut()) {
                        z.items_mut()
                            .retain(|k| !keys.iter().any(|x| x.eq_ignore_ascii_case(k)));
                    }
                });
            }
            UiEvent::ZoneSplitTab { zone_id } => {
                self.modify("Séparer l'onglet".into(), |c| c.split(zone_id));
            }
            UiEvent::ZoneMergeTab { from_id, into_id } => {
                self.modify("Grouper en onglets".into(), |c| c.merge(from_id, into_id));
            }
            UiEvent::ZoneReorderTab { zone_id, before_id } => {
                self.modify("Réordonner les onglets".into(), |c| {
                    c.order(zone_id, before_id)
                });
            }
            UiEvent::ZoneReorderTabStep { zone_id, delta } => {
                let tabs = self.config.tabs(zone_id);
                if tabs.len() > 1
                    && let Some(pos) = tabs.iter().position(|z| z.id == zone_id)
                {
                    let target_pos =
                        (pos as isize + delta).clamp(0, tabs.len() as isize - 1) as usize;
                    if target_pos != pos {
                        let before_id = if delta < 0 {
                            Some(tabs[target_pos].id)
                        } else {
                            tabs.get(target_pos + 1).map(|z| z.id)
                        };
                        self.modify("Réordonner les onglets".into(), |c| {
                            c.order(zone_id, before_id)
                        });
                    }
                }
            }
            UiEvent::ZoneMergeAtPoint { from_id, x, y } => {
                let target = self.config.fronts().into_iter().find(|o| {
                    if o.id == from_id {
                        return false;
                    }
                    let Some(w) = self.zones_ui.get(&o.id) else {
                        return false;
                    };
                    let mut r = windows::Win32::Foundation::RECT::default();
                    if unsafe {
                        windows::Win32::UI::WindowsAndMessaging::GetWindowRect(w.hwnd(), &mut r)
                            .is_err()
                    } {
                        return false;
                    }
                    let hh = (Layout::TITLE_HEIGHT * self.monitor_for(&o.monitor_id).scale) as i32;
                    x >= r.left && x <= r.right && y >= r.top && y <= r.top + hh + 8
                });
                if let Some(t_zone) = target {
                    self.modify("Grouper en onglets".into(), |c| c.merge(from_id, t_zone.id));
                }
            }
            UiEvent::ZoneSplitTabAt { zone_id, rect } => {
                let mon = self
                    .monitors
                    .iter()
                    .find(|m| {
                        m.bounds
                            .contains(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
                    })
                    .cloned()
                    .unwrap_or_else(|| self.main_monitor());
                self.modify("Séparer l'onglet".into(), |c| {
                    c.split(zone_id);
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        Layout::remember(z, rect, &mon);
                    }
                });
            }
            UiEvent::ZoneAssignItems {
                keys,
                target_id,
                index,
            } => {
                let title = self
                    .config
                    .zone_by_id(target_id)
                    .map(|z| z.title.clone())
                    .unwrap_or_default();
                let before_opt = Store::write(&self.config).ok();
                if let Some(before) = before_opt {
                    self.history
                        .push(Step::new(fmt("DoAssign", &[&title]), before));
                }
                self.config.assign(&keys, target_id, index, None);
                self.schedule_save();
                // Proposition d'apprentissage après 3 rangements manuels identiques
                let moved: Vec<Item> = self
                    .desktop_items
                    .iter()
                    .filter(|i| keys.iter().any(|k| k.eq_ignore_ascii_case(&i.key)))
                    .cloned()
                    .collect();
                let now = Local::now().naive_local();
                if let Some(rule) = self.config.learn(&moved, target_id, now) {
                    self.config.remember_asked(&rule);
                    let ext = rule
                        .cond()
                        .map(|f| format!(".{}", f.extensions))
                        .unwrap_or_default();
                    let others = self
                        .desktop_items
                        .iter()
                        .filter(|it| {
                            !keys.iter().any(|k| k.eq_ignore_ascii_case(&it.key))
                                && rule.cond().is_some_and(|f| f.matches(it, now))
                        })
                        .count();
                    let mut msg = fmt("LearnText", &[&ext, &title]);
                    if others > 0 {
                        msg.push(' ');
                        msg.push_str(&fmt("LearnEffect", &[&others.to_string()]));
                    }
                    self.show_note(msg, Some(rule), false);
                }
                self.sync_windows();
            }
            UiEvent::ZoneDropIntoFolder {
                folder,
                paths,
                copy,
            } => {
                if folder == "__RECYCLE__" {
                    self.handle_event(UiEvent::ZoneItemRecycle {
                        zone_id: Uuid::nil(),
                        keys: paths,
                    });
                    return;
                }
                let lbl = fmt(if copy { "DoCopyFiles" } else { "DoMoveFiles" }, &[&folder]);
                let before = Store::write(&self.config).unwrap_or_default();
                let outcome = if copy {
                    Files::copy_items(paths, folder, HWND::default())
                } else {
                    Files::move_items(paths, folder, HWND::default())
                };
                self.history.push(Step::with_files(
                    lbl,
                    before,
                    outcome.undo,
                    Some(outcome.done),
                ));
                if let Some(ref r) = self.desktop_reader {
                    r.refresh();
                }
                for r in self.feed_readers.values() {
                    r.refresh();
                }
            }
            UiEvent::ZoneDropFiles {
                target_id,
                paths,
                from_enclave,
                copy,
                index,
            } => {
                let Some(target) = self.config.zone_by_id(target_id).cloned() else {
                    return;
                };
                if target.query.is_some() {
                    return;
                }
                if target.basket.is_some() {
                    self.modify(fmt("DoAssign", &[&target.title]), |c| {
                        if let Some(z) = c.zone_by_id_mut(target_id) {
                            Config::collect(&paths, z, index);
                        }
                    });
                } else if let Some(folder) = target.folder {
                    let effective = self.folder_nav.get(&target_id).cloned().unwrap_or(folder);
                    let owner = self
                        .zones_ui
                        .get(&target_id)
                        .map(ZoneWindow::hwnd)
                        .unwrap_or_default();
                    let lbl = fmt(
                        if copy { "DoCopyFiles" } else { "DoMoveFiles" },
                        &[&target.title],
                    );
                    let before = Store::write(&self.config).unwrap_or_default();
                    let outcome = if copy {
                        Files::copy_items(paths, effective, owner)
                    } else {
                        Files::move_items(paths, effective, owner)
                    };
                    self.history.push(Step::with_files(
                        lbl,
                        before,
                        outcome.undo,
                        Some(outcome.done),
                    ));
                    if let Some(r) = self.feed_readers.get(&target_id) {
                        r.refresh();
                    }
                    if let Some(ref r) = self.desktop_reader {
                        r.refresh();
                    }
                } else {
                    let desks: Vec<String> = self
                        .desktop_root
                        .clone()
                        .into_iter()
                        .chain(enclave_shell::items::desktop_folders())
                        .collect();
                    let main_desk = desks.first().cloned().unwrap_or_default();
                    let is_on_desk = |p: &str| {
                        let pl = p.to_lowercase();
                        desks.iter().any(|d| {
                            let dl = d.trim_end_matches('\\').to_lowercase();
                            Path::new(&pl)
                                .parent()
                                .is_some_and(|par| par.to_string_lossy().to_lowercase() == dl)
                        })
                    };
                    let (on_desk, off_desk): (Vec<String>, Vec<String>) =
                        paths.into_iter().partition(|p| is_on_desk(p));
                    if !off_desk.is_empty() && !main_desk.is_empty() {
                        let owner = self
                            .zones_ui
                            .get(&target_id)
                            .map(ZoneWindow::hwnd)
                            .unwrap_or_default();
                        let lbl = fmt(
                            if copy { "DoCopyFiles" } else { "DoMoveFiles" },
                            &[&target.title],
                        );
                        let before = Store::write(&self.config).unwrap_or_default();
                        let outcome = if copy {
                            Files::copy_items(off_desk, main_desk.clone(), owner)
                        } else {
                            Files::move_items(off_desk, main_desk.clone(), owner)
                        };
                        let main_desk_lc = main_desk.trim_end_matches('\\').to_lowercase();
                        let created: Vec<String> = outcome
                            .done
                            .iter()
                            .filter_map(|(_, newp)| newp.clone())
                            .filter(|p| {
                                Path::new(p).parent().is_some_and(|par| {
                                    par.to_string_lossy().trim_end_matches('\\').to_lowercase()
                                        == main_desk_lc
                                })
                            })
                            .collect();
                        if !created.is_empty() {
                            self.config.assign(&created, target_id, index, None);
                            self.schedule_save();
                        }
                        self.history.push(Step::with_files(
                            lbl,
                            before,
                            outcome.undo,
                            Some(outcome.done),
                        ));
                        if let Some(ref r) = self.desktop_reader {
                            r.refresh();
                        }
                        for r in self.feed_readers.values() {
                            r.refresh();
                        }
                        self.sync_windows();
                    }
                    if !on_desk.is_empty() && (from_enclave || !copy) {
                        self.handle_event(UiEvent::ZoneAssignItems {
                            keys: on_desk,
                            target_id,
                            index,
                        });
                    }
                }
            }
            UiEvent::ZoneTakeAll { .. } => {}
            UiEvent::ZoneTakeAllMenu { zone_id, x, y } => {
                let cmd = unsafe {
                    let Ok(menu) = CreatePopupMenu() else {
                        return;
                    };
                    let add = |id: usize, lbl: &str| {
                        let w = wide(lbl);
                        let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(w.as_ptr()));
                    };
                    add(1, t("BasketCopyTo"));
                    add(2, t("BasketMoveTo"));
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    add(3, t("BasketEmptyAll"));
                    let c = TrackPopupMenuEx(
                        menu,
                        (TPM_RETURNCMD | TPM_RIGHTBUTTON).0,
                        x,
                        y,
                        self.msg_hwnd,
                        None,
                    )
                    .0 as usize;
                    let _ = DestroyMenu(menu);
                    c
                };
                match cmd {
                    1 | 2 => {
                        let keys: Vec<String> = self
                            .config
                            .zone_by_id(zone_id)
                            .and_then(|z| z.basket_strings())
                            .unwrap_or_default();
                        if !keys.is_empty() {
                            let dest = pick_folder_dialog(self.msg_hwnd, t("PickFolder"));
                            if let Some(folder) = dest {
                                let copy = cmd == 1;
                                let before = Store::write(&self.config).unwrap_or_default();
                                let outcome = if copy {
                                    Files::copy_items(keys.clone(), folder, self.msg_hwnd)
                                } else {
                                    Files::move_items(keys.clone(), folder, self.msg_hwnd)
                                };
                                if !copy {
                                    self.config.release(&keys, Some(zone_id));
                                    self.schedule_save();
                                }
                                self.history.push(Step::with_files(
                                    t("BasketTitle"),
                                    before,
                                    outcome.undo,
                                    Some(outcome.done),
                                ));
                                self.sync_feed_readers();
                                self.sync_windows();
                            }
                        }
                    }
                    3 => {
                        self.modify("Vider le panier".into(), |c| {
                            if let Some(z) = c.zone_by_id_mut(zone_id) {
                                z.basket = Some(Vec::new());
                            }
                        });
                    }
                    _ => {}
                }
            }
            UiEvent::ZoneBasketDragOut {
                zone_id,
                keys,
                copy,
            } => {
                if !copy {
                    self.modify("Sortir du panier".into(), |c| {
                        c.release(&keys, Some(zone_id));
                    });
                }
            }
            UiEvent::ZoneNavigateFolder { zone_id, folder } => {
                let root = self
                    .config
                    .zone_by_id(zone_id)
                    .and_then(|z| z.folder.clone());
                if let Some(root_dir) = root {
                    if folder.eq_ignore_ascii_case(&root_dir) {
                        self.folder_nav.remove(&zone_id);
                    } else {
                        self.folder_nav.insert(zone_id, folder);
                    }
                    self.feed_readers.remove(&zone_id);
                    self.sync_feed_readers();
                    self.sync_windows();
                }
            }
            UiEvent::ZoneOpenFolderExternal { folder } => Files::open(folder),
            UiEvent::ZoneOpenMenu { zone_id, x, y } => {
                if let Some(w) = self.zones_ui.get(&zone_id) {
                    w.show_zone_menu(x, y);
                }
            }
            UiEvent::ZoneItemMenu {
                zone_id,
                keys,
                x,
                y,
                extended,
            } => {
                let is_basket = self
                    .config
                    .zone_by_id(zone_id)
                    .is_some_and(|z| z.basket.is_some());
                let single_dir = keys.len() == 1 && Path::new(&keys[0]).is_dir();
                let mut extra = vec![t("Why").to_string()];
                if is_basket {
                    extra.push(t("BasketRemove").to_string());
                } else if single_dir {
                    extra.push(t("ShowInZone").to_string());
                }
                let req = MenuRequest {
                    x,
                    y,
                    extended,
                    keys: keys.clone(),
                    extra,
                };
                match self.menu_client.show(&req).as_deref() {
                    Some("rename") if keys.len() == 1 => {
                        if let Some(w) = self.zones_ui.get(&zone_id) {
                            w.start_inline_rename_item(keys[0].clone());
                        }
                    }
                    Some("delete") => self.handle_event(UiEvent::ZoneItemRecycle { zone_id, keys }),
                    Some("extra0") if keys.len() == 1 => {
                        self.handle_event(UiEvent::ZoneWhy {
                            zone_id,
                            key: keys[0].clone(),
                        });
                    }
                    Some("extra1") if is_basket => {
                        self.handle_event(UiEvent::ZoneBasketRemove { zone_id, keys });
                    }
                    Some("extra1") if single_dir => {
                        self.handle_event(UiEvent::ZoneCreateFolderZone(keys[0].clone()));
                    }
                    Some(err) if err.starts_with('!') => {
                        log_error(&self.config_dir, err);
                    }
                    _ => {}
                }
            }
            UiEvent::ZoneItemRename {
                zone_id,
                key,
                new_name,
            } => {
                let owner = self
                    .zones_ui
                    .get(&zone_id)
                    .map(ZoneWindow::hwnd)
                    .unwrap_or_default();
                let before = Store::write(&self.config).unwrap_or_default();
                let outcome = Files::rename(key.clone(), new_name.clone(), owner);
                self.history.push(Step::with_files(
                    fmt("DoRename", &[&new_name]),
                    before,
                    outcome.undo,
                    Some(outcome.done),
                ));
                if let Some(r) = self.desktop_reader.as_ref() {
                    r.refresh();
                }
            }
            UiEvent::ZoneItemRecycle { zone_id, keys } => {
                let owner = self
                    .zones_ui
                    .get(&zone_id)
                    .map(ZoneWindow::hwnd)
                    .unwrap_or_default();
                let before = Store::write(&self.config).unwrap_or_default();
                let outcome = Files::recycle(keys, owner);
                self.history.push(Step::with_files(
                    t("DoRecycle"),
                    before,
                    outcome.undo,
                    Some(outcome.done),
                ));
                if let Some(r) = self.desktop_reader.as_ref() {
                    r.refresh();
                }
            }
            UiEvent::ZoneItemCopy { keys, cut } => {
                let _ = clipboard_put_files(&keys, cut);
            }
            UiEvent::ZoneItemPaste { zone_id } => {
                let (paths, cut) = clipboard_get_files();
                if !paths.is_empty() {
                    self.handle_event(UiEvent::ZoneDropFiles {
                        target_id: zone_id,
                        paths,
                        from_enclave: false,
                        copy: !cut,
                        index: usize::MAX,
                    });
                }
            }
            UiEvent::ZoneWhy { zone_id, key } => {
                let Some(z) = self.config.zone_by_id(zone_id) else {
                    return;
                };
                let msg = if z.basket.is_some() {
                    let parent = Path::new(&key)
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    fmt("WhyBasket", &[&parent])
                } else if let Some(ref f) = z.folder {
                    fmt("WhyFolder", &[f])
                } else if let Some(ref q) = z.query {
                    fmt(
                        "WhyQuery",
                        &[
                            &q.filter.as_ref().map(describe_filter).unwrap_or_default(),
                            q.folder.as_deref().unwrap_or(""),
                        ],
                    )
                } else if let Some(it) = self
                    .desktop_items
                    .iter()
                    .find(|i| i.key.eq_ignore_ascii_case(&key))
                {
                    let now = Local::now().naive_local();
                    let (msg, rule_action) = match self.config.why(it, now) {
                        (Reason::ByHand, _, Some(dt)) => (format_why_hand(dt), None),
                        (Reason::ByHand, _, None) => (t("WhyFirst").to_string(), None),
                        (Reason::ByRule, Some(r), _) => {
                            let desc = r.cond().map(describe_filter).unwrap_or_default();
                            let num = self
                                .config
                                .rules_vec()
                                .iter()
                                .position(|x| x.id == r.id)
                                .map(|i| (i + 1).to_string())
                                .unwrap_or_else(|| "1".to_string());
                            (
                                fmt("WhyRule", &[&num, &z.title, &desc]),
                                Some((t("WhySee").to_string(), UiEvent::OpenSettingsPage(1))),
                            )
                        }
                        _ => (t("WhyNowhere").to_string(), None),
                    };
                    let m = self.main_monitor();
                    self.note_win = NoteWindow::show_with_action(
                        self.engine.clone(),
                        self.theme.palette,
                        msg,
                        None,
                        rule_action,
                        m.work.right() as i32,
                        m.work.bottom() as i32,
                        z.private,
                    );
                    return;
                } else {
                    t("WhyNowhere").to_string()
                };
                self.show_note(msg, None, z.private);
            }
            UiEvent::ZoneOpenQueryEditor { zone_id } => {
                if let Some(z) = self.config.zone_by_id(zone_id) {
                    self.query_win = QueryWindow::show(self.theme.palette, z);
                }
            }
            UiEvent::ZoneCreateNew => {
                self.ensure_inbox_and_icons();
                let m = self.main_monitor();
                let mut z = Zone {
                    title: t("NewZone").to_string(),
                    ..Default::default()
                };
                Layout::remember(
                    &mut z,
                    BoxRect::new(
                        m.work.x + 80.0,
                        m.work.y + 80.0,
                        380.0 * m.scale,
                        260.0 * m.scale,
                    ),
                    &m,
                );
                self.modify(t("DoCreate").to_string(), |c| {
                    c.zones_slice_mut().push(Some(z));
                });
            }
            UiEvent::ZoneCreateFolder => {
                if let Some(folder) = pick_folder_dialog(self.msg_hwnd, t("PickFolder")) {
                    self.handle_event(UiEvent::ZoneCreateFolderZone(folder));
                }
            }
            UiEvent::ZoneCreateFolderZone(folder) => {
                self.ensure_inbox_and_icons();
                let m = self.main_monitor();
                let title = Path::new(&folder)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| folder.clone());
                let mut z = Zone {
                    title,
                    folder: Some(folder),
                    ..Default::default()
                };
                Layout::remember(
                    &mut z,
                    BoxRect::new(
                        m.work.x + 120.0,
                        m.work.y + 120.0,
                        400.0 * m.scale,
                        280.0 * m.scale,
                    ),
                    &m,
                );
                self.modify(t("DoCreate").to_string(), |c| {
                    c.zones_slice_mut().push(Some(z));
                });
            }
            UiEvent::ZoneCreateSmart => {
                self.ensure_inbox_and_icons();
                let m = self.main_monitor();
                let dl = enclave_shell::items::known_folder(
                    &windows::Win32::UI::Shell::FOLDERID_Downloads,
                )
                .or_else(|| {
                    std::env::var("USERPROFILE")
                        .map(|u| format!("{u}\\Downloads"))
                        .ok()
                });
                let mut z = Zone {
                    title: t("SmartTitle").to_string(),
                    query: Some(Query {
                        folder: dl,
                        deep: true,
                        filter: Some(Filter {
                            days: 7,
                            ..Default::default()
                        }),
                    }),
                    ..Default::default()
                };
                Layout::remember(
                    &mut z,
                    BoxRect::new(
                        m.work.x + 140.0,
                        m.work.y + 140.0,
                        400.0 * m.scale,
                        280.0 * m.scale,
                    ),
                    &m,
                );
                self.modify(t("DoCreate").to_string(), |c| {
                    c.zones_slice_mut().push(Some(z));
                });
            }
            UiEvent::ZoneCreateBasket => {
                self.ensure_inbox_and_icons();
                let m = self.main_monitor();
                let mut z = Zone {
                    title: t("BasketTitle").to_string(),
                    basket: Some(Vec::new()),
                    ..Default::default()
                };
                Layout::remember(
                    &mut z,
                    BoxRect::new(
                        m.work.x + 100.0,
                        m.work.y + 100.0,
                        400.0 * m.scale,
                        280.0 * m.scale,
                    ),
                    &m,
                );
                self.modify(t("DoCreate").to_string(), |c| {
                    c.zones_slice_mut().push(Some(z));
                });
            }
            UiEvent::ZoneShowToast(msg) => self.show_note(msg, None, false),
            UiEvent::ZoneDropPrivateDisable { .. } => {}
            UiEvent::DraftPick { kind, rect } => {
                self.ensure_inbox_and_icons();
                let m = self.main_monitor();
                let mut z = Zone {
                    title: match kind {
                        1 => "Dossier".into(),
                        2 => t("SmartTitle").to_string(),
                        3 => t("BasketTitle").to_string(),
                        _ => t("NewZone").to_string(),
                    },
                    folder: if kind == 1 {
                        Some(
                            std::env::var("USERPROFILE")
                                .map(|u| format!("{u}\\Downloads"))
                                .unwrap_or_default(),
                        )
                    } else {
                        None
                    },
                    query: if kind == 2 {
                        Some(Query {
                            folder: std::env::var("USERPROFILE").ok(),
                            deep: false,
                            filter: Some(Filter::default()),
                        })
                    } else {
                        None
                    },
                    basket: if kind == 3 { Some(Vec::new()) } else { None },
                    ..Default::default()
                };
                let new_id = z.id;
                Layout::remember(&mut z, rect, &m);
                self.modify(t("DoCreate").to_string(), |c| {
                    c.zones_slice_mut().push(Some(z));
                });
                self.draft_win = None;
                if kind == 0
                    && let Some(w) = self.zones_ui.get(&new_id)
                {
                    w.start_inline_rename_zone();
                }
            }
            UiEvent::SearchQuery(q) => {
                let trimmed = q.trim();
                let mut scored: Vec<(i32, SearchHit)> = Vec::new();
                if !trimmed.is_empty() {
                    let now = Local::now().naive_local();
                    let dist = self.config.distribute(&self.desktop_items, now, None);
                    for z in self.config.zones_vec() {
                        for it in self.items_for_zone(z, &dist) {
                            if Search::match_text(&it.name, trimmed) {
                                scored.push((
                                    Search::rank(&it.name, trimmed),
                                    SearchHit {
                                        zone_id: z.id,
                                        zone_title: z.title.clone(),
                                        key: it.key.clone(),
                                        name: it.name.clone(),
                                        private: z.private,
                                    },
                                ));
                            }
                        }
                    }
                    scored.sort_by_key(|(r, _)| *r);
                }
                if let Some(ref sb) = self.search_bar {
                    sb.set_results(scored.into_iter().take(8).map(|(_, h)| h).collect());
                }
            }
            UiEvent::SearchPick { key, .. } => {
                if self.peeking {
                    self.toggle_peek();
                } else if let Some(ref sb) = self.search_bar {
                    sb.hide();
                }
                Files::open(key);
            }
            UiEvent::SearchClose => {
                if self.peeking {
                    self.toggle_peek();
                } else if let Some(ref sb) = self.search_bar {
                    sb.hide();
                }
            }
            UiEvent::DialogGo {
                dialog_hwnd,
                folder,
            } => {
                thread::spawn(move || {
                    let h = HWND(dialog_hwnd as *mut std::ffi::c_void);
                    if FileBox::go(h, &folder) {
                        FileBox::forget(h, &folder);
                    }
                });
            }
            UiEvent::DialogFocusZone(_) => {}
            UiEvent::NoteOfferAnswer { rule, accept } => {
                if accept {
                    self.modify("Créer une règle".into(), |c| {
                        c.rules_slice_mut().push(Some(rule));
                    });
                }
            }
            UiEvent::Undo => self.undo(),
            UiEvent::ToggleVisible => {
                self.hidden_all = !self.hidden_all;
                self.tray.update("Enclave", self.hidden_all);
                self.sync_windows();
            }
            UiEvent::SaveSnapshot(name) => {
                if let Err(e) = self.store.save_snapshot(&self.config, &name) {
                    log_error(&self.config_dir, &format!("snapshot: {e}"));
                }
            }
            UiEvent::OpenSettings => self.handle_event(UiEvent::OpenSettingsPage(0)),
            UiEvent::OpenSettingsPage(page) => {
                let snaps = self.store.snapshots();
                let any_private = self.config.zones_vec().iter().any(|z| z.private);
                if let Some(ref sw) = self.settings_win {
                    sw.open_on_page(page);
                } else {
                    self.settings_win = SettingsWindow::show_on_page(
                        self.theme.palette,
                        self.config.clone(),
                        self.desktop_items.clone(),
                        snaps,
                        any_private,
                        page,
                    );
                }
            }
            UiEvent::OpenSearch => self.open_search(),
            UiEvent::TogglePeek => self.toggle_peek(),
            UiEvent::FirstRunFinish { zones } => {
                self.first_run = None;
                self.config.welcomed = true;
                if let Some(zs) = zones {
                    self.modify(t("DoFirst").to_string(), |c| {
                        c.set_zones(zs);
                    });
                    if self.desktop_root.is_none() {
                        let marker = self.config_dir.join("icones-masquees");
                        let _ = fs::write(&marker, b"1");
                        self.hid_native_icons = Desktop::set_icons(false, 10);
                        Watchdog::start(&self.config_dir);
                    }
                } else {
                    self.schedule_save();
                }
                self.sync_windows();
            }
            UiEvent::SettingsApply(s) => {
                self.config.settings = Some(s);
                self.theme = ThemeState::from_settings(self.config.settings());
                self.schedule_save();
                self.sync_windows();
            }
            UiEvent::SettingsApplyRules(rules) => {
                self.modify("Modifier les règles".into(), |c| c.set_rules(rules));
            }
            UiEvent::SettingsApplyContexts(ctxs) => {
                self.modify(t("DoContext").to_string(), |c| c.set_contexts(ctxs));
            }
            UiEvent::SettingsRestoreSnapshot(cfg, label) => {
                self.modify(fmt("DoRestore", &[&label]), |c| *c = cfg);
            }
            UiEvent::SettingsBringSnapshot(cfg, label) => {
                self.modify(fmt("DoBring", &[&label]), |c| c.bring(&cfg));
            }
            UiEvent::SettingsRecycle(keys) => {
                let outcome = Files::recycle(keys, HWND::default());
                let before = Store::write(&self.config).unwrap_or_default();
                self.history.push(Step::with_files(
                    t("DoRecycle"),
                    before,
                    outcome.undo,
                    Some(outcome.done),
                ));
                if let Some(r) = self.desktop_reader.as_ref() {
                    r.refresh();
                }
            }
            UiEvent::SettingsPeekChanged(s) => {
                self.config.settings_mut().peek = s;
                if let Some(ref hk) = self.hotkey {
                    let _ = hk.set(s);
                }
                self.schedule_save();
            }
            UiEvent::QuerySave {
                zone_id,
                title,
                folder,
                deep,
                filter,
            } => {
                self.modify("Modifier la recherche".into(), |c| {
                    if let Some(z) = c.zone_by_id_mut(zone_id) {
                        if !title.trim().is_empty() {
                            z.title = title.trim().to_string();
                        }
                        z.query = Some(Query {
                            folder: Some(folder),
                            deep,
                            filter: Some(filter),
                        });
                    }
                });
            }
            UiEvent::DesktopDoubleClick => {
                if self.started_at.elapsed() > Duration::from_secs(1) {
                    self.handle_event(UiEvent::ToggleVisible);
                }
            }
            UiEvent::DesktopPressed => {
                self.draft_win = None;
            }
            UiEvent::DesktopDrawing(rect) => {
                if rect.w > 40.0 && rect.h > 40.0 {
                    if let Some(ref dw) = self.draft_win {
                        dw.update_preview(rect);
                    } else {
                        self.draft_win =
                            DraftWindow::show(self.engine.clone(), self.theme.palette, rect, true);
                    }
                }
            }
            UiEvent::DesktopDrawn(rect) => {
                if rect.w >= 120.0 && rect.h >= 80.0 {
                    if let Some(ref dw) = self.draft_win {
                        dw.switch_to_buttons(rect);
                    } else {
                        self.draft_win =
                            DraftWindow::show(self.engine.clone(), self.theme.palette, rect, false);
                    }
                } else {
                    self.draft_win = None;
                }
            }
            UiEvent::ForegroundPid(_) => {
                self.check_dialog_bar(true);
                self.sync_windows();
            }
            UiEvent::DesktopHostChanged => self.sync_windows(),
            UiEvent::HotkeyPeek => {
                if let Some(ref db) = self.dialog_bar
                    && db.is_visible()
                {
                    if !db.is_focused() {
                        db.take_focus();
                    } else {
                        db.hide();
                        self.toggle_peek();
                    }
                } else {
                    self.toggle_peek();
                }
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.flush_save();
        self.menu_client.stop();
        if self.hid_native_icons {
            let _ = Desktop::set_icons(true, 20);
            let _ = fs::remove_file(self.config_dir.join("icones-masquees"));
        }
    }
}

#[allow(non_snake_case)]
fn Sorting_apply(items: &[Item], sort: Sort) -> Vec<Item> {
    enclave_core::Sorting::apply(items, sort)
}

thread_local! {
    static ACTIVE_SESSION: RefCell<Option<Rc<RefCell<Session>>>> = const { RefCell::new(None) };
    static PENDING_EVENTS: RefCell<VecDeque<UiEvent>> = const { RefCell::new(VecDeque::new()) };
}

fn drain_events() {
    loop {
        let next = PENDING_EVENTS.with(|q| q.borrow_mut().pop_front());
        let Some(ev) = next else {
            break;
        };
        let rc = ACTIVE_SESSION.with(|slot| slot.borrow().clone());
        let Some(rc) = rc else {
            break;
        };
        match rc.try_borrow_mut() {
            Ok(mut s) => {
                s.handle_event(ev);
                drop(s);
            }
            Err(_) => {
                // Un appel modal (menu #32768, MessageBox, DnD) tient déjà le borrow :
                // replacer en tête et laisser la boucle externe dépiler au retour.
                PENDING_EVENTS.with(|q| q.borrow_mut().push_front(ev));
                break;
            }
        }
    }
}

unsafe extern "system" fn session_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ENCLAVE_EVENT {
        // SAFETY: `lparam` provient de `post_event` (`Box::into_raw`).
        let ev = unsafe { *Box::from_raw(lparam.0 as *mut UiEvent) };
        PENDING_EVENTS.with(|q| q.borrow_mut().push_back(ev));
        drain_events();
        return LRESULT(0);
    }
    if msg == WM_ENCLAVE_OPEN_SETTINGS {
        post_event(UiEvent::OpenSettings);
        return LRESULT(0);
    }
    if msg == WM_DISPLAYCHANGE {
        post_event(UiEvent::DisplayChanged);
        return LRESULT(0);
    }
    if msg == WM_SETTINGCHANGE {
        post_event(UiEvent::SettingChanged);
        return LRESULT(0);
    }
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_TIMER {
        ACTIVE_SESSION.with(|slot| {
            if let Some(rc) = slot.borrow().clone() {
                match wparam.0 {
                    TIMER_SAVE => {
                        unsafe {
                            let _ = KillTimer(Some(hwnd), TIMER_SAVE);
                        }
                        if let Ok(mut s) = rc.try_borrow_mut() {
                            s.flush_save();
                        } else {
                            unsafe {
                                SetTimer(Some(hwnd), TIMER_SAVE, 250, None);
                            }
                        }
                    }
                    TIMER_DISPLAY => {
                        unsafe {
                            let _ = KillTimer(Some(hwnd), TIMER_DISPLAY);
                        }
                        if let Ok(mut s) = rc.try_borrow_mut() {
                            s.monitors = Screens::read();
                            s.refresh_wallpapers_async();
                            s.sync_windows();
                        } else {
                            unsafe {
                                SetTimer(Some(hwnd), TIMER_DISPLAY, 250, None);
                            }
                        }
                    }
                    TIMER_DATES => {
                        if let Ok(mut s) = rc.try_borrow_mut() {
                            s.sync_windows();
                        }
                    }
                    TIMER_REAP_HOST => {
                        if let Ok(mut s) = rc.try_borrow_mut() {
                            s.menu_client.reap_if_idle();
                        }
                    }
                    TIMER_DIALOG_RETRY => {
                        unsafe {
                            let _ = KillTimer(Some(hwnd), TIMER_DIALOG_RETRY);
                        }
                        if let Ok(mut s) = rc.try_borrow_mut() {
                            s.check_dialog_bar(false);
                        }
                    }
                    _ => {}
                }
            }
        });
        drain_events();
        return LRESULT(0);
    }
    // SAFETY: procédure par défaut Win32.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Point d'entrée de l'application complète (`enclave.exe` hors `--shell-host` et `--watchdog`).
pub fn run_app(args: &[String]) -> i32 {
    let parsed = match parse_args(args) {
        Ok(p) => p,
        Err(code) => return code,
    };
    let _ = fs::create_dir_all(&parsed.config_dir);

    // Instance unique par dossier de configuration (`Local\Enclave-<sha256_16>`).
    let mutex_name_str = instance_mutex_name(&parsed.config_dir);
    let mutex_name = wide(&mutex_name_str);
    // SAFETY: mutex nommé Windows libéré en fin de fonction.
    let mutex = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) };
    let Ok(mutex_h) = mutex else {
        return 1;
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let cls = wide("Enclave.SessionMsg");
        // SAFETY: demande à l'instance déjà ouverte d'afficher les réglages.
        unsafe {
            if let Ok(existing) = FindWindowExW(
                Some(HWND_MESSAGE),
                None,
                PCWSTR(cls.as_ptr()),
                PCWSTR(mutex_name.as_ptr()),
            ) && !existing.is_invalid()
                && !existing.0.is_null()
            {
                let _ = PostMessageW(
                    Some(existing),
                    WM_ENCLAVE_OPEN_SETTINGS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            let _ = CloseHandle(mutex_h);
        }
        return 0;
    }

    // SAFETY: OleInitialize requis pour OLE Drag-and-Drop & COM STA.
    unsafe {
        let _ = OleInitialize(None);
    }

    // Chargement parallèle Store + History
    let dir_cfg = parsed.config_dir.clone();
    let cfg_handle = thread::spawn(move || {
        let mut st = Store::new(dir_cfg);
        let res = st.load();
        (st, res)
    });
    let dir_hist = parsed.config_dir.clone();
    let hist_handle = thread::spawn(move || {
        let mut st = Store::new(dir_hist);
        st.load_history()
    });

    let (store, load_res) = cfg_handle.join().unwrap();
    let past_steps = hist_handle.join().unwrap();
    let (loaded_cfg, restored_date) = match load_res {
        Ok(pair) => pair,
        Err(e) => {
            let msg = wide(&fmt("AllBroken", &[&e.to_string()]));
            let title = wide("Enclave");
            unsafe {
                MessageBoxW(
                    None,
                    PCWSTR(msg.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    MB_OK | MB_ICONERROR,
                );
                OleUninitialize();
                let _ = CloseHandle(mutex_h);
            }
            return 1;
        }
    };
    let config = loaded_cfg.unwrap_or_default();
    let theme = ThemeState::from_settings(config.settings());

    let Ok(engine) = D2dEngine::new().map(Rc::new) else {
        unsafe {
            OleUninitialize();
            let _ = CloseHandle(mutex_h);
        }
        return 1;
    };

    // Fenêtre message-only de coordination
    let cls = wide("Enclave.SessionMsg");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(session_wnd_proc),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    // SAFETY: fenêtre message-only unique.
    let msg_hwnd = unsafe {
        RegisterClassW(&wc);
        CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(mutex_name.as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
        .unwrap_or_default()
    };
    set_session_hwnd(msg_hwnd);

    let monitors = Screens::read();
    let tray = Tray::new("Enclave", false);

    let session = Rc::new(RefCell::new(Session {
        config_dir: parsed.config_dir.clone(),
        desktop_root: parsed.desktop_root.clone(),
        store,
        config,
        history: History::new(past_steps),
        theme,
        engine,
        monitors,
        walls: HashMap::new(),
        desktop_items: Vec::new(),
        feed_items: HashMap::new(),
        feed_sigs: HashMap::new(),
        folder_nav: HashMap::new(),
        desktop_reader: None,
        feed_readers: HashMap::new(),
        dialog_retry_left: 0,
        icons: IconLoader::default(),
        tray,
        anchor: None,
        front_app: FrontApp::default(),
        desktop_mouse: None,
        hotkey: None,
        menu_client: MenuClient::new(),
        backdrop: None,
        peeking: false,
        hidden_all: false,
        hid_native_icons: false,
        zones_ui: BTreeMap::new(),
        zone_hwnds: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        search_bar: None,
        dialog_bar: None,
        draft_win: None,
        note_win: None,
        first_run: None,
        settings_win: None,
        query_win: None,
        dirty_save: false,
        started_at: Instant::now(),
        msg_hwnd,
    }));
    ACTIVE_SESSION.with(|slot| *slot.borrow_mut() = Some(session.clone()));

    {
        let mut s = session.borrow_mut();
        s.refresh_wallpapers_async();
        let zone_hwnds_cb = s.zone_hwnds.clone();
        let anchor = Anchor::new(std::sync::Arc::new(move || {
            zone_hwnds_cb
                .lock()
                .map(|list| {
                    list.iter()
                        .map(|&h| HWND(h as *mut std::ffi::c_void))
                        .collect()
                })
                .unwrap_or_default()
        }));
        anchor.set_callbacks(
            Box::new(|pid| post_event(UiEvent::ForegroundPid(pid))),
            Box::new(|| post_event(UiEvent::DesktopHostChanged)),
        );
        s.anchor = Some(anchor);

        let dm = DesktopMouse::new();
        dm.set_callbacks(
            Box::new(|| post_event(UiEvent::DesktopDoubleClick)),
            Box::new(|| post_event(UiEvent::DesktopPressed)),
            Box::new(|r| post_event(UiEvent::DesktopDrawing(r))),
            Box::new(|r| post_event(UiEvent::DesktopDrawn(r))),
        );
        s.desktop_mouse = Some(dm);

        let hk = Hotkey::new();
        hk.set_callback(Box::new(|| post_event(UiEvent::HotkeyPeek)));
        let _ = hk.set(s.config.settings().peek);
        s.hotkey = Some(hk);

        if s.config.welcomed && s.desktop_root.is_none() && !s.config.zones_vec().is_empty() {
            let marker = s.config_dir.join("icones-masquees");
            let _ = fs::write(&marker, b"1");
            s.hid_native_icons = Desktop::set_icons(false, 10);
            Watchdog::start(&s.config_dir);
        }

        let reader = Reader::new(s.desktop_root.clone(), None, None, None, |event| {
            post_event(UiEvent::ReaderMsg {
                zone_id: None,
                event,
            });
        });
        s.desktop_reader = Some(reader);
        s.sync_feed_readers();
        s.sync_windows();

        if let Some(dt) = restored_date {
            s.show_note(format_restored(dt), None, false);
        }
    }

    // Minuteries périodiques (dates 30 min, arrêt --shell-host inactif 2 min)
    // SAFETY: timers Win32 associés à msg_hwnd.
    unsafe {
        SetTimer(Some(msg_hwnd), TIMER_DATES, 30 * 60 * 1000, None);
        SetTimer(Some(msg_hwnd), TIMER_REAP_HOST, 120 * 1000, None);
    }

    // Boucle de messages Win32
    // SAFETY: boucle standard GetMessageW/TranslateMessage/DispatchMessageW.
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Nettoyage ordonné
    ACTIVE_SESSION.with(|slot| {
        slot.borrow_mut().take();
    });
    drop(session);
    // SAFETY: destruction fenêtre message-only, OLE et mutex.
    unsafe {
        let _ = DestroyWindow(msg_hwnd);
        OleUninitialize();
        let _ = CloseHandle(mutex_h);
    }
    0
}

fn pick_folder_dialog(owner: HWND, title: &str) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    // SAFETY: dialogue Shell standard IFileOpenDialog sur thread STA.
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let _ = dlg.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        let tw = wide(title);
        let _ = dlg.SetTitle(PCWSTR(tw.as_ptr()));
        dlg.Show(Some(owner)).ok()?;
        let item = dlg.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const std::ffi::c_void));
        s
    }
}

#[allow(dead_code)]
fn _keep_unused_imports() {
    let _ = (Shortcut::default(), Context::default(), Rule::default());
}
