//! Vraies opérations de fichiers via `IFileOperation` (mêmes questions, même Corbeille)
//! et ouverture sécurisée exclusivement par `PIDL`.

use std::collections::HashSet;
use std::ffi::c_void;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::thread;

use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOCONFIRMMKDIR, FOF_NOERRORUI, FOF_RENAMEONCOLLISION,
    FOF_SILENT, FileOperation, IFileOperation, IFileOperationProgressSink,
    IFileOperationProgressSink_Impl, IShellItem, SEE_MASK_IDLIST, SEE_MASK_NOCLOSEPROCESS,
    SHCreateItemFromParsingName, SHELLEXECUTEINFOW, SHParseDisplayName, SIGDN_FILESYSPATH,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_OK, MessageBoxW};
use windows::core::{HRESULT, PCWSTR, Ref, implement};

use crate::native::wide;

const FOFX_ADDUNDORECORD: u32 = 0x2000_0000;
const FOFX_RECYCLEONDELETE: u32 = 0x0008_0000;
const COPYENGINE_S_USER_IGNORED: u32 = 0x0027_0009;

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpKind {
    Rename,
    Move,
    Copy,
    Delete,
}

#[derive(Clone)]
struct Made {
    old: String,
    new_path: Option<String>,
    item_path: Option<String>,
    merged: bool,
}

/// Résultat d'une opération fichier : couples `(ancien, nouveau)` et fonction d'annulation.
#[derive(Clone)]
pub struct Outcome {
    pub done: Vec<(String, Option<String>)>,
    pub undo: Arc<dyn Fn() -> bool + Send + Sync>,
}

type Job = Box<dyn FnOnce() + Send>;

fn sta_worker() -> &'static mpsc::Sender<Job> {
    static TX: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        let _ = thread::Builder::new()
            .name("enclave-fichiers".into())
            .spawn(move || {
                // SAFETY: thread STA dédié à IFileOperation.
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                while let Ok(job) = rx.recv() {
                    job();
                }
                // SAFETY: symétrique à CoInitializeEx.
                unsafe {
                    CoUninitialize();
                }
            });
        tx
    })
}

fn run_on_sta<T: Send + 'static, F: FnOnce() -> T + Send + 'static>(f: F) -> T {
    let (tx, rx) = mpsc::channel();
    let _ = sta_worker().send(Box::new(move || {
        let _ = tx.send(f());
    }));
    rx.recv().expect("thread STA fichiers interrompu")
}

pub struct Files;

impl Files {
    pub fn rename(path: String, name: String, owner: HWND) -> Outcome {
        Self::run(OpKind::Rename, vec![path], None, Some(name), owner)
    }

    pub fn move_items(paths: Vec<String>, folder: String, owner: HWND) -> Outcome {
        Self::run(OpKind::Move, paths, Some(folder), None, owner)
    }

    pub fn copy_items(paths: Vec<String>, folder: String, owner: HWND) -> Outcome {
        Self::run(OpKind::Copy, paths, Some(folder), None, owner)
    }

    pub fn recycle(paths: Vec<String>, owner: HWND) -> Outcome {
        Self::run(OpKind::Delete, paths, None, None, owner)
    }

    fn run(
        kind: OpKind,
        paths: Vec<String>,
        folder: Option<String>,
        name: Option<String>,
        owner: HWND,
    ) -> Outcome {
        let owner_raw = owner.0 as isize;
        let done_made = run_on_sta(move || {
            let twin = kind == OpKind::Copy
                && folder.as_deref().is_some_and(|dest| {
                    paths.iter().any(|p| {
                        Path::new(p)
                            .parent()
                            .is_some_and(|par| par.to_string_lossy().eq_ignore_ascii_case(dest))
                    })
                });
            let more = if twin { FOF_RENAMEONCOLLISION.0 } else { 0 };
            perform(HWND(owner_raw as *mut c_void), more, |op| {
                let dest_item = folder.as_deref().and_then(|d| shell_item(d).ok());
                for p in &paths {
                    let Ok(item) = shell_item(p) else { continue };
                    // SAFETY: `op`, `item`, `dest_item` valides sur thread STA.
                    unsafe {
                        match kind {
                            OpKind::Rename => {
                                let nw = wide(name.as_deref().unwrap_or(""));
                                let _ = op.RenameItem(&item, PCWSTR(nw.as_ptr()), None);
                            }
                            OpKind::Move => {
                                if let Some(ref d) = dest_item {
                                    let _ = op.MoveItem(&item, d, PCWSTR::null(), None);
                                }
                            }
                            OpKind::Copy => {
                                if let Some(ref d) = dest_item {
                                    let _ = op.CopyItem(&item, d, PCWSTR::null(), None);
                                }
                            }
                            OpKind::Delete => {
                                let _ = op.DeleteItem(&item, None);
                            }
                        }
                    }
                }
            })
        });

        let pairs: Vec<(String, Option<String>)> = done_made
            .iter()
            .map(|d| {
                (
                    d.old.clone(),
                    if d.merged { None } else { d.new_path.clone() },
                )
            })
            .collect();
        let made_for_undo = done_made;
        let undo: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(move || {
            let snapshot = made_for_undo.clone();
            run_on_sta(move || undo_op(kind, &snapshot))
        });
        Outcome { done: pairs, undo }
    }

    /// Ouvre un élément par `PIDL` (jamais par chemin nu) sur un thread STA séparé.
    pub fn open(key: String) {
        let _ = thread::Builder::new()
            .name("enclave-ouverture".into())
            .spawn(move || {
                // SAFETY: thread STA dédié pour ShellExecuteExW.
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    let kw = wide(&key);
                    let mut pidl = std::ptr::null_mut();
                    let hr = SHParseDisplayName(PCWSTR(kw.as_ptr()), None, &mut pidl, 0, None);
                    if let Err(e) = hr {
                        let msg = wide(&format!("{key}\n\n{}", e.message()));
                        let title = wide("Enclave");
                        MessageBoxW(None, PCWSTR(msg.as_ptr()), PCWSTR(title.as_ptr()), MB_OK);
                        CoUninitialize();
                        return;
                    }
                    let dir_w = Path::new(&key)
                        .parent()
                        .map(|p| wide(&p.to_string_lossy()))
                        .unwrap_or_else(|| wide(""));
                    let mut info = SHELLEXECUTEINFOW {
                        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                        fMask: SEE_MASK_IDLIST | SEE_MASK_NOCLOSEPROCESS,
                        lpIDList: pidl as *mut c_void,
                        lpDirectory: PCWSTR(dir_w.as_ptr()),
                        nShow: 1,
                        ..Default::default()
                    };
                    let _ = ShellExecuteExW(&mut info);
                    if !info.hProcess.is_invalid() && !info.hProcess.0.is_null() {
                        let _ = CloseHandle(info.hProcess);
                    }
                    CoTaskMemFree(Some(pidl as *const c_void));
                    CoUninitialize();
                }
            });
    }
}

fn undo_op(kind: OpKind, done: &[Made]) -> bool {
    if done.is_empty() {
        return false;
    }
    let expected = done.iter().filter(|d| !d.merged).count();
    let silent = if kind == OpKind::Copy {
        FOF_SILENT.0 | FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0
    } else {
        0
    };
    let result = perform(HWND::default(), silent, |op| {
        for d in done {
            if d.merged {
                if kind == OpKind::Move {
                    let _ = std::fs::create_dir_all(&d.old);
                }
                continue;
            }
            let Some(ref cur_path) = d.item_path else {
                continue;
            };
            let Ok(item) = shell_item(cur_path) else {
                continue;
            };
            // SAFETY: appels COM valides sur thread STA.
            unsafe {
                match kind {
                    OpKind::Copy => {
                        let _ = op.DeleteItem(&item, None);
                    }
                    OpKind::Rename => {
                        let fname = Path::new(&d.old)
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let fw = wide(&fname);
                        let _ = op.RenameItem(&item, PCWSTR(fw.as_ptr()), None);
                    }
                    OpKind::Move | OpKind::Delete => {
                        let Some(parent) = Path::new(&d.old).parent() else {
                            continue;
                        };
                        let _ = std::fs::create_dir_all(parent);
                        let Ok(dest) = shell_item(&parent.to_string_lossy()) else {
                            continue;
                        };
                        let fname = Path::new(&d.old)
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let fw = wide(&fname);
                        let _ = op.MoveItem(&item, &dest, PCWSTR(fw.as_ptr()), None);
                    }
                }
            }
        }
    });
    result.len() >= expected
}

fn perform<F: FnOnce(&IFileOperation)>(owner: HWND, more: u32, fill: F) -> Vec<Made> {
    let state = Arc::new(Mutex::new(SinkState::default()));
    let sink: IFileOperationProgressSink = ProgressSink {
        state: state.clone(),
    }
    .into();
    // SAFETY: COM STA actif.
    unsafe {
        let Ok(op): windows_core::Result<IFileOperation> =
            CoCreateInstance(&FileOperation, None, CLSCTX_ALL)
        else {
            return Vec::new();
        };
        let flags = FOF_ALLOWUNDO.0
            | FOF_NOCONFIRMMKDIR.0
            | FOFX_ADDUNDORECORD
            | FOFX_RECYCLEONDELETE
            | more;
        let _ = op.SetOperationFlags(windows::Win32::UI::Shell::FILEOPERATION_FLAGS(flags));
        if !owner.is_invalid() && !owner.0.is_null() {
            let _ = op.SetOwnerWindow(owner);
        }
        let Ok(cookie) = op.Advise(&sink) else {
            return Vec::new();
        };
        fill(&op);
        let _ = op.PerformOperations();
        let _ = op.Unadvise(cookie);
    }
    state.lock().unwrap().done.clone()
}

#[derive(Default)]
struct SinkState {
    done: Vec<Made>,
    whole: HashSet<String>,
    cur_old: Option<String>,
    cur_there: Option<String>,
}

impl SinkState {
    fn before(&mut self, item: Option<&IShellItem>, to: Option<&IShellItem>, name: Option<&str>) {
        self.cur_old = item.and_then(item_path);
        self.cur_there = None;
        if let (Some(old), Some(dest)) = (&self.cur_old, to.and_then(item_path)) {
            let leaf = name
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| {
                    Path::new(old)
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                });
            if let Some(leaf) = leaf {
                let candidate = Path::new(&dest).join(leaf);
                if candidate.is_dir() {
                    self.cur_there = Some(candidate.to_string_lossy().to_string());
                }
            }
        }
    }

    fn after(&mut self, hr: HRESULT, made: Option<&IShellItem>) {
        if let Some(old) = self.cur_old.take()
            && hr.is_ok()
            && ((hr.0 as u32) & 0x7FFF_FFFF) != COPYENGINE_S_USER_IGNORED
            && !self.along(&old)
        {
            let now = made.and_then(item_path);
            let merged = self
                .cur_there
                .as_ref()
                .is_some_and(|t| now.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(t)));
            if !merged {
                self.whole.insert(old.to_lowercase());
            }
            self.done.push(Made {
                old,
                new_path: now.clone(),
                item_path: now,
                merged,
            });
        }
        self.cur_there = None;
    }

    fn along(&self, path: &str) -> bool {
        let mut cur = Path::new(path).parent();
        while let Some(d) = cur {
            if self.whole.contains(&d.to_string_lossy().to_lowercase()) {
                return true;
            }
            cur = d.parent();
        }
        false
    }
}

#[implement(IFileOperationProgressSink)]
struct ProgressSink {
    state: Arc<Mutex<SinkState>>,
}

impl IFileOperationProgressSink_Impl for ProgressSink_Impl {
    fn StartOperations(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(
        &self,
        _: u32,
        psi: Ref<'_, IShellItem>,
        _: &PCWSTR,
    ) -> windows_core::Result<()> {
        self.state.lock().unwrap().before(psi.as_ref(), None, None);
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        made: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        self.state.lock().unwrap().after(hr, made.as_ref());
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        psi: Ref<'_, IShellItem>,
        dest: Ref<'_, IShellItem>,
        name: &PCWSTR,
    ) -> windows_core::Result<()> {
        let n = unsafe { name.to_string().ok() };
        self.state
            .lock()
            .unwrap()
            .before(psi.as_ref(), dest.as_ref(), n.as_deref());
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        made: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        self.state.lock().unwrap().after(hr, made.as_ref());
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        psi: Ref<'_, IShellItem>,
        dest: Ref<'_, IShellItem>,
        name: &PCWSTR,
    ) -> windows_core::Result<()> {
        let n = unsafe { name.to_string().ok() };
        self.state
            .lock()
            .unwrap()
            .before(psi.as_ref(), dest.as_ref(), n.as_deref());
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        hr: HRESULT,
        made: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        self.state.lock().unwrap().after(hr, made.as_ref());
        Ok(())
    }
    fn PreDeleteItem(&self, _: u32, psi: Ref<'_, IShellItem>) -> windows_core::Result<()> {
        self.state.lock().unwrap().before(psi.as_ref(), None, None);
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        hr: HRESULT,
        made: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        self.state.lock().unwrap().after(hr, made.as_ref());
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
}

pub(crate) fn shell_item(path: &str) -> windows_core::Result<IShellItem> {
    let w = wide(path);
    // SAFETY: `w` terminé par NUL, COM initialisé.
    unsafe { SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None) }
}

pub(crate) fn item_path(item: &IShellItem) -> Option<String> {
    // SAFETY: lecture du nom Shell complet (SIGDN_FILESYSPATH = 0x80058000 / SIGDN_DESKTOPABSOLUTEPARSING = 0x80028000).
    unsafe {
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}
