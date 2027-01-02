//! Hôte des menus contextuels Shell hors processus (`--shell-host <pid>`),
//! supportant `IContextMenu2` + `IContextMenu3::HandleMenuMsg2`.

use std::cell::RefCell;
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Ole::OleFlushClipboard;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_SFUIObject, CMF_CANRENAME, CMF_EXTENDEDVERBS, CMIC_MASK_PTINVOKE, CMINVOKECOMMANDINFOEX,
    GCS_VERBW, IContextMenu, IContextMenu2, IContextMenu3, IShellItemArray,
    SHCreateShellItemArrayFromIDLists, SHParseDisplayName,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetForegroundWindow, GetMessageW, HMENU,
    MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage,
    WM_CLOSE, WM_DRAWITEM, WM_INITMENUPOPUP, WM_MEASUREITEM, WM_MENUCHAR, WM_NULL, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{Interface, PCSTR, PCWSTR, PSTR};

use crate::native::wide;

const CMIC_MASK_UNICODE: u32 = 0x0000_4000;
const WM_APP_SHOW_MENU: u32 = 0x8000 + 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MenuRequest {
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub extended: bool,
    pub keys: Vec<String>,
    #[serde(default)]
    pub extra: Vec<String>,
}

/// Côté application : démarre `--shell-host` au premier besoin et l'arrête après 2 min d'inactivité.
pub struct MenuClient {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
    last_used: Instant,
    busy: bool,
}

impl Default for MenuClient {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuClient {
    pub fn new() -> Self {
        Self {
            child: None,
            stdin: None,
            stdout: None,
            last_used: Instant::now(),
            busy: false,
        }
    }

    pub fn host_id(&mut self) -> Option<u32> {
        let alive = self
            .child
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if alive {
            self.child.as_ref().map(Child::id)
        } else {
            None
        }
    }

    /// Arrête l'hôte s'il est inactif depuis plus de 2 minutes.
    pub fn reap_if_idle(&mut self) {
        if !self.busy
            && self.child.is_some()
            && self.last_used.elapsed() >= Duration::from_secs(120)
        {
            self.stop();
        }
    }

    pub fn show(&mut self, req: &MenuRequest) -> Option<String> {
        if self.busy {
            return Some(String::new());
        }
        self.busy = true;
        self.last_used = Instant::now();
        let res = self.show_inner(req);
        self.busy = false;
        self.last_used = Instant::now();
        res
    }

    fn show_inner(&mut self, req: &MenuRequest) -> Option<String> {
        let need_spawn = self
            .child
            .as_mut()
            .is_none_or(|c| !matches!(c.try_wait(), Ok(None)));
        if need_spawn {
            self.stop();
            let exe = std::env::current_exe().ok()?;
            let mut c = Command::new(exe)
                .args(["--shell-host", &std::process::id().to_string()])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .ok()?;
            self.stdin = c.stdin.take();
            self.stdout = c.stdout.take().map(BufReader::new);
            self.child = Some(c);
        }
        if let Some(ref c) = self.child {
            // SAFETY: autorise le processus hôte à prendre le premier plan pour son menu.
            unsafe {
                let _ = AllowSetForegroundWindow(c.id());
            }
        }
        let line = serde_json::to_string(req).ok()?;
        let stdin = self.stdin.as_mut()?;
        if writeln!(stdin, "{line}").is_err() || stdin.flush().is_err() {
            self.stop();
            return None;
        }
        let stdout = self.stdout.as_mut()?;
        let mut reply = String::new();
        match stdout.read_line(&mut reply) {
            Ok(0) | Err(_) => {
                self.stop();
                None
            }
            Ok(_) => Some(reply.trim_end_matches(['\r', '\n']).to_string()),
        }
    }

    pub fn stop(&mut self) {
        self.stdin.take();
        self.stdout.take();
        self.child.take();
    }
}

impl Drop for MenuClient {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---- Processus hôte `--shell-host <parent_pid>` ----

struct HostState {
    cm2: Option<IContextMenu2>,
    cm3: Option<IContextMenu3>,
}

thread_local! {
    static HOST_STATE: RefCell<HostState> = const {
        RefCell::new(HostState {
            cm2: None,
            cm3: None,
        })
    };
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(
        msg,
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR
    ) {
        let handled = HOST_STATE.with(|cell| {
            let st = cell.borrow();
            if let Some(ref cm3) = st.cm3 {
                let mut res = LRESULT(0);
                // SAFETY: `cm3` vivant pendant TrackPopupMenuEx.
                if unsafe { cm3.HandleMenuMsg2(msg, wparam, lparam, Some(&mut res)) }.is_ok() {
                    return Some(if msg == WM_INITMENUPOPUP {
                        LRESULT(0)
                    } else {
                        res
                    });
                }
            }
            if let Some(ref cm2) = st.cm2 {
                // SAFETY: `cm2` vivant pendant TrackPopupMenuEx.
                if unsafe { cm2.HandleMenuMsg(msg, wparam, lparam) }.is_ok()
                    && msg != WM_INITMENUPOPUP
                {
                    return Some(LRESULT(1));
                }
            }
            None
        });
        if let Some(res) = handled {
            return res;
        }
    }
    if msg == WM_APP_SHOW_MENU {
        // SAFETY: `lparam` alloué par le thread lecteur stdin et libéré ici.
        let payload =
            unsafe { Box::from_raw(lparam.0 as *mut (MenuRequest, u32, mpsc::Sender<String>)) };
        let (req, parent, tx) = *payload;
        let out = show_popup(hwnd, &req, parent);
        let _ = tx.send(out);
        return LRESULT(0);
    }
    if msg == WM_CLOSE {
        // SAFETY: arrêt propre de la boucle UI de l'hôte.
        unsafe {
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    // SAFETY: procédure par défaut Win32.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub struct MenuHost;

impl MenuHost {
    pub fn run(parent: u32) -> i32 {
        // SAFETY: init COM STA, création fenêtre outil invisible et boucle Win32.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let cls = wide("Enclave.MenuHost");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(host_wnd_proc),
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let title = wide("Enclave.Menu");
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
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
                    let (tx, rx) = mpsc::channel::<String>();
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
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            });

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = DestroyWindow(hwnd);
            CoUninitialize();
        }
        0
    }
}

fn show_popup(hwnd: HWND, r: &MenuRequest, parent: u32) -> String {
    let mut pidls: Vec<*mut ITEMIDLIST> = Vec::new();
    let mut hmenu = HMENU::default();

    let result = (|| -> windows_core::Result<String> {
        for k in &r.keys {
            let kw = wide(k);
            let mut pidl = std::ptr::null_mut();
            // SAFETY: `kw` terminée par NUL.
            if unsafe { SHParseDisplayName(PCWSTR(kw.as_ptr()), None, &mut pidl, 0, None) }.is_ok()
                && !pidl.is_null()
            {
                pidls.push(pidl);
            }
        }
        if pidls.is_empty() {
            return Ok(String::new());
        }
        let const_pidls: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| *p as *const _).collect();
        // SAFETY: `const_pidls` valides pendant cet appel.
        let arr: IShellItemArray = unsafe { SHCreateShellItemArrayFromIDLists(&const_pidls)? };
        let cm: IContextMenu = unsafe { arr.BindToHandler(None, &BHID_SFUIObject)? };
        let cm2 = cm.cast::<IContextMenu2>().ok();
        let cm3 = cm.cast::<IContextMenu3>().ok();

        // SAFETY: création et remplissage du menu popup Shell.
        hmenu = unsafe { CreatePopupMenu()? };
        let flags = CMF_CANRENAME | if r.extended { CMF_EXTENDEDVERBS } else { 0 };
        unsafe { cm.QueryContextMenu(hmenu, 0, 1, 0x7FFF, flags).ok()? };
        if !r.extra.is_empty() {
            unsafe {
                let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                for (n, label) in r.extra.iter().enumerate() {
                    let lw = wide(label);
                    let _ = AppendMenuW(hmenu, MF_STRING, 0x8000 + n, PCWSTR(lw.as_ptr()));
                }
            }
        }
        HOST_STATE.with(|cell| {
            let mut st = cell.borrow_mut();
            st.cm2 = cm2;
            st.cm3 = cm3;
        });
        // SAFETY: affichage menu contextuel, restauration du focus et invocation éventuelle.
        unsafe {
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
            let verb = if cm
                .GetCommandString(
                    id - 1,
                    GCS_VERBW,
                    None,
                    PSTR(verb_buf.as_mut_ptr() as *mut u8),
                    128,
                )
                .is_ok()
            {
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

    HOST_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        st.cm2 = None;
        st.cm3 = None;
    });
    // SAFETY: nettoyage HMENU et PIDLs.
    unsafe {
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
