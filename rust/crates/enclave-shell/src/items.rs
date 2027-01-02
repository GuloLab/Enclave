//! Lecture du bureau, des dossiers, des recherches et des paniers (avec `ReadDirectoryChangesW` + `Lease`),
//! et chargeur d'icônes STA avec **cache LRU** et retry `E_PENDING` (`0x8000000A`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local, NaiveDateTime};
use enclave_core::{Item, Query};
use windows::Win32::Foundation::{CloseHandle, FILETIME, PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, GetDriveTypeW, GetFileAttributesW, OPEN_EXISTING, ReadDirectoryChangesW,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::SystemServices::SFGAO_FLAGS;
use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_Desktop, FOLDERID_PublicDesktop, IEnumShellItems, IShellItem,
    IShellItem2, IShellItemArray, IShellItemImageFactory, SHGetKnownFolderPath,
    SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
    SVGIO_ALLVIEW,
};
const SFGAO_CANRENAME: u32 = 0x0000_0010;
const SFGAO_CANDELETE: u32 = 0x0000_0020;
const SFGAO_STREAM: u32 = 0x0040_0000;
const SFGAO_FOLDER: u32 = 0x2000_0000;
const SFGAO_FILESYSTEM: u32 = 0x4000_0000;
use windows::core::{GUID, Interface, PCWSTR};

use crate::desktop::Desktop;
use crate::file_id::FileId;
use crate::files::shell_item;
use crate::lease::Lease;
use crate::native::wide;

const DRIVE_FIXED: u32 = 3;
const ONLINE_ATTRS: u32 = 0x1000 | 0x40000 | 0x400000;
const E_PENDING: i32 = 0x8000_000Au32 as i32;

const PKEY_LNK_TARGET: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25),
    pid: 2,
};
const PKEY_URL_TARGET: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x5CBF2787_48CF_4208_B90E_EE5E5D420294),
    pid: 2,
};

#[derive(Debug, Clone)]
pub enum ReaderEvent {
    Changed(Option<Vec<Item>>),
    Renamed { old: String, new_path: String },
    Touched(String),
    Followed(Vec<(String, String)>),
}

pub fn known_folder(id: &GUID) -> Option<String> {
    // SAFETY: SHGetKnownFolderPath alloue la chaîne via CoTaskMemAlloc.
    unsafe {
        let p = SHGetKnownFolderPath(id, windows::Win32::UI::Shell::KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

pub fn desktop_folders() -> Vec<String> {
    let mut out = Vec::new();
    if let Some(d) = known_folder(&FOLDERID_Desktop) {
        out.push(d);
    }
    if let Some(c) = known_folder(&FOLDERID_PublicDesktop) {
        out.push(c);
    }
    out
}

pub fn is_fixed_drive(path: &str) -> bool {
    let b = path.as_bytes();
    if b.len() < 2 || b[1] != b':' {
        return false;
    }
    let root = wide(&format!("{}:\\", b[0] as char));
    // SAFETY: `root` est terminée par NUL.
    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_FIXED }
}

pub struct Reader {
    folders: Vec<String>,
    paths: Arc<Mutex<Option<Vec<String>>>>,
    ids: Arc<Mutex<HashMap<String, String>>>,
    stop: Arc<AtomicBool>,
    refresh_tx: mpsc::Sender<()>,
    next_delay_ms: Arc<AtomicUsize>,
}

impl Reader {
    pub fn new<F>(
        root: Option<String>,
        query: Option<Query>,
        paths: Option<Vec<String>>,
        ids: Option<HashMap<String, String>>,
        on_event: F,
    ) -> Self
    where
        F: Fn(ReaderEvent) + Send + Sync + 'static,
    {
        let folders = if paths.is_some() {
            Vec::new()
        } else if let Some(ref q) = query {
            vec![q.folder.clone().unwrap_or_default()]
        } else if let Some(ref r) = root {
            vec![r.clone()]
        } else {
            desktop_folders()
        };
        let is_real_desktop = paths.is_none() && query.is_none() && root.is_none();
        let deep = query.as_ref().is_some_and(|q| q.deep);
        let paths_arc = Arc::new(Mutex::new(paths));
        let ids_arc = Arc::new(Mutex::new(ids.unwrap_or_default()));
        let stop = Arc::new(AtomicBool::new(false));
        let next_delay_ms = Arc::new(AtomicUsize::new(300));
        let (refresh_tx, refresh_rx) = mpsc::channel::<()>();

        let cb: Arc<dyn Fn(ReaderEvent) + Send + Sync> = Arc::new(on_event);
        let folders_t = folders.clone();
        let paths_t = paths_arc.clone();
        let ids_t = ids_arc.clone();
        let stop_t = stop.clone();
        let delay_t = next_delay_ms.clone();
        let tx_self = refresh_tx.clone();

        // Surveillance ReadDirectoryChangesW + Lease pour les disques fixes.
        let mut _leases: Vec<Lease> = Vec::new();
        let mut has_watcher = false;
        for f in &folders {
            if Path::new(f).is_dir() && (is_real_desktop || is_fixed_drive(f)) {
                has_watcher = true;
                let dir_w = f.clone();
                let stop_w = stop.clone();
                let tx_w = refresh_tx.clone();
                let cb_w = cb.clone();
                let is_query = query.is_some();
                let watch_stop = Arc::new(AtomicBool::new(false));
                let watch_stop_l = watch_stop.clone();
                let tx_l = refresh_tx.clone();
                if !is_real_desktop {
                    _leases.push(Lease::acquire(f, move || {
                        watch_stop_l.store(true, Ordering::SeqCst);
                        let _ = tx_l.send(());
                    }));
                }
                let _ = thread::Builder::new()
                    .name("enclave-watch".into())
                    .spawn(move || {
                        watch_dir(&dir_w, deep, is_query, &stop_w, &watch_stop, &tx_w, &cb_w);
                    });
            }
        }

        let _ = thread::Builder::new()
            .name("enclave-lecture".into())
            .spawn(move || {
                // SAFETY: thread STA dédié à la lecture du Shell.
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                let _keep_leases = _leases;
                let mut described: HashMap<String, (SystemTime, Item)> = HashMap::new();
                let mut targets: HashMap<String, (SystemTime, String)> = HashMap::new();
                let mut empty_count = 0usize;
                let mut known_seen = 0usize;
                let mut first_read = true;
                type ItemSig = (String, String, i64, Option<NaiveDateTime>);
                let mut last_sig: Option<Vec<ItemSig>> = None;

                while !stop_t.load(Ordering::SeqCst) {
                    let delay = delay_t.load(Ordering::SeqCst).clamp(300, 600_000);
                    let triggered = if first_read {
                        first_read = false;
                        true
                    } else {
                        let wait_ms = if is_real_desktop || paths_t.lock().unwrap().is_some() {
                            10_000
                        } else if has_watcher {
                            delay.max(600_000) as u64
                        } else {
                            delay.max(60_000) as u64
                        };
                        refresh_rx
                            .recv_timeout(Duration::from_millis(wait_ms))
                            .is_ok()
                    };
                    if stop_t.load(Ordering::SeqCst) {
                        break;
                    }
                    // Délai anti-rafale si déclenché explicitement (hors lecture initiale).
                    if triggered && last_sig.is_some() {
                        let debounce = delay.min(500);
                        thread::sleep(Duration::from_millis(debounce as u64));
                        while refresh_rx.try_recv().is_ok() {}
                    }
                    let t0 = Instant::now();
                    let work0 = thread_cpu_ms();
                    let mut seen = 0usize;
                    let mut moved = Vec::new();
                    let items = if let Some(list) = paths_t.lock().unwrap().clone() {
                        Some(gather_basket(
                            &list,
                            &ids_t,
                            &mut described,
                            &mut targets,
                            &mut moved,
                        ))
                    } else if let Some(ref q) = query {
                        find_query(q, &mut targets)
                    } else if let Some(ref r) = root {
                        read_folder(r, &mut targets)
                    } else {
                        Some(read_desktop(&folders_t, &mut seen, &mut targets))
                    };

                    if is_real_desktop
                        && (items.is_none()
                            || (seen == 0 && known_seen > 0 && {
                                empty_count += 1;
                                empty_count < 3
                            }))
                    {
                        thread::sleep(Duration::from_millis(300));
                        let _ = tx_self.send(());
                        continue;
                    }
                    empty_count = 0;
                    known_seen = seen;

                    let spent = t0.elapsed().as_millis() as usize;
                    let work = thread_cpu_ms().saturating_sub(work0) as usize;
                    if !is_real_desktop {
                        let next = (work * 20).max(spent.min(5000)).clamp(300, 600_000);
                        delay_t.store(next, Ordering::SeqCst);
                    }
                    if !moved.is_empty() {
                        cb(ReaderEvent::Followed(moved));
                    }
                    let new_sig = items.as_ref().map(|list| {
                        list.iter()
                            .map(|it| (it.key.clone(), it.name.clone(), it.size, it.modified))
                            .collect::<Vec<_>>()
                    });
                    if triggered || last_sig != new_sig {
                        last_sig = new_sig;
                        cb(ReaderEvent::Changed(items));
                    }
                }
                // SAFETY: symétrique à CoInitializeEx.
                unsafe {
                    CoUninitialize();
                }
            });

        Self {
            folders,
            paths: paths_arc,
            ids: ids_arc,
            stop,
            refresh_tx,
            next_delay_ms,
        }
    }

    pub fn folders(&self) -> &[String] {
        &self.folders
    }

    pub fn set_paths(&self, paths: Vec<String>) {
        *self.paths.lock().unwrap() = Some(paths);
        self.refresh();
    }

    pub fn ids(&self) -> HashMap<String, String> {
        self.ids.lock().unwrap().clone()
    }

    pub fn refresh(&self) {
        let _ = self.refresh_tx.send(());
    }

    pub fn delay_ms(&self) -> usize {
        self.next_delay_ms.load(Ordering::SeqCst)
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.refresh_tx.send(());
    }
}

fn watch_dir(
    dir: &str,
    deep: bool,
    is_query: bool,
    stop: &AtomicBool,
    watch_stop: &AtomicBool,
    tx: &mpsc::Sender<()>,
    cb: &Arc<dyn Fn(ReaderEvent) + Send + Sync>,
) {
    let dw = wide(dir);
    // SAFETY: ouverture dossier pour surveillance ReadDirectoryChangesW.
    let Ok(h) = (unsafe {
        CreateFileW(
            PCWSTR(dw.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }) else {
        return;
    };
    let mut buf = vec![0u8; 65_536];
    let filter =
        FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
    while !stop.load(Ordering::SeqCst) && !watch_stop.load(Ordering::SeqCst) {
        let mut got = 0u32;
        // SAFETY: `buf` valide et aligné pour FILE_NOTIFY_INFORMATION.
        let ok = unsafe {
            ReadDirectoryChangesW(
                h,
                buf.as_mut_ptr() as *mut c_void,
                buf.len() as u32,
                deep,
                filter,
                Some(&mut got),
                None,
                None,
            )
            .is_ok()
        };
        if !ok || got == 0 || stop.load(Ordering::SeqCst) {
            break;
        }
        let mut offset = 0usize;
        let mut old_name: Option<String> = None;
        while offset + std::mem::size_of::<FILE_NOTIFY_INFORMATION>() <= got as usize {
            // SAFETY: lecture bornée par `got`.
            let info = unsafe { &*(buf.as_ptr().add(offset) as *const FILE_NOTIFY_INFORMATION) };
            let name_len = (info.FileNameLength as usize) / 2;
            let name_slice =
                unsafe { std::slice::from_raw_parts(info.FileName.as_ptr(), name_len) };
            let rel = String::from_utf16_lossy(name_slice);
            let full = Path::new(dir).join(&rel).to_string_lossy().to_string();
            if !(is_query && full.to_lowercase().contains(r"\appdata\")) {
                match info.Action.0 {
                    3 => cb(ReaderEvent::Touched(full)), // FILE_ACTION_MODIFIED
                    4 => old_name = Some(full),          // FILE_ACTION_RENAMED_OLD_NAME
                    5 => {
                        if let Some(old) = old_name.take() {
                            cb(ReaderEvent::Renamed {
                                old,
                                new_path: full,
                            });
                        }
                        let _ = tx.send(());
                    }
                    _ => {
                        let _ = tx.send(());
                    }
                }
            }
            if info.NextEntryOffset == 0 {
                break;
            }
            offset += info.NextEntryOffset as usize;
        }
    }
    // SAFETY: fermeture du handle de surveillance.
    unsafe {
        let _ = CloseHandle(h);
    }
}

fn thread_cpu_ms() -> u64 {
    let mut born = FILETIME::default();
    let mut died = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: lecture des temps CPU du thread courant.
    let ok = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut born,
            &mut died,
            &mut kernel,
            &mut user,
        )
        .is_ok()
    };
    if !ok {
        return 0;
    }
    let to_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    (to_u64(kernel) + to_u64(user)) / 10_000
}

fn read_desktop(
    folders: &[String],
    seen: &mut usize,
    targets: &mut HashMap<String, (SystemTime, String)>,
) -> Vec<Item> {
    let mut out = Vec::new();
    let mut read_dirs = HashSet::new();
    for f in folders {
        if let Some(files) = read_folder(f, targets) {
            out.extend(files);
            read_dirs.insert(f.to_lowercase());
        }
    }
    if let Ok(view) = Desktop::view() {
        // SAFETY: lecture des éléments virtuels (Corbeille, Ce PC) depuis Explorer.
        if let Ok(arr) = unsafe { view.Items::<IShellItemArray>(SVGIO_ALLVIEW) } {
            let count = unsafe { arr.GetCount().unwrap_or(0) };
            *seen = count as usize;
            for i in 0..count {
                if let Ok(item) = unsafe { arr.GetItemAt(i) }
                    && let Some(key) = display_name(&item, SIGDN_DESKTOPABSOLUTEPARSING)
                {
                    let parent = Path::new(&key)
                        .parent()
                        .map(|p| p.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    if !read_dirs.contains(&parent)
                        && let Some(it) = describe_item(&item, None, targets)
                    {
                        out.push(it);
                    }
                }
            }
        }
    }
    out
}

fn read_folder(
    dir: &str,
    targets: &mut HashMap<String, (SystemTime, String)>,
) -> Option<Vec<Item>> {
    if !Path::new(dir).is_dir() {
        return None;
    }
    let show_hidden = reg_dword_explorer("Hidden") == 1;
    let show_super = reg_dword_explorer("ShowSuperHidden") == 1;
    let mut out = Vec::new();
    let Ok(folder_item) = shell_item(dir) else {
        return Some(out);
    };
    // SAFETY: énumération IEnumShellItems.
    let Ok(enm): windows_core::Result<IEnumShellItems> =
        (unsafe { folder_item.BindToHandler(None, &BHID_EnumItems) })
    else {
        return Some(out);
    };
    loop {
        let mut buf: [Option<IShellItem>; 1] = [None];
        let mut got = 0u32;
        // SAFETY: `buf` contient 1 slot.
        let hr = unsafe { enm.Next(&mut buf, Some(&mut got)) };
        if hr.is_err() || got == 0 {
            break;
        }
        if let Some(ref s) = buf[0]
            && let Some(it) = describe_item(s, Some((show_hidden, show_super)), targets)
        {
            out.push(it);
        }
    }
    Some(out)
}

fn find_query(q: &Query, targets: &mut HashMap<String, (SystemTime, String)>) -> Option<Vec<Item>> {
    let folder = q.folder.as_deref()?;
    if !Path::new(folder).is_dir() {
        return None;
    }
    let filter = q.filter.as_ref()?;
    let now = Local::now().naive_local();
    let want_folders = !q.deep || filter.kind == enclave_core::Kind::Folders;
    let mut matches = Vec::new();
    walk_dir(
        Path::new(folder),
        q.deep,
        0,
        12,
        &mut |entry_path, is_dir| {
            if is_dir && !want_folders {
                return;
            }
            let Ok(meta) = fs::metadata(entry_path) else {
                return;
            };
            let attrs = meta.file_attributes();
            if (attrs & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0)) != 0 {
                return;
            }
            let modified = meta
                .modified()
                .ok()
                .map(|t| DateTime::<Local>::from(t).naive_local());
            let name = entry_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let item = Item {
                key: entry_path.to_string_lossy().to_string(),
                name,
                folder: is_dir,
                is_virtual: false,
                can_rename: true,
                can_delete: true,
                modified,
                size: if is_dir { 0 } else { meta.len() as i64 },
                target: String::new(),
            };
            if filter.matches(&item, now) {
                matches.push(item);
            }
        },
    );
    matches.sort_by_key(|a| std::cmp::Reverse(a.modified));
    matches.truncate(1000);
    let mut out = Vec::with_capacity(matches.len());
    for m in matches {
        if let Ok(si) = shell_item(&m.key)
            && let Some(it) = describe_item(&si, None, targets)
        {
            out.push(it);
        }
    }
    Some(out)
}

fn walk_dir<F: FnMut(&Path, bool)>(
    dir: &Path,
    deep: bool,
    depth: usize,
    max_depth: usize,
    f: &mut F,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(|e| e.ok()) {
        let p = e.path();
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        f(&p, is_dir);
        if is_dir && deep && depth < max_depth {
            walk_dir(&p, true, depth + 1, max_depth, f);
        }
    }
}

fn gather_basket(
    paths: &[String],
    ids: &Arc<Mutex<HashMap<String, String>>>,
    described: &mut HashMap<String, (SystemTime, Item)>,
    targets: &mut HashMap<String, (SystemTime, String)>,
    moved: &mut Vec<(String, String)>,
) -> Vec<Item> {
    let mut out = Vec::new();
    let mut dead_roots = HashSet::new();
    let mut waited = false;
    for was in paths {
        let mut p = was.clone();
        let root = PathBuf::from(&p)
            .ancestors()
            .last()
            .map(|r| r.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if dead_roots.contains(&root) {
            continue;
        }
        if !Path::new(&p).exists() {
            if !Path::new(&root).is_dir() {
                dead_roots.insert(root);
                continue;
            }
            let maybe_id = ids.lock().unwrap().get(&p).cloned();
            let Some(id) = maybe_id else { continue };
            let Some(found) = FileId::find(&id, &p) else {
                continue;
            };
            if !waited {
                waited = true;
                thread::sleep(Duration::from_millis(500));
            }
            if !Path::new(&p).exists() {
                moved.push((p.clone(), found.clone()));
                if paths.iter().any(|x| x.eq_ignore_ascii_case(&found)) {
                    continue;
                }
                p = found;
            }
        }
        let Ok(meta) = fs::metadata(&p) else {
            continue;
        };
        let Ok(mtime) = meta.modified() else {
            continue;
        };
        let key_lc = p.to_lowercase();
        let need_desc = described
            .get(&key_lc)
            .is_none_or(|(prev, _)| *prev != mtime);
        if need_desc {
            if let Ok(si) = shell_item(&p)
                && let Some(it) = describe_item(&si, None, targets)
            {
                if let Some(id) = FileId::of(&p) {
                    ids.lock().unwrap().insert(p.clone(), id);
                }
                described.insert(key_lc.clone(), (mtime, it));
            } else {
                continue;
            }
        }
        if let Some((_, it)) = described.get(&key_lc) {
            out.push(it.clone());
        }
    }
    out
}

fn describe_item(
    s: &IShellItem,
    hide: Option<(bool, bool)>,
    targets: &mut HashMap<String, (SystemTime, String)>,
) -> Option<Item> {
    let key = display_name(s, SIGDN_DESKTOPABSOLUTEPARSING)?;
    let name = display_name(s, SIGDN_NORMALDISPLAY).unwrap_or_else(|| {
        Path::new(&key)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| key.clone())
    });
    let mask = SFGAO_FLAGS(
        SFGAO_CANRENAME | SFGAO_CANDELETE | SFGAO_STREAM | SFGAO_FOLDER | SFGAO_FILESYSTEM,
    );
    // SAFETY: GetAttributes sur IShellItem valide.
    let attrs = unsafe { s.GetAttributes(mask).unwrap_or_default() };
    let is_file = (attrs.0 & SFGAO_FILESYSTEM) != 0;
    let is_dir = is_file && (attrs.0 & SFGAO_FOLDER) != 0 && (attrs.0 & SFGAO_STREAM) == 0;
    let meta = if is_file {
        fs::metadata(&key).ok()
    } else {
        None
    };
    if let (Some((show_hidden, show_super)), Some(m)) = (hide, meta.as_ref()) {
        let fa = m.file_attributes();
        if (fa & FILE_ATTRIBUTE_HIDDEN.0) != 0
            && (!show_hidden || (!show_super && (fa & FILE_ATTRIBUTE_SYSTEM.0) != 0))
        {
            return None;
        }
    }
    let modified: Option<NaiveDateTime> = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .map(|t| DateTime::<Local>::from(t).naive_local());
    let size = meta
        .as_ref()
        .map(|m| if is_dir { 0 } else { m.len() as i64 })
        .unwrap_or(0);
    let target = if is_file {
        shortcut_target(
            s,
            &key,
            meta.as_ref().and_then(|m| m.modified().ok()),
            targets,
        )
    } else {
        String::new()
    };
    Some(Item {
        key,
        name,
        folder: is_dir,
        is_virtual: !is_file,
        can_rename: (attrs.0 & SFGAO_CANRENAME) != 0,
        can_delete: (attrs.0 & SFGAO_CANDELETE) != 0,
        modified,
        size,
        target,
    })
}

fn shortcut_target(
    s: &IShellItem,
    path: &str,
    mtime: Option<SystemTime>,
    targets: &mut HashMap<String, (SystemTime, String)>,
) -> String {
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let pkey = match ext.as_str() {
        "lnk" => &PKEY_LNK_TARGET,
        "url" => &PKEY_URL_TARGET,
        _ => return String::new(),
    };
    let lc = path.to_lowercase();
    if let (Some(mt), Some((prev, cached))) = (mtime, targets.get(&lc))
        && *prev == mt
    {
        return cached.clone();
    }
    let val = s
        .cast::<IShellItem2>()
        .ok()
        .and_then(|s2| unsafe { s2.GetString(pkey).ok() })
        .and_then(|p| {
            let text = unsafe { p.to_string().ok() };
            unsafe {
                CoTaskMemFree(Some(p.0 as *const c_void));
            }
            text
        })
        .unwrap_or_default();
    if let Some(mt) = mtime {
        targets.insert(lc, (mt, val.clone()));
    }
    val
}

fn display_name(s: &IShellItem, flag: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    // SAFETY: GetDisplayName alloue via CoTaskMemAlloc.
    unsafe {
        let p = s.GetDisplayName(flag).ok()?;
        let text = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        text
    }
}

fn reg_dword_explorer(name: &str) -> u32 {
    let sub = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
    let vn = wide(name);
    let mut hkey = HKEY::default();
    // SAFETY: lecture DWORD registre HKCU.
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
            return 0;
        }
        let mut val = 0u32;
        let mut sz = 4u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(vn.as_ptr()),
            None,
            None,
            Some(&mut val as *mut _ as *mut u8),
            Some(&mut sz),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok { val } else { 0 }
    }
}

// ---- IconLoader : pool STA (2 → 24 threads) + cache LRU borné (512 entrées) ----

#[derive(Debug, Clone)]
pub struct IconRgba {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

type IconReq = (String, i32, Box<dyn FnOnce(Arc<IconRgba>) + Send>);

pub struct IconLoader {
    tx: mpsc::Sender<IconReq>,
    rx: Arc<Mutex<mpsc::Receiver<IconReq>>>,
    threads: Arc<AtomicUsize>,
    busy: Arc<AtomicUsize>,
    cache: Arc<Mutex<IconLru>>,
}

struct IconLru {
    cap: usize,
    map: HashMap<(String, i32), Arc<IconRgba>>,
    order: VecDeque<(String, i32)>,
}

impl IconLru {
    fn new(cap: usize) -> Self {
        Self {
            cap,
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn get(&mut self, k: &(String, i32)) -> Option<Arc<IconRgba>> {
        let val = self.map.get(k)?.clone();
        self.order.retain(|x| x != k);
        self.order.push_back(k.clone());
        Some(val)
    }

    fn put(&mut self, k: (String, i32), v: Arc<IconRgba>) {
        if self.map.contains_key(&k) {
            self.order.retain(|x| x != &k);
        } else if self.map.len() >= self.cap
            && let Some(evict) = self.order.pop_front()
        {
            self.map.remove(&evict);
        }
        self.order.push_back(k.clone());
        self.map.insert(k, v);
    }
}

impl Default for IconLoader {
    fn default() -> Self {
        Self::new(512)
    }
}

impl IconLoader {
    const MAX_THREADS: usize = 24;

    pub fn new(cache_capacity: usize) -> Self {
        let (tx, rx) = mpsc::channel();
        let loader = Self {
            tx,
            rx: Arc::new(Mutex::new(rx)),
            threads: Arc::new(AtomicUsize::new(0)),
            busy: Arc::new(AtomicUsize::new(0)),
            cache: Arc::new(Mutex::new(IconLru::new(cache_capacity))),
        };
        loader.spawn_worker();
        loader.spawn_worker();
        loader
    }

    pub fn load<F>(&self, key: String, size: i32, done: F)
    where
        F: FnOnce(Arc<IconRgba>) + Send + 'static,
    {
        if let Some(hit) = self.cache.lock().unwrap().get(&(key.clone(), size)) {
            done(hit);
            return;
        }
        let _ = self.tx.send((key, size, Box::new(done)));
        if self.busy.load(Ordering::Relaxed) >= self.threads.load(Ordering::Relaxed)
            && self.threads.load(Ordering::Relaxed) < Self::MAX_THREADS
        {
            self.spawn_worker();
        }
    }

    fn spawn_worker(&self) {
        self.threads.fetch_add(1, Ordering::Relaxed);
        let rx = self.rx.clone();
        let busy = self.busy.clone();
        let cache = self.cache.clone();
        let _ = thread::Builder::new()
            .name("enclave-icones".into())
            .spawn(move || {
                // SAFETY: thread STA dédié à IShellItemImageFactory.
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                loop {
                    let req = {
                        let guard = rx.lock().unwrap();
                        guard.recv().ok()
                    };
                    let Some((key, size, done)) = req else {
                        break;
                    };
                    busy.fetch_add(1, Ordering::Relaxed);
                    if let Some(icon) = read_shell_icon(&key, size) {
                        let arc = Arc::new(icon);
                        cache.lock().unwrap().put((key, size), arc.clone());
                        done(arc);
                    }
                    busy.fetch_sub(1, Ordering::Relaxed);
                }
                // SAFETY: symétrique à CoInitializeEx.
                unsafe {
                    CoUninitialize();
                }
            });
    }
}

fn read_shell_icon(key: &str, size: i32) -> Option<IconRgba> {
    let mut flags = SIIGBF_RESIZETOFIT;
    if !key.starts_with("::") && !key.starts_with(r"\\") {
        let kw = wide(key);
        // SAFETY: lecture attributs pour ne jamais déclencher de téléchargement cloud.
        let attrs = unsafe { GetFileAttributesW(PCWSTR(kw.as_ptr())) };
        if attrs != u32::MAX && (attrs & ONLINE_ATTRS) != 0 {
            flags = SIIGBF_ICONONLY;
        }
    }
    let item = shell_item(key).ok()?;
    let factory: IShellItemImageFactory = item.cast().ok()?;
    let sz = SIZE { cx: size, cy: size };
    let try_get = |f| {
        for attempt in 0..10u64 {
            // SAFETY: appel COM STA valide.
            match unsafe { factory.GetImage(sz, f) } {
                Ok(hbm) => return Some(hbm),
                Err(e) if e.code().0 == E_PENDING => {
                    thread::sleep(Duration::from_millis(50 * (attempt + 1)));
                }
                Err(_) => return None,
            }
        }
        None
    };
    let hbm = try_get(flags).or_else(|| try_get(SIIGBF_ICONONLY))?;
    let icon = hbitmap_to_bgra(hbm);
    // SAFETY: libération du HBITMAP retourné par GetImage.
    unsafe {
        let _ = DeleteObject(hbm.into());
    }
    icon
}

fn hbitmap_to_bgra(hbm: windows::Win32::Graphics::Gdi::HBITMAP) -> Option<IconRgba> {
    // SAFETY: extraction des pixels top-down 32bpp BGRA via GetDIBits.
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(
            hbm.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut c_void),
        ) == 0
        {
            return None;
        }
        let w = bm.bmWidth.max(1) as u32;
        let h = bm.bmHeight.unsigned_abs().max(1);
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let rows = GetDIBits(
            dc,
            hbm,
            0,
            h,
            Some(bgra.as_mut_ptr() as *mut c_void),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        if rows == 0 {
            return None;
        }
        Some(IconRgba { w, h, bgra })
    }
}
