//! Fenêtre du bureau Windows, ancrage (`SWP_NOOWNERZORDER`), `FrontApp`, bureaux virtuels,
//! souris bureau nu (`RawInput` 100 ms sans hook), `RegisterHotKey` et voile Peek.

use std::collections::BTreeSet;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

use enclave_core::{BoxRect, Shortcut};
use uuid::Uuid;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, IServiceProvider};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetDoubleClickTime, HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices,
};
use windows::Win32::UI::Shell::{
    FWF_NOICONS, IFolderView2, IShellBrowser, IShellWindows, SID_STopLevelBrowser, SWC_DESKTOP,
    SWFO_NEEDDISPATCH, ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, EnumChildWindows, EnumWindows, GA_ROOT, GW_OWNER, GWL_EXSTYLE,
    GetForegroundWindow, GetSystemMetrics, GetWindow, GetWindowLongPtrW, HWND_BOTTOM, HWND_MESSAGE,
    HWND_NOTOPMOST, HWND_TOPMOST, IsWindow, IsWindowVisible, LWA_ALPHA, SET_WINDOW_POS_FLAGS,
    SM_CXDOUBLECLK, SM_CXVIRTUALSCREEN, SM_CYDOUBLECLK, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetLayeredWindowAttributes, SetTimer, SetWindowPos, WINDOW_STYLE, WM_HOTKEY, WM_INPUT,
    WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::{BOOL, Interface, PCWSTR};

use crate::native::{ORDER_FLAGS, above, class_name, cursor_pos, pid_of, program_name, wide};

pub struct Desktop;

impl Desktop {
    pub fn def_view() -> HWND {
        struct Ctx {
            found: HWND,
        }
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            // SAFETY: `l` pointe vers `Ctx` vivant pendant l'énumération synchrone.
            let ctx = unsafe { &mut *(l.0 as *mut Ctx) };
            let cls = class_name(h);
            if cls == "Progman" || cls == "WorkerW" {
                let d = find_child_class(h, "SHELLDLL_DefView");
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
        // SAFETY: EnumWindows synchrone.
        unsafe {
            let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
        }
        ctx.found
    }

    pub fn host() -> HWND {
        let d = Self::def_view();
        if d.is_invalid() || d.0.is_null() {
            HWND::default()
        } else {
            // SAFETY: `d` est valide.
            unsafe { GetAncestor(d, GA_ROOT) }
        }
    }

    pub fn icons_shown() -> bool {
        let d = Self::def_view();
        if d.is_invalid() || d.0.is_null() {
            return false;
        }
        let lv = find_child_class(d, "SysListView32");
        if lv.is_invalid() || lv.0.is_null() {
            return false;
        }
        // SAFETY: `lv` est valide.
        unsafe { IsWindowVisible(lv).as_bool() }
    }

    pub fn view() -> windows_core::Result<IFolderView2> {
        // SAFETY: COM STA initialisé sur le thread appelant.
        unsafe {
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let loc = VARIANT::from(0i32);
            let empty = VARIANT::default();
            let mut hwnd_out = 0i32;
            let disp = windows.FindWindowSW(
                &loc,
                &empty,
                SWC_DESKTOP,
                &mut hwnd_out,
                SWFO_NEEDDISPATCH,
            )?;
            let sp: IServiceProvider = disp.cast()?;
            let browser: IShellBrowser = sp.QueryService(&SID_STopLevelBrowser)?;
            let view = browser.QueryActiveShellView()?;
            view.cast()
        }
    }

    pub fn set_icons(show: bool, tries: usize) -> bool {
        let flag = FWF_NOICONS.0 as u32;
        for _ in 0..tries {
            if let Ok(view) = Self::view() {
                // SAFETY: `view` valide sur thread STA.
                if unsafe { view.SetCurrentFolderFlags(flag, if show { 0 } else { flag }) }.is_ok()
                {
                    for _ in 0..40 {
                        if Self::icons_shown() == show {
                            return true;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        false
    }
}

use windows::Win32::UI::WindowsAndMessaging::GetAncestor;

fn find_child_class(parent: HWND, target: &str) -> HWND {
    struct Ctx<'a> {
        target: &'a str,
        found: HWND,
    }
    unsafe extern "system" fn cb(k: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` pointe vers `Ctx` vivant pendant l'énumération synchrone.
        let ctx = unsafe { &mut *(l.0 as *mut Ctx<'_>) };
        if class_name(k) == ctx.target {
            ctx.found = k;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        target,
        found: HWND::default(),
    };
    // SAFETY: EnumChildWindows synchrone.
    unsafe {
        let _ = EnumChildWindows(Some(parent), Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

// ---- Anchor : garde les zones au niveau du bureau (bas de pile, relevées pour Win+D / Peek) ----

type PidCallbackSlot = Arc<Mutex<Option<Box<dyn FnMut(u32) + Send>>>>;
type UnitCallbackSlot = Arc<Mutex<Option<Box<dyn FnMut() + Send>>>>;
type HotkeyCbSlot = Mutex<Option<Box<dyn FnMut() + Send>>>;

struct AnchorInner {
    zones_fn: Arc<dyn Fn() -> Vec<HWND> + Send + Sync>,
    on_foreground: PidCallbackSlot,
    on_host_changed: UnitCallbackSlot,
    witness: isize,
    host: isize,
    reorder_hook: isize,
    shown: bool,
    peeking: bool,
}

static ANCHOR_STATE: OnceLock<Mutex<Option<AnchorInner>>> = OnceLock::new();

fn anchor_slot() -> &'static Mutex<Option<AnchorInner>> {
    ANCHOR_STATE.get_or_init(|| Mutex::new(None))
}

unsafe extern "system" fn anchor_winevent(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    Anchor::check();
}

pub struct Anchor {
    fg_hook: HWINEVENTHOOK,
}

impl Anchor {
    pub fn new(zones_fn: Arc<dyn Fn() -> Vec<HWND> + Send + Sync>) -> Self {
        let cls = ensure_msg_class("Enclave.TemoinClass");
        let title = wide("Enclave.Temoin");
        // SAFETY: création fenêtre témoin invisible en bas de pile.
        let witness = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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
            .unwrap_or_default()
        };
        // SAFETY: témoin maintenu en bas de pile.
        unsafe {
            let _ = SetWindowPos(witness, Some(HWND_BOTTOM), 0, 0, 0, 0, ORDER_FLAGS);
        }
        let host = Desktop::host();
        let reorder_hook = Self::hook_reorder(host);
        *anchor_slot().lock().unwrap() = Some(AnchorInner {
            zones_fn,
            on_foreground: Arc::new(Mutex::new(None)),
            on_host_changed: Arc::new(Mutex::new(None)),
            witness: witness.0 as isize,
            host: host.0 as isize,
            reorder_hook: reorder_hook.0 as isize,
            shown: false,
            peeking: false,
        });
        // SAFETY: EVENT_SYSTEM_FOREGROUND = 3, WINEVENT_OUTOFCONTEXT = 0.
        let fg_hook = unsafe { SetWinEventHook(3, 3, None, Some(anchor_winevent), 0, 0, 0) };
        Self { fg_hook }
    }

    pub fn set_callbacks(
        &self,
        on_fg: Box<dyn FnMut(u32) + Send>,
        on_host: Box<dyn FnMut() + Send>,
    ) {
        if let Some(ref mut inner) = *anchor_slot().lock().unwrap() {
            *inner.on_foreground.lock().unwrap() = Some(on_fg);
            *inner.on_host_changed.lock().unwrap() = Some(on_host);
        }
    }

    pub fn raised() -> bool {
        anchor_slot()
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|i| i.shown || i.peeking)
    }

    pub fn set_peeking(peeking: bool) {
        if let Some(ref mut inner) = *anchor_slot().lock().unwrap() {
            inner.peeking = peeking;
        }
        Self::settle();
    }

    pub fn check() {
        let mut host_changed_cb = None;
        let mut fg_cb = None;
        let mut fg_pid = 0u32;
        let mut need_settle = false;
        {
            let mut guard = anchor_slot().lock().unwrap();
            let Some(ref mut inner) = *guard else {
                return;
            };
            let cur_host = HWND(inner.host as *mut c_void);
            let cur_witness = HWND(inner.witness as *mut c_void);
            // SAFETY: vérification validité fenêtre hôte du bureau.
            let host_valid = !cur_host.is_invalid()
                && !cur_host.0.is_null()
                && unsafe { IsWindow(Some(cur_host)).as_bool() };
            if !host_valid {
                if inner.reorder_hook != 0 {
                    // SAFETY: hook valide.
                    unsafe {
                        let _ = UnhookWinEvent(HWINEVENTHOOK(inner.reorder_hook as *mut c_void));
                    }
                    inner.reorder_hook = 0;
                }
                let new_host = Desktop::host();
                if new_host.is_invalid() || new_host.0.is_null() {
                    return;
                }
                inner.host = new_host.0 as isize;
                inner.reorder_hook = Self::hook_reorder(new_host).0 as isize;
                inner.shown = false;
                need_settle = true;
                host_changed_cb = Some(inner.on_host_changed.clone());
            }
            let up = above(HWND(inner.host as *mut c_void), cur_witness);
            if up != inner.shown {
                inner.shown = up;
                need_settle = true;
            }
            // SAFETY: lecture fenêtre au premier plan.
            let fg = unsafe { GetForegroundWindow() };
            if !fg.is_invalid() && !fg.0.is_null() {
                fg_pid = pid_of(fg);
                fg_cb = Some(inner.on_foreground.clone());
            }
        }
        if need_settle {
            Self::settle();
        }
        if let Some(cb) = host_changed_cb
            && let Some(ref mut f) = *cb.lock().unwrap()
        {
            f();
        }
        if let Some(cb) = fg_cb
            && let Some(ref mut f) = *cb.lock().unwrap()
        {
            f(fg_pid);
        }
    }

    /// Remet toutes les zones à leur niveau (`SWP_NOOWNERZORDER` obligatoire).
    pub fn settle() {
        let (raised, zones) = {
            let guard = anchor_slot().lock().unwrap();
            let Some(ref inner) = *guard else {
                return;
            };
            (inner.shown || inner.peeking, (inner.zones_fn)())
        };
        let iter: Box<dyn Iterator<Item = HWND>> = if raised {
            Box::new(zones.into_iter())
        } else {
            Box::new(zones.into_iter().rev())
        };
        for z in iter {
            // SAFETY: positionnement Z-order non bloquant avec SWP_NOOWNERZORDER.
            unsafe {
                if !raised {
                    let _ = SetWindowPos(z, Some(HWND_NOTOPMOST), 0, 0, 0, 0, ORDER_FLAGS);
                }
                let after = if raised { HWND_TOPMOST } else { HWND_BOTTOM };
                let _ = SetWindowPos(z, Some(after), 0, 0, 0, 0, ORDER_FLAGS);
            }
        }
    }

    fn hook_reorder(host: HWND) -> HWINEVENTHOOK {
        if host.is_invalid() || host.0.is_null() {
            return HWINEVENTHOOK::default();
        }
        let pid = pid_of(host);
        // SAFETY: EVENT_OBJECT_REORDER = 0x8004, WINEVENT_SKIPOWNPROCESS = 2.
        unsafe { SetWinEventHook(0x8004, 0x8004, None, Some(anchor_winevent), pid, 0, 2) }
    }
}

impl Drop for Anchor {
    fn drop(&mut self) {
        // SAFETY: libération hooks et fenêtre témoin.
        unsafe {
            if !self.fg_hook.0.is_null() {
                let _ = UnhookWinEvent(self.fg_hook);
            }
            if let Some(inner) = anchor_slot().lock().unwrap().take() {
                if inner.reorder_hook != 0 {
                    let _ = UnhookWinEvent(HWINEVENTHOOK(inner.reorder_hook as *mut c_void));
                }
                if inner.witness != 0 {
                    let _ = DestroyWindow(HWND(inner.witness as *mut c_void));
                }
            }
        }
    }
}

// ---- FrontApp : dernière application utilisée (hors bureau / barre / Enclave) ----

#[derive(Default)]
pub struct FrontApp {
    last_hwnd: isize,
    last_name: String,
}

impl FrontApp {
    pub fn name(&mut self) -> String {
        // SAFETY: lecture fenêtre au premier plan.
        let f = unsafe { GetForegroundWindow() };
        if !f.is_invalid() && !f.0.is_null() && f.0 as isize != self.last_hwnd && !Self::skip(f) {
            self.last_hwnd = f.0 as isize;
            self.last_name = program_name(f);
        }
        let h = HWND(self.last_hwnd as *mut c_void);
        // SAFETY: vérifie que la fenêtre existe encore et est visible.
        if self.last_hwnd != 0
            && unsafe { IsWindow(Some(h)).as_bool() && IsWindowVisible(h).as_bool() }
        {
            self.last_name.clone()
        } else {
            String::new()
        }
    }

    fn skip(h: HWND) -> bool {
        let cls = class_name(h);
        if matches!(
            cls.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
                | "XamlExplorerHostIslandWindow"
                | "MultitaskingViewFrame"
                | "ForegroundStaging"
                | "Windows.UI.Core.CoreWindow"
        ) {
            return true;
        }
        let name = program_name(h);
        name.is_empty() || name.eq_ignore_ascii_case("Enclave")
    }

    pub fn open_apps() -> Vec<String> {
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            // SAFETY: `l` pointe vers le `BTreeSet<String>` vivant.
            let set = unsafe { &mut *(l.0 as *mut BTreeSet<String>) };
            // SAFETY: inspection des attributs fenêtre.
            let visible = unsafe { IsWindowVisible(h).as_bool() };
            let owner = unsafe { GetWindow(h, GW_OWNER).unwrap_or_default() };
            let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
            if visible
                && (owner.is_invalid() || owner.0.is_null())
                && (ex & WS_EX_TOOLWINDOW.0) == 0
                && !FrontApp::skip(h)
            {
                set.insert(program_name(h));
            }
            BOOL(1)
        }
        let mut set = BTreeSet::new();
        // SAFETY: EnumWindows synchrone.
        unsafe {
            let _ = EnumWindows(Some(cb), LPARAM(&mut set as *mut _ as isize));
        }
        set.into_iter().collect()
    }
}

// ---- Bureaux virtuels (registre Windows) ----

pub struct VirtualDesktops;

impl VirtualDesktops {
    const ROOT: &'static str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\";

    pub fn current() -> Uuid {
        let mut sid = 0u32;
        // SAFETY: lit le SessionId du processus courant.
        unsafe {
            let _ = ProcessIdToSessionId(std::process::id(), &mut sid);
        }
        for path in [
            format!("{}VirtualDesktops", Self::ROOT),
            format!("{}SessionInfo\\{sid}\\VirtualDesktops", Self::ROOT),
        ] {
            if let Some(bytes) = reg_read_bytes(&path, "CurrentVirtualDesktop")
                && bytes.len() == 16
            {
                let mut arr = [0u8; 16];
                arr.copy_from_slice(&bytes);
                return Uuid::from_bytes_le(arr);
            }
        }
        Uuid::nil()
    }

    pub fn all() -> Vec<(Uuid, Option<String>)> {
        let path = format!("{}VirtualDesktops", Self::ROOT);
        let Some(all_bytes) = reg_read_bytes(&path, "VirtualDesktopIDs") else {
            return Vec::new();
        };
        all_bytes
            .as_chunks::<16>()
            .0
            .iter()
            .map(|chunk| {
                let id = Uuid::from_bytes_le(*chunk);
                let sub = format!("{path}\\Desktops\\{{{id}}}");
                let name = reg_read_string(&sub, "Name");
                (id, name)
            })
            .collect()
    }
}

fn reg_read_bytes(subkey: &str, value_name: &str) -> Option<Vec<u8>> {
    let sub = wide(subkey);
    let val = wide(value_name);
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
            return None;
        }
        let mut size = 0u32;
        if RegQueryValueExW(
            hkey,
            PCWSTR(val.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        )
        .is_err()
            || size == 0
        {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok { Some(buf) } else { None }
    }
}

fn reg_read_string(subkey: &str, value_name: &str) -> Option<String> {
    let bytes = reg_read_bytes(subkey, value_name)?;
    let u16s: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
    Some(String::from_utf16_lossy(&u16s[..end]))
}

// ---- DesktopMouse : Raw Input bureau nu (timer 100 ms, zéro hook global) ----

#[derive(Default)]
struct MouseState {
    hwnd: isize,
    on: bool,
    held: bool,
    down: Option<POINT>,
    last_click_ms: u64,
    last_at: POINT,
    on_double_click: Option<Box<dyn FnMut() + Send>>,
    on_pressed: Option<Box<dyn FnMut() + Send>>,
    on_drawing: Option<Box<dyn FnMut(BoxRect) + Send>>,
    on_drawn: Option<Box<dyn FnMut(BoxRect) + Send>>,
}

static MOUSE_STATE: OnceLock<Mutex<MouseState>> = OnceLock::new();
fn mouse_slot() -> &'static Mutex<MouseState> {
    MOUSE_STATE.get_or_init(|| Mutex::new(MouseState::default()))
}

unsafe extern "system" fn mouse_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TIMER {
        mouse_follow(hwnd);
        return LRESULT(0);
    }
    if msg == WM_INPUT {
        mouse_raw_input(lparam);
        return LRESULT(0);
    }
    // SAFETY: procédure par défaut Win32.
    unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn on_desktop(p: POINT) -> bool {
    // SAFETY: WindowFromPoint avec POINT par valeur.
    let h = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(p) };
    matches!(
        class_name(h).as_str(),
        "SHELLDLL_DefView" | "SysListView32" | "Progman" | "WorkerW"
    )
}

fn rect_between(a: POINT, b: POINT) -> BoxRect {
    BoxRect::new(
        a.x.min(b.x) as f64,
        a.y.min(b.y) as f64,
        (a.x - b.x).unsigned_abs() as f64,
        (a.y - b.y).unsigned_abs() as f64,
    )
}

fn tick_count_ms() -> u64 {
    // SAFETY: GetTickCount64 sans précondition.
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

fn mouse_follow(hwnd: HWND) {
    // SAFETY: lecture état bouton gauche.
    let key = unsafe { GetAsyncKeyState(1) };
    let cursor = cursor_pos();
    let (changed, on) = {
        let mut st = mouse_slot().lock().unwrap();
        let on = st.down.is_some() || on_desktop(cursor);
        let fresh = (key & 1) != 0 || (key < 0 && !st.held);
        st.held = key < 0;
        if on == st.on {
            (false, on)
        } else {
            st.on = on;
            st.down = None;
            if on && fresh {
                st.last_click_ms = tick_count_ms();
                st.last_at = cursor;
            }
            (true, on)
        }
    };
    if changed {
        let rid = [RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            hwndTarget: if on { hwnd } else { HWND::default() },
        }];
        // SAFETY: tableau `rid` valide de taille 1.
        unsafe {
            let _ = RegisterRawInputDevices(&rid, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        }
    }
}

fn mouse_raw_input(lparam: LPARAM) {
    let mut size = 64u32;
    let mut raw = RAWINPUT::default();
    // SAFETY: lecture RAWINPUT dans un tampon stack de taille connue.
    let got = unsafe {
        GetRawInputData(
            HRAWINPUT(lparam.0 as *mut c_void),
            RID_INPUT,
            Some(&mut raw as *mut _ as *mut c_void),
            &mut size,
            std::mem::size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if got == u32::MAX || raw.header.dwType != 0 {
        return;
    }
    // SAFETY: `dwType == 0` (RIM_TYPEMOUSE) garantit que `raw.data.mouse` est actif.
    let flags = unsafe { raw.data.mouse.Anonymous.Anonymous.usButtonFlags };
    let cursor = cursor_pos();
    let mut fire_double = false;
    let mut fire_pressed = false;
    let mut fire_drawing = None;
    let mut fire_drawn = None;
    {
        let mut st = mouse_slot().lock().unwrap();
        if (flags & 1) != 0 {
            if !on_desktop(cursor) {
                st.down = None;
                st.last_click_ms = 0;
                return;
            }
            fire_pressed = true;
            st.down = Some(cursor);
            let now = tick_count_ms();
            // SAFETY: lecture métriques système double-clic.
            let (dbl_ms, dx_max, dy_max) = unsafe {
                (
                    GetDoubleClickTime() as u64,
                    GetSystemMetrics(SM_CXDOUBLECLK),
                    GetSystemMetrics(SM_CYDOUBLECLK),
                )
            };
            if now.saturating_sub(st.last_click_ms) <= dbl_ms
                && (cursor.x - st.last_at.x).abs() <= dx_max
                && (cursor.y - st.last_at.y).abs() <= dy_max
            {
                st.last_click_ms = 0;
                st.down = None;
                fire_double = true;
            } else {
                st.last_click_ms = now;
                st.last_at = cursor;
            }
        } else if (flags & 2) != 0 {
            if let Some(a) = st.down.take() {
                fire_drawn = Some(rect_between(a, cursor));
            }
        } else if let Some(a) = st.down {
            fire_drawing = Some(rect_between(a, cursor));
        }
    }
    let mut st = mouse_slot().lock().unwrap();
    if fire_pressed && let Some(ref mut f) = st.on_pressed {
        f();
    }
    if fire_double && let Some(ref mut f) = st.on_double_click {
        f();
    }
    if let Some(b) = fire_drawing
        && let Some(ref mut f) = st.on_drawing
    {
        f(b);
    }
    if let Some(b) = fire_drawn
        && let Some(ref mut f) = st.on_drawn
    {
        f(b);
    }
}

pub struct DesktopMouse {
    hwnd: isize,
}

impl DesktopMouse {
    pub fn new() -> Self {
        let cls = register_wnd_class("Enclave.SourisClass", mouse_wnd_proc);
        let title = wide("Enclave.Souris");
        // SAFETY: fenêtre message-only invisible avec timer 100 ms.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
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
        mouse_slot().lock().unwrap().hwnd = hwnd.0 as isize;
        // SAFETY: minuterie Win32 à 100 ms.
        unsafe {
            SetTimer(Some(hwnd), 1, 100, None);
        }
        Self {
            hwnd: hwnd.0 as isize,
        }
    }

    pub fn set_callbacks(
        &self,
        on_double_click: Box<dyn FnMut() + Send>,
        on_pressed: Box<dyn FnMut() + Send>,
        on_drawing: Box<dyn FnMut(BoxRect) + Send>,
        on_drawn: Box<dyn FnMut(BoxRect) + Send>,
    ) {
        let mut st = mouse_slot().lock().unwrap();
        st.on_double_click = Some(on_double_click);
        st.on_pressed = Some(on_pressed);
        st.on_drawing = Some(on_drawing);
        st.on_drawn = Some(on_drawn);
    }
}

impl Default for DesktopMouse {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for DesktopMouse {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            // SAFETY: destruction fenêtre message-only.
            unsafe {
                let _ = DestroyWindow(HWND(self.hwnd as *mut c_void));
            }
        }
    }
}

// ---- Hotkey (`RegisterHotKey` sans hook clavier) ----

static HOTKEY_CB: OnceLock<HotkeyCbSlot> = OnceLock::new();
fn hotkey_cb() -> &'static HotkeyCbSlot {
    HOTKEY_CB.get_or_init(|| Mutex::new(None))
}

unsafe extern "system" fn hotkey_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_HOTKEY {
        if let Some(ref mut cb) = *hotkey_cb().lock().unwrap() {
            cb();
        }
        return LRESULT(0);
    }
    // SAFETY: procédure par défaut Win32.
    unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub struct Hotkey {
    hwnd: HWND,
}

impl Hotkey {
    pub fn new() -> Self {
        let cls = register_wnd_class("Enclave.RaccourciClass", hotkey_wnd_proc);
        let title = wide("Enclave.Raccourci");
        // SAFETY: fenêtre message-only invisible.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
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
        Self { hwnd }
    }

    pub fn set_callback(&self, cb: Box<dyn FnMut() + Send>) {
        *hotkey_cb().lock().unwrap() = Some(cb);
    }

    /// Enregistre le raccourci (`MOD_NOREPEAT = 0x4000`). Retourne `false` s'il est déjà pris.
    pub fn set(&self, s: Shortcut) -> bool {
        // SAFETY: désenregistrement éventuel puis enregistrement avec MOD_NOREPEAT.
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), 1);
            if s.key == 0 {
                return true;
            }
            if !s.allowed() {
                return false;
            }
            RegisterHotKey(
                Some(self.hwnd),
                1,
                HOT_KEY_MODIFIERS((s.mods as u32) | 0x4000),
                s.key as u32,
            )
            .is_ok()
        }
    }
}

impl Default for Hotkey {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: libération hotkey et fenêtre.
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), 1);
            if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

// ---- Voile sombre de Peek (fenêtre Static à opacité fixe) ----

pub struct Backdrop {
    hwnd: HWND,
}

impl Backdrop {
    pub fn new(opacity: f64) -> Self {
        let cls = wide("Static");
        let title = wide("Enclave.Voile");
        // SAFETY: fenêtre noire plein écran virtuel, opacité fixe (zéro tampon image).
        let hwnd = unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP | WINDOW_STYLE(4 | 0x100), // SS_BLACKRECT | SS_NOTIFY
                x,
                y,
                w,
                h,
                None,
                None,
                None,
                None,
            )
            .unwrap_or_default();
            let alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SET_WINDOW_POS_FLAGS(
                    SWP_NOSIZE.0 | SWP_NOMOVE.0 | SWP_NOACTIVATE.0 | SWP_SHOWWINDOW.0,
                ),
            );
            hwnd
        };
        Self { hwnd }
    }

    pub fn handle(&self) -> HWND {
        self.hwnd
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
            // SAFETY: destruction du voile.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn ensure_msg_class(name: &str) -> Vec<u16> {
    register_wnd_class(name, default_proc)
}

unsafe extern "system" fn default_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: procédure par défaut Win32.
    unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(h, m, w, l) }
}

fn register_wnd_class(
    name: &str,
    proc_fn: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) -> Vec<u16> {
    let w = wide(name);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc_fn),
        lpszClassName: PCWSTR(w.as_ptr()),
        ..Default::default()
    };
    // SAFETY: enregistrement classe locale (inoffensif si déjà enregistrée).
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::RegisterClassW(&wc);
    }
    w
}
