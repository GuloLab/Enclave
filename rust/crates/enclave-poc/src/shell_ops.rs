//! PoC 2 : IFolderView2, PIDL, IFileOperation + Sink, FSCTL_REQUEST_OPLOCK, FileId, --watchdog, --shell-host (IContextMenu2+3), IconLoader LRU.

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, HANDLE, HWND, LPARAM, LRESULT, POINT, SIZE, WAIT_OBJECT_0,
    WPARAM,
};
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_ID_INFO,
    FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FileIdInfo, GetFileInformationByHandleEx,
    GetFinalPathNameByHandleW, GetVolumeInformationByHandleW, OPEN_EXISTING, OpenFileById,
    READ_CONTROL, ReadDirectoryChangesW, VOLUME_NAME_DOS,
};
use windows::Win32::Storage::FileSystem::{FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, IServiceProvider,
};
use windows::Win32::System::IO::{DeviceIoControl, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Ole::OleFlushClipboard;
use windows::Win32::System::Threading::{
    CreateEventW, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_SFUIObject, CMF_CANRENAME, CMF_EXTENDEDVERBS, CMIC_MASK_PTINVOKE, CMINVOKECOMMANDINFOEX,
    FWF_NOICONS, FileOperation, GCS_VERBW, IContextMenu, IContextMenu2, IContextMenu3,
    IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IFolderView2,
    IShellBrowser, IShellItem, IShellItemArray, IShellItemImageFactory, IShellWindows,
    SEE_MASK_IDLIST, SEE_MASK_NOCLOSEPROCESS, SHCreateItemFromParsingName,
    SHCreateShellItemArrayFromIDLists, SHELLEXECUTEINFOW, SHParseDisplayName, SID_STopLevelBrowser,
    SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellExecuteExW,
    ShellWindows,
};
const CMIC_MASK_UNICODE: u32 = 0x0000_4000;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, EnumChildWindows, EnumWindows, GetAncestor,
    GetClassNameW, GetForegroundWindow, HMENU, IsWindowVisible, MF_SEPARATOR, MF_STRING, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WM_DRAWITEM, WM_INITMENUPOPUP,
    WM_MEASUREITEM, WM_MENUCHAR, WM_NULL, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, GUID, Interface, PCSTR, PCWSTR, implement};

const FSCTL_REQUEST_OPLOCK: u32 = 0x90240;
const OPLOCK_LEVEL_CACHE_READ: u32 = 1;
const OPLOCK_LEVEL_CACHE_HANDLE: u32 = 2;
const FILE_SUPPORTS_OPEN_BY_FILE_ID: u32 = 0x0100_0000;
const QUIET_OPEN_FLAGS: u32 = 0x0220_0000; // FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: tampon valide de 128 u16.
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn find_child(parent: HWND, target: &str) -> HWND {
    struct Ctx<'a> {
        target: &'a str,
        found: HWND,
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` pointe vers Ctx vivant pendant EnumChildWindows.
        let ctx = unsafe { &mut *(l.0 as *mut Ctx<'_>) };
        if class_name(h) == ctx.target {
            ctx.found = h;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        target,
        found: HWND::default(),
    };
    // SAFETY: EnumChildWindows est synchrone.
    unsafe {
        let _ = EnumChildWindows(Some(parent), Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

pub fn def_view() -> HWND {
    struct Ctx {
        found: HWND,
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` pointe vers Ctx vivant pendant EnumWindows.
        let ctx = unsafe { &mut *(l.0 as *mut Ctx) };
        let cls = class_name(h);
        if cls == "Progman" || cls == "WorkerW" {
            let d = find_child(h, "SHELLDLL_DefView");
            if !d.is_invalid() && !d.0.is_null() {
                ctx.found = d;
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        found: HWND::default(),
    };
    // SAFETY: EnumWindows est synchrone.
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

pub fn desktop_host() -> HWND {
    let d = def_view();
    if d.is_invalid() || d.0.is_null() {
        HWND::default()
    } else {
        // SAFETY: `d` est un HWND valide.
        unsafe { GetAncestor(d, windows::Win32::UI::WindowsAndMessaging::GA_ROOT) }
    }
}

pub fn native_icons_shown() -> bool {
    let d = def_view();
    if d.is_invalid() || d.0.is_null() {
        return false;
    }
    let lv = find_child(d, "SysListView32");
    if lv.is_invalid() || lv.0.is_null() {
        return false;
    }
    // SAFETY: `lv` est un HWND valide.
    unsafe { IsWindowVisible(lv).as_bool() }
}

pub fn desktop_view() -> windows_core::Result<IFolderView2> {
    // SAFETY: COM initialisé sur le thread appelant.
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let loc = VARIANT::from(0i32);
        let empty = VARIANT::default();
        let mut hwnd_out: i32 = 0;
        let disp =
            windows.FindWindowSW(&loc, &empty, SWC_DESKTOP, &mut hwnd_out, SWFO_NEEDDISPATCH)?;
        let sp: IServiceProvider = disp.cast()?;
        let browser: IShellBrowser = sp.QueryService(&SID_STopLevelBrowser)?;
        let view = browser.QueryActiveShellView()?;
        view.cast()
    }
}

pub fn set_native_icons(show: bool, tries: usize) -> bool {
    let flag = FWF_NOICONS.0 as u32;
    for _ in 0..tries {
        if let Ok(view) = desktop_view() {
            // SAFETY: interface COM valide sur thread STA.
            let hr = unsafe { view.SetCurrentFolderFlags(flag, if show { 0 } else { flag }) };
            if hr.is_ok() {
                for _ in 0..40 {
                    if native_icons_shown() == show {
                        return true;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
    false
}

/// Mode `--watchdog <pid> <dir>` : zéro init COM/D2D tant que le parent est vivant.
pub fn run_watchdog(pid: u32, dir: &str) {
    if pid != 0 {
        // SAFETY: OpenProcess/WaitForSingleObject/CloseHandle avec handle valide.
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                let _ = WaitForSingleObject(h, u32::MAX);
                let _ = CloseHandle(h);
            }
        }
    }
    let marker = Path::new(dir).join("icones-masquees");
    if marker.exists() {
        // SAFETY: init COM paresseuse uniquement quand il faut restaurer le bureau.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        if set_native_icons(true, 120) {
            let _ = fs::remove_file(&marker);
        }
        // SAFETY: symétrique à CoInitializeEx.
        unsafe {
            CoUninitialize();
        }
    }
}

// ---- `--shell-host <pid>` avec IContextMenu2 + IContextMenu3::HandleMenuMsg2 ----

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MenuRequest {
    x: i32,
    y: i32,
    #[serde(default)]
    extended: bool,
    keys: Vec<String>,
    #[serde(default)]
    extra: Vec<String>,
}

struct MenuHostState {
    cm2: Option<IContextMenu2>,
    cm3: Option<IContextMenu3>,
}

static mut MENU_STATE: Option<MenuHostState> = None;

const WM_APP_SHOW_MENU: u32 = 0x8000 + 10;

unsafe extern "system" fn menu_host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(
        msg,
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR
    ) {
        // SAFETY: accès exclusif sur le thread UI de `--shell-host`.
        if let Some(state) = unsafe { &*std::ptr::addr_of!(MENU_STATE) } {
            if let Some(ref cm3) = state.cm3 {
                let mut res = LRESULT(0);
                // SAFETY: `cm3` vivant pendant TrackPopupMenuEx.
                if unsafe { cm3.HandleMenuMsg2(msg, wparam, lparam, Some(&mut res)) }.is_ok() {
                    if msg != WM_INITMENUPOPUP {
                        return res;
                    }
                    return LRESULT(0);
                }
            }
            if let Some(ref cm2) = state.cm2 {
                // SAFETY: `cm2` vivant pendant TrackPopupMenuEx.
                if unsafe { cm2.HandleMenuMsg(msg, wparam, lparam) }.is_ok()
                    && msg != WM_INITMENUPOPUP
                {
                    return LRESULT(1);
                }
            }
        }
    }
    if msg == WM_APP_SHOW_MENU {
        // SAFETY: `lparam` pointe vers une requête transmise par le thread lecteur stdin.
        let req_box = unsafe {
            Box::from_raw(lparam.0 as *mut (MenuRequest, u32, std::sync::mpsc::Sender<String>))
        };
        let (req, parent, tx) = *req_box;
        let out = show_context_menu(hwnd, &req, parent);
        let _ = tx.send(out);
        return LRESULT(0);
    }
    // SAFETY: procédure par défaut Win32.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub fn run_shell_host(parent: u32) {
    // SAFETY: init COM STA, création fenêtre outil invisible et boucle de messages Win32.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        MENU_STATE = Some(MenuHostState {
            cm2: None,
            cm3: None,
        });
        let cls_w = wide("Enclave.MenuHost");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(menu_host_proc),
            lpszClassName: PCWSTR(cls_w.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let title_w = wide("Enclave.Menu");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP,
            -32000,
            -32000,
            1,
            1,
            None,
            None,
            None,
            None,
        )
        .unwrap_or_default();

        let hwnd_raw = hwnd.0 as isize;
        thread::spawn(move || {
            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            let reader = BufReader::new(stdin.lock());
            let mut out = stdout.lock();
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim_start_matches('\u{FEFF}');
                let Ok(req) = serde_json::from_str::<MenuRequest>(trimmed) else {
                    let _ = writeln!(out, "!json");
                    let _ = out.flush();
                    continue;
                };
                let (tx, rx) = std::sync::mpsc::channel::<String>();
                let payload = Box::into_raw(Box::new((req, parent, tx)));
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut c_void)),
                    WM_APP_SHOW_MENU,
                    WPARAM(0),
                    LPARAM(payload as isize),
                );
                let reply = rx.recv().unwrap_or_default();
                let _ = writeln!(out, "{reply}");
                let _ = out.flush();
            }
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut c_void)),
                0x0010,
                WPARAM(0),
                LPARAM(0),
            );
            PostQuitMessage(0);
        });

        let mut msg = MSG::default();
        while windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DestroyWindow(hwnd);
        MENU_STATE = None;
        CoUninitialize();
    }
}

fn show_context_menu(hwnd: HWND, r: &MenuRequest, parent: u32) -> String {
    let mut pidls: Vec<*mut ITEMIDLIST> = Vec::new();
    let mut hmenu = HMENU::default();
    let result = (|| -> windows_core::Result<String> {
        for key in &r.keys {
            let w = wide(key);
            let mut pidl = std::ptr::null_mut();
            // SAFETY: `w` terminé par NUL.
            if unsafe { SHParseDisplayName(PCWSTR(w.as_ptr()), None, &mut pidl, 0, None) }.is_ok()
                && !pidl.is_null()
            {
                pidls.push(pidl);
            }
        }
        if pidls.is_empty() {
            return Ok(String::new());
        }
        let const_pidls: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| *p as *const _).collect();
        // SAFETY: `const_pidls` contient des PIDLs valides pendant cet appel.
        let arr: IShellItemArray = unsafe { SHCreateShellItemArrayFromIDLists(&const_pidls)? };
        // SAFETY: BindToHandler UIObject -> IContextMenu.
        let cm: IContextMenu = unsafe { arr.BindToHandler(None, &BHID_SFUIObject)? };
        let cm2 = cm.cast::<IContextMenu2>().ok();
        let cm3 = cm.cast::<IContextMenu3>().ok();

        // SAFETY: création du menu popup.
        hmenu = unsafe { CreatePopupMenu()? };
        let flags = CMF_CANRENAME | if r.extended { CMF_EXTENDEDVERBS } else { 0 };
        // SAFETY: hmenu valide, cm valide.
        unsafe { cm.QueryContextMenu(hmenu, 0, 1, 0x7FFF, flags).ok()? };
        if !r.extra.is_empty() {
            // SAFETY: ajout d'un séparateur puis des entrées extra.
            unsafe {
                let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                for (i, label) in r.extra.iter().enumerate() {
                    let lw = wide(label);
                    let _ = AppendMenuW(hmenu, MF_STRING, 0x8000 + i, PCWSTR(lw.as_ptr()));
                }
            }
        }
        // SAFETY: écriture sur le thread UI de `--shell-host`.
        unsafe {
            if let Some(ref mut state) = *std::ptr::addr_of_mut!(MENU_STATE) {
                state.cm2 = cm2;
                state.cm3 = cm3;
            }
            let before = GetForegroundWindow();
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenuEx(
                hmenu,
                (TPM_RETURNCMD | TPM_RIGHTBUTTON).0,
                r.x,
                r.y,
                hwnd,
                None,
            );
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let back = || {
                let _ = AllowSetForegroundWindow(parent);
                if GetForegroundWindow() == hwnd {
                    let _ = SetForegroundWindow(before);
                }
            };
            let id = cmd.0 as usize;
            if id == 0 {
                back();
                return Ok(String::new());
            }
            if id >= 0x8000 {
                back();
                return Ok(format!("extra{}", id - 0x8000));
            }
            let mut verb_buf = [0u16; 128];
            let hr = cm.GetCommandString(
                id - 1,
                GCS_VERBW,
                None,
                windows::core::PSTR(verb_buf.as_mut_ptr() as *mut u8),
                128,
            );
            let verb = if hr.is_ok() {
                let end = verb_buf
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(verb_buf.len());
                String::from_utf16_lossy(&verb_buf[..end]).to_lowercase()
            } else {
                String::new()
            };
            if verb == "rename" || verb == "delete" {
                back();
                return Ok(verb);
            }
            let mut info = CMINVOKECOMMANDINFOEX {
                cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                fMask: CMIC_MASK_UNICODE | CMIC_MASK_PTINVOKE,
                hwnd,
                lpVerb: PCSTR((id - 1) as *const u8),
                lpVerbW: PCWSTR((id - 1) as *const u16),
                nShow: 1,
                ptInvoke: POINT { x: r.x, y: r.y },
                ..Default::default()
            };
            let _ = cm.InvokeCommand(&mut info as *mut _ as *mut _);
            if verb == "copy" || verb == "cut" {
                let _ = OleFlushClipboard();
            }
            Ok(String::new())
        }
    })();

    // SAFETY: nettoyage garanti.
    unsafe {
        if let Some(ref mut state) = *std::ptr::addr_of_mut!(MENU_STATE) {
            state.cm2 = None;
            state.cm3 = None;
        }
        if !hmenu.is_invalid() && !hmenu.0.is_null() {
            let _ = DestroyMenu(hmenu);
        }
        for p in pidls {
            CoTaskMemFree(Some(p as *const c_void));
        }
    }
    match result {
        Ok(s) => s,
        Err(e) => format!("!{}", e.message()),
    }
}

// ---- Ouverture sécurisée par PIDL ----

pub fn open_by_pidl(key: &str) -> Result<(), String> {
    let w = wide(key);
    let mut pidl = std::ptr::null_mut();
    // SAFETY: `w` terminé par NUL.
    unsafe { SHParseDisplayName(PCWSTR(w.as_ptr()), None, &mut pidl, 0, None) }
        .map_err(|e| e.message())?;
    let dir_w = Path::new(key)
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
    // SAFETY: `info` valide avec PIDL vivant.
    let res = unsafe { ShellExecuteExW(&mut info) };
    // SAFETY: libération du PIDL alloué par SHParseDisplayName.
    unsafe {
        if !info.hProcess.is_invalid() && !info.hProcess.0.is_null() {
            let _ = CloseHandle(info.hProcess);
        }
        CoTaskMemFree(Some(pidl as *const c_void));
    }
    res.map_err(|e| e.message())
}

// ---- IFileOperationProgressSink ----

#[implement(IFileOperationProgressSink)]
struct TestSink {
    done: Arc<Mutex<Vec<String>>>,
}

impl IFileOperationProgressSink_Impl for TestSink_Impl {
    fn StartOperations(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _hr: windows_core::HRESULT) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
        hr: windows_core::HRESULT,
        _made: windows_core::Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        if hr.is_ok() {
            self.done.lock().unwrap().push("rename".into());
        }
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
        _dest: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
        _dest: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
        hr: windows_core::HRESULT,
        _made: windows_core::Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        if hr.is_ok() {
            self.done.lock().unwrap().push("move".into());
        }
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
        _dest: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
        _dest: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
        hr: windows_core::HRESULT,
        _made: windows_core::Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        if hr.is_ok() {
            self.done.lock().unwrap().push("copy".into());
        }
        Ok(())
    }
    fn PreDeleteItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _f: u32,
        _psi: windows_core::Ref<'_, IShellItem>,
        hr: windows_core::HRESULT,
        _made: windows_core::Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        if hr.is_ok() {
            self.done.lock().unwrap().push("delete".into());
        }
        Ok(())
    }
    fn PreNewItem(
        &self,
        _f: u32,
        _dest: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _f: u32,
        _dest: windows_core::Ref<'_, IShellItem>,
        _n: &PCWSTR,
        _t: &PCWSTR,
        _a: u32,
        _hr: windows_core::HRESULT,
        _made: windows_core::Ref<'_, IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _total: u32, _done: u32) -> windows_core::Result<()> {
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

fn shell_item(path: &str) -> windows_core::Result<IShellItem> {
    let w = wide(path);
    // SAFETY: `w` terminé par NUL, COM initialisé.
    unsafe { SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None) }
}

fn file_op_test(base: &Path) -> Result<String, String> {
    let src = base.join("op_src.txt");
    let dst_dir = base.join("op_dst");
    fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;
    fs::write(&src, b"hello enclave").map_err(|e| e.to_string())?;
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink: IFileOperationProgressSink = TestSink {
        done: events.clone(),
    }
    .into();

    // SAFETY: COM STA actif.
    unsafe {
        let op: IFileOperation =
            CoCreateInstance(&FileOperation, None, CLSCTX_ALL).map_err(|e| e.message())?;
        op.SetOperationFlags(
            windows::Win32::UI::Shell::FOF_SILENT
                | windows::Win32::UI::Shell::FOF_NOCONFIRMATION
                | windows::Win32::UI::Shell::FOF_NOERRORUI
                | windows::Win32::UI::Shell::FOF_ALLOWUNDO,
        )
        .map_err(|e| e.message())?;
        let cookie = op.Advise(&sink).map_err(|e| e.message())?;
        let src_item = shell_item(&src.to_string_lossy()).map_err(|e| e.message())?;
        let dst_item = shell_item(&dst_dir.to_string_lossy()).map_err(|e| e.message())?;
        let _ = op.CopyItem(&src_item, &dst_item, PCWSTR::null(), None);
        let _ = op.PerformOperations();
        let _ = op.Unadvise(cookie);
    }
    let copied = dst_dir.join("op_src.txt");
    if !copied.exists() {
        return Err("copy non effectuée".into());
    }
    let got = events.lock().unwrap().join(",");
    Ok(format!("ok({got})"))
}

// ---- FSCTL_REQUEST_OPLOCK ----

fn oplock_test(base: &Path) -> Result<String, String> {
    let parent = base.join("oplock_parent");
    let child = parent.join("child");
    let parent2 = base.join("oplock_parent_renamed");
    let _ = fs::remove_dir_all(&parent);
    let _ = fs::remove_dir_all(&parent2);
    fs::create_dir_all(&child).map_err(|e| e.to_string())?;

    let cw = wide(&child.to_string_lossy());
    // SAFETY: ouverture dossier pour surveillance + oplock.
    unsafe {
        let h_watch = CreateFileW(
            PCWSTR(cw.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            None,
        )
        .map_err(|e| e.message())?;
        let h_oplock = CreateFileW(
            PCWSTR(cw.as_ptr()),
            READ_CONTROL.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            None,
        )
        .map_err(|e| e.message())?;

        let ev_op = CreateEventW(None, true, false, PCWSTR::null()).map_err(|e| e.message())?;
        let mut ov_op = OVERLAPPED {
            hEvent: ev_op,
            ..Default::default()
        };
        #[repr(C)]
        struct OplockIn {
            version: u16,
            size: u16,
            level: u32,
            flags: u32,
        }
        #[repr(C)]
        struct OplockOut {
            version: u16,
            size: u16,
            level: u32,
            flags: u32,
            reserved: [u32; 4],
        }
        let input = OplockIn {
            version: 1,
            size: 12,
            level: OPLOCK_LEVEL_CACHE_READ | OPLOCK_LEVEL_CACHE_HANDLE,
            flags: 1,
        };
        let mut output = OplockOut {
            version: 0,
            size: 0,
            level: 0,
            flags: 0,
            reserved: [0; 4],
        };
        let mut bytes: u32 = 0;
        let ok = DeviceIoControl(
            h_oplock,
            FSCTL_REQUEST_OPLOCK,
            Some(&input as *const _ as *const c_void),
            12,
            Some(&mut output as *mut _ as *mut c_void),
            24,
            Some(&mut bytes),
            Some(&mut ov_op),
        );
        let pending = ok.is_err()
            && std::io::Error::last_os_error().raw_os_error() == Some(ERROR_IO_PENDING.0 as i32);

        let watch_raw = h_watch.0 as isize;
        let oplock_raw = h_oplock.0 as isize;
        let ev_raw = ev_op.0 as isize;
        let ov_addr = &ov_op as *const OVERLAPPED as usize;
        let mut watch_buf = vec![0u8; 4096];
        let mut ov_w = OVERLAPPED::default();
        let _ = ReadDirectoryChangesW(
            h_watch,
            watch_buf.as_mut_ptr() as *mut c_void,
            watch_buf.len() as u32,
            false,
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME,
            None,
            Some(&mut ov_w),
            None,
        );

        let breaker = thread::spawn(move || {
            if pending {
                let wr = WaitForSingleObject(HANDLE(ev_raw as *mut c_void), 3000);
                if wr == WAIT_OBJECT_0 {
                    let mut got = 0u32;
                    let _ = GetOverlappedResult(
                        HANDLE(oplock_raw as *mut c_void),
                        ov_addr as *const OVERLAPPED,
                        &mut got,
                        false,
                    );
                }
            }
            let _ = CloseHandle(HANDLE(watch_raw as *mut c_void));
            let _ = CloseHandle(HANDLE(oplock_raw as *mut c_void));
            let _ = CloseHandle(HANDLE(ev_raw as *mut c_void));
        });

        let rename_res = fs::rename(&parent, &parent2);
        let _ = breaker.join();
        match rename_res {
            Ok(()) => {
                let _ = fs::remove_dir_all(&parent2);
                Ok("ok(parent_renamed)".into())
            }
            Err(e) => Err(format!("rename failed: {e}")),
        }
    }
}

// ---- FileId ----

pub fn file_id_of(path: &str) -> Option<String> {
    if path.len() < 3 || path.as_bytes()[1] != b':' || path.as_bytes()[2] != b'\\' {
        return None;
    }
    let full = wide(&format!(r"\\?\{path}"));
    // SAFETY: ouverture metadata uniquement (Quiet = sans suivre reparse ni télécharger).
    unsafe {
        let h = CreateFileW(
            PCWSTR(full.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(QUIET_OPEN_FLAGS),
            None,
        )
        .ok()?;
        let id = read_file_id(h);
        let _ = CloseHandle(h);
        id
    }
}

fn read_file_id(h: HANDLE) -> Option<String> {
    let mut flags: u32 = 0;
    // SAFETY: lecture flags volume et FILE_ID_INFO (24 octets).
    unsafe {
        GetVolumeInformationByHandleW(h, None, None, None, Some(&mut flags), None).ok()?;
        if (flags & FILE_SUPPORTS_OPEN_BY_FILE_ID) == 0 {
            return None;
        }
        let mut info = FILE_ID_INFO::default();
        GetFileInformationByHandleEx(
            h,
            FileIdInfo,
            &mut info as *mut _ as *mut c_void,
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
        .ok()?;
        let mut bytes = [0u8; 24];
        bytes[..8].copy_from_slice(&info.VolumeSerialNumber.to_le_bytes());
        bytes[8..24].copy_from_slice(&info.FileId.Identifier);
        let mut hex = String::with_capacity(48);
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{b:02X}");
        }
        Some(hex)
    }
}

pub fn file_id_find(id: &str, was: &str) -> Option<String> {
    if id.len() != 48 || was.len() < 3 || was.as_bytes()[1] != b':' || was.as_bytes()[2] != b'\\' {
        return None;
    }
    let mut bytes = [0u8; 24];
    for i in 0..24 {
        bytes[i] = u8::from_str_radix(&id[i * 2..i * 2 + 2], 16).ok()?;
    }
    let root = &was[..3];
    let vol_w = wide(&format!(r"\\?\{root}"));
    // SAFETY: ouverture volume et OpenFileById.
    unsafe {
        let vol = CreateFileW(
            PCWSTR(vol_w.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(QUIET_OPEN_FLAGS),
            None,
        )
        .ok()?;
        let vol_id = read_file_id(vol);
        if vol_id.as_deref().is_none_or(|v| &v[..16] != &id[..16]) {
            let _ = CloseHandle(vol);
            return None;
        }
        let mut file_id = [0u8; 16];
        file_id.copy_from_slice(&bytes[8..24]);
        let desc = FILE_ID_DESCRIPTOR {
            dwSize: std::mem::size_of::<FILE_ID_DESCRIPTOR>() as u32,
            Type: windows::Win32::Storage::FileSystem::ExtendedFileIdType,
            Anonymous: FILE_ID_DESCRIPTOR_0 {
                ExtendedFileId: windows::Win32::Storage::FileSystem::FILE_ID_128 {
                    Identifier: file_id,
                },
            },
        };
        let h = OpenFileById(
            vol,
            &desc,
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(QUIET_OPEN_FLAGS),
        );
        let _ = CloseHandle(vol);
        let h = h.ok()?;
        let mut buf = vec![0u16; 32768];
        let n = GetFinalPathNameByHandleW(h, &mut buf, VOLUME_NAME_DOS);
        let _ = CloseHandle(h);
        if n == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..(n as usize).min(buf.len())]);
        let prefix = format!(r"\\?\{root}");
        if path.len() > 7
            && path[..prefix.len()].eq_ignore_ascii_case(&prefix)
            && !path[7..].starts_with('$')
        {
            Some(path[4..].to_string())
        } else {
            None
        }
    }
}

fn file_id_test(base: &Path) -> Result<String, String> {
    let a = base.join("fid_a.txt");
    let b = base.join("fid_b.txt");
    fs::write(&a, b"fid").map_err(|e| e.to_string())?;
    let id = file_id_of(&a.to_string_lossy()).ok_or("id None")?;
    fs::rename(&a, &b).map_err(|e| e.to_string())?;
    let found = file_id_find(&id, &b.to_string_lossy()).ok_or("find after rename None")?;
    let ok_rename = found.eq_ignore_ascii_case(&b.to_string_lossy());
    fs::remove_file(&b).map_err(|e| e.to_string())?;
    let after_del = file_id_find(&id, &b.to_string_lossy());
    if ok_rename && after_del.is_none() {
        Ok("ok".into())
    } else {
        Err(format!("rename={ok_rename} after_del={after_del:?}"))
    }
}

// ---- IconLoader STA LRU ----

pub fn test_icon_loader_lru(paths: &[String]) -> (usize, u128) {
    let t0 = Instant::now();
    let cache: Arc<Mutex<HashMap<(String, i32), bool>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut handles = Vec::new();
    for path in paths.iter().cloned() {
        let cache = cache.clone();
        handles.push(thread::spawn(move || {
            // SAFETY: thread STA dédié pour IShellItemImageFactory.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let ok = (|| -> bool {
                    let Ok(item) = shell_item(&path) else {
                        return false;
                    };
                    let Ok(factory) = item.cast::<IShellItemImageFactory>() else {
                        return false;
                    };
                    let mut tries = 0;
                    loop {
                        match factory.GetImage(SIZE { cx: 40, cy: 40 }, SIIGBF_RESIZETOFIT) {
                            Ok(hbm) => {
                                let _ = DeleteObject(hbm.into());
                                return true;
                            }
                            Err(e) if e.code().0 == 0x8000_000Au32 as i32 && tries < 10 => {
                                tries += 1;
                                thread::sleep(Duration::from_millis(50 * tries));
                            }
                            Err(_) => {
                                if let Ok(hbm) =
                                    factory.GetImage(SIZE { cx: 40, cy: 40 }, SIIGBF_ICONONLY)
                                {
                                    let _ = DeleteObject(hbm.into());
                                    return true;
                                }
                                return false;
                            }
                        }
                    }
                })();
                cache.lock().unwrap().insert((path, 40), ok);
                CoUninitialize();
            }
        }));
    }
    let mut done = 0;
    for h in handles {
        let _ = h.join();
    }
    for v in cache.lock().unwrap().values() {
        if *v {
            done += 1;
        }
    }
    (done, t0.elapsed().as_millis())
}

// ---- Entrée PoC 2 ----

pub fn run_poc2(_out: &Path) -> String {
    // SAFETY: init COM STA sur le thread principal du PoC 2.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let base = PathBuf::from(r"C:\poc");
    let _ = fs::create_dir_all(&base);

    let file_op = file_op_test(&base).unwrap_or_else(|e| format!("ERR:{e}"));
    let oplock = oplock_test(&base).unwrap_or_else(|e| format!("ERR:{e}"));
    let file_id = file_id_test(&base).unwrap_or_else(|e| format!("ERR:{e}"));

    // Ouverture sécurisée PIDL d'un dossier `Factures` avec `Factures.exe` caché posé à côté.
    let factures = base.join("Factures");
    let _ = fs::create_dir_all(&factures);
    let pidl_res = open_by_pidl(&factures.to_string_lossy())
        .map(|()| "ok".to_string())
        .unwrap_or_else(|e| format!("ERR:{e}"));

    // Masquer icônes natives + lancer --watchdog qui attend la mort de ce processus.
    let cfg_dir = base.join("cfg");
    let _ = fs::create_dir_all(&cfg_dir);
    let marker = cfg_dir.join("icones-masquees");
    let _ = fs::write(&marker, "");
    let hidden_ok = set_native_icons(false, 20);
    let exe = std::env::current_exe().unwrap_or_default();
    let wd_pid = Command::new(&exe)
        .args([
            "--watchdog",
            &std::process::id().to_string(),
            &cfg_dir.to_string_lossy(),
        ])
        .spawn()
        .map(|c| c.id())
        .unwrap_or(0);

    // SAFETY: symétrique à CoInitializeEx.
    unsafe {
        CoUninitialize();
    }
    let report = format!(
        "{{\"file_op\":\"{file_op}\",\"oplock\":\"{oplock}\",\"file_id\":\"{file_id}\",\"pidl_open\":\"{pidl_res}\",\"icons_hidden\":{hidden_ok},\"watchdog_pid\":{wd_pid}}}"
    );
    // Garder ce processus en vie le temps que le script VM lise la RAM de --watchdog et le tue.
    let _ = fs::write(_out, &report);
    thread::sleep(Duration::from_secs(30));
    report
}

pub fn run_poc2_menu(target: &str) -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    let t0 = Instant::now();
    let Ok(mut child) = Command::new(&exe)
        .args(["--shell-host", &std::process::id().to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    else {
        return "{\"error\":\"spawn\"}".into();
    };
    let child_pid = child.id();
    let req = serde_json::json!({
        "X": 300,
        "Y": 300,
        "Extended": false,
        "Keys": [target],
        "Extra": ["Pourquoi est-ce ici ?"]
    });
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{req}");
        let _ = stdin.flush();
    }
    let spawn_ms = t0.elapsed().as_millis();
    format!("{{\"shell_host_pid\":{child_pid},\"spawn_ms\":{spawn_ms}}}")
}

// Helper utilisé par PoC 1 pour charger un fond d'écran et vérifier les exports.
#[allow(dead_code)]
pub fn _unused_guid(_g: GUID) {}
