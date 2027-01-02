//! Glisser-déposer OLE (`IDataObject`, `IDropSource`, `IDropTarget`), Presse-papiers,
//! règle 20 % / 80 % pour l'insertion entre éléments, et grâce `Ctrl` de 100 ms.

use std::mem::size_of;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, DV_E_FORMATETC, E_NOTIMPL,
    E_UNEXPECTED, HWND, POINTL, S_OK,
};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC,
    IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE,
    DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, RegisterDragDrop,
    RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP};
use windows::core::{BOOL, HRESULT, PCWSTR, Ref, implement};

const MK_CONTROL_FLAG: u32 = 0x0008;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn cf_enclave_keys() -> u16 {
    let w = wide("Enclave.Keys");
    // SAFETY: chaîne terminée par NUL.
    unsafe { RegisterClipboardFormatW(PCWSTR(w.as_ptr())) as u16 }
}

pub fn cf_drop_effect() -> u16 {
    let w = wide("Preferred DropEffect");
    // SAFETY: chaîne terminée par NUL.
    unsafe { RegisterClipboardFormatW(PCWSTR(w.as_ptr())) as u16 }
}

/// Règle 20 % / 80 % : retourne l'index d'insertion dans une cellule.
pub fn cell_drop_index(index: usize, frac_x: f32) -> usize {
    if frac_x >= 0.8 { index + 1 } else { index }
}

/// Indique si deux chemins partagent la même racine de volume (disque/partage).
pub fn same_volume(a: &str, b: &str) -> bool {
    let root = |p: &str| {
        let s = p.trim();
        if s.len() >= 2 && s.as_bytes()[1] == b':' {
            s[..2].to_ascii_lowercase()
        } else if let Some(rest) = s.strip_prefix(r"\\") {
            let mut it = rest.split('\\');
            match (it.next(), it.next()) {
                (Some(srv), Some(sh)) => format!(r"\\{srv}\{sh}").to_ascii_lowercase(),
                _ => s.to_ascii_lowercase(),
            }
        } else {
            Path::new(s)
                .ancestors()
                .last()
                .map(|r| r.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        }
    };
    !a.is_empty() && !b.is_empty() && root(a) == root(b)
}

fn make_hdrop_bytes(paths: &[String]) -> Vec<u8> {
    let mut wide_list: Vec<u16> = Vec::new();
    for p in paths {
        wide_list.extend(p.encode_utf16());
        wide_list.push(0);
    }
    wide_list.push(0);
    let hdr_size = size_of::<DROPFILES>();
    let mut buf = vec![0u8; hdr_size + wide_list.len() * 2];
    let hdr = DROPFILES {
        pFiles: hdr_size as u32,
        pt: Default::default(),
        fNC: BOOL(0),
        fWide: BOOL(1),
    };
    // SAFETY: copie dans un tampon suffisamment grand.
    unsafe {
        std::ptr::copy_nonoverlapping(&hdr as *const _ as *const u8, buf.as_mut_ptr(), hdr_size);
        std::ptr::copy_nonoverlapping(
            wide_list.as_ptr() as *const u8,
            buf.as_mut_ptr().add(hdr_size),
            wide_list.len() * 2,
        );
    }
    buf
}

fn bytes_to_stgm(data: &[u8]) -> windows_core::Result<STGMEDIUM> {
    // SAFETY: allocation HGLOBAL + copie mémoire.
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, data.len().max(1))?;
        let ptr = GlobalLock(h) as *mut u8;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
            let _ = GlobalUnlock(h);
        }
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: h },
            pUnkForRelease: std::mem::ManuallyDrop::new(None),
        })
    }
}

fn read_hdrop_paths(hdrop: HDROP) -> Vec<String> {
    // SAFETY: `hdrop` provient du presse-papiers ou d'un IDataObject valide.
    unsafe {
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, None);
            let mut buf = vec![0u16; len as usize + 1];
            let got = DragQueryFileW(hdrop, i, Some(&mut buf));
            if got > 0 {
                out.push(String::from_utf16_lossy(&buf[..got as usize]));
            }
        }
        out
    }
}

pub fn extract_drop_data(data: &IDataObject) -> (Vec<String>, bool, bool) {
    let mut keys = Vec::new();
    let mut from_enclave = false;
    let mut is_cut = false;
    // SAFETY: interrogation de formats OLE standard.
    unsafe {
        let fe_keys = FORMATETC {
            cfFormat: cf_enclave_keys(),
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        if let Ok(stgm) = data.GetData(&fe_keys) {
            let ptr = GlobalLock(stgm.u.hGlobal) as *const u8;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 65_536 {
                    len += 1;
                }
                let s = String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len));
                keys = s
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();
                from_enclave = !keys.is_empty();
                let _ = GlobalUnlock(stgm.u.hGlobal);
            }
            windows::Win32::System::Ole::ReleaseStgMedium(&mut { stgm });
        }
        if keys.is_empty() {
            let fe_hdrop = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            if let Ok(stgm) = data.GetData(&fe_hdrop) {
                keys = read_hdrop_paths(HDROP(stgm.u.hGlobal.0));
                windows::Win32::System::Ole::ReleaseStgMedium(&mut { stgm });
            }
        }
        let fe_eff = FORMATETC {
            cfFormat: cf_drop_effect(),
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        if let Ok(stgm) = data.GetData(&fe_eff) {
            let ptr = GlobalLock(stgm.u.hGlobal) as *const u8;
            if !ptr.is_null() {
                let mut bytes = [0u8; 4];
                std::ptr::copy_nonoverlapping(ptr, bytes.as_mut_ptr(), 4);
                let eff = u32::from_le_bytes(bytes);
                is_cut = (eff & DROPEFFECT_MOVE.0) != 0 && (eff & DROPEFFECT_COPY.0) == 0;
                let _ = GlobalUnlock(stgm.u.hGlobal);
            }
            windows::Win32::System::Ole::ReleaseStgMedium(&mut { stgm });
        }
    }
    (keys, from_enclave, is_cut)
}

#[implement(IDataObject)]
struct EnclaveDataObject {
    paths: Vec<String>,
    effect: u32,
}

impl IDataObject_Impl for EnclaveDataObject_Impl {
    fn GetData(&self, pformatetcin: *const FORMATETC) -> windows_core::Result<STGMEDIUM> {
        // SAFETY: `pformatetcin` fourni par OLE.
        let fmt = unsafe { &*pformatetcin };
        if (fmt.tymed & TYMED_HGLOBAL.0 as u32) == 0 {
            return Err(DV_E_FORMATETC.into());
        }
        if fmt.cfFormat == CF_HDROP.0 {
            bytes_to_stgm(&make_hdrop_bytes(&self.paths))
        } else if fmt.cfFormat == cf_enclave_keys() {
            let mut joined = self.paths.join("\n").into_bytes();
            joined.push(0);
            bytes_to_stgm(&joined)
        } else if fmt.cfFormat == cf_drop_effect() {
            bytes_to_stgm(&self.effect.to_le_bytes())
        } else {
            Err(DV_E_FORMATETC.into())
        }
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows_core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, pformatetc: *const FORMATETC) -> HRESULT {
        // SAFETY: `pformatetc` fourni par OLE.
        let fmt = unsafe { &*pformatetc };
        if fmt.cfFormat == CF_HDROP.0
            || fmt.cfFormat == cf_enclave_keys()
            || fmt.cfFormat == cf_drop_effect()
        {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
        E_NOTIMPL
    }
    fn SetData(
        &self,
        _: *const FORMATETC,
        _: *const STGMEDIUM,
        _: BOOL,
    ) -> windows_core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumFormatEtc(&self, _: u32) -> windows_core::Result<IEnumFORMATETC> {
        Err(E_NOTIMPL.into())
    }
    fn DAdvise(
        &self,
        _: *const FORMATETC,
        _: u32,
        _: Ref<'_, IAdviseSink>,
    ) -> windows_core::Result<u32> {
        Err(E_UNEXPECTED.into())
    }
    fn DUnadvise(&self, _: u32) -> windows_core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumDAdvise(&self) -> windows_core::Result<IEnumSTATDATA> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IDropSource)]
struct EnclaveDropSource;

impl IDropSource_Impl for EnclaveDropSource_Impl {
    fn QueryContinueDrag(&self, escape_pressed: BOOL, key_state: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape_pressed.as_bool() {
            DRAGDROP_S_CANCEL
        } else if (key_state.0 & 1) == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

pub struct DropInfo {
    pub paths: Vec<String>,
    pub from_enclave: bool,
    pub copy: bool,
    pub pt: POINTL,
}

pub struct DropHandler {
    pub is_basket: bool,
    pub dest_folder: Option<String>,
    pub on_hover: Box<dyn FnMut(Option<POINTL>)>,
    pub on_drop: Box<dyn FnMut(DropInfo)>,
}

struct DropState {
    handler: DropHandler,
    ctrl_up: Option<Instant>,
    dragging_internal: bool,
    current_paths: Vec<String>,
}

#[implement(IDropTarget)]
struct ZoneDropTarget {
    state: Arc<Mutex<DropState>>,
}

impl ZoneDropTarget {
    fn compute_effect(&self, ctrl_raw: bool, st: &mut DropState) -> DROPEFFECT {
        let ctrl = if ctrl_raw {
            st.ctrl_up = None;
            true
        } else {
            let up = *st.ctrl_up.get_or_insert_with(Instant::now);
            up.elapsed() < Duration::from_millis(100)
        };
        if st.current_paths.is_empty() {
            return DROPEFFECT_NONE;
        }
        if st.handler.is_basket {
            return DROPEFFECT_LINK;
        }
        if let Some(ref dest) = st.handler.dest_folder {
            if st.dragging_internal {
                return if ctrl {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                };
            }
            let same = st.current_paths.iter().all(|p| same_volume(p, dest));
            return if ctrl || !same {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_MOVE
            };
        }
        if ctrl {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_MOVE
        }
    }
}

impl IDropTarget_Impl for ZoneDropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<'_, IDataObject>,
        key_state: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdw_effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let (paths, from_enclave, _) = data.as_ref().map(extract_drop_data).unwrap_or_default();
        let mut st = self.state.lock().unwrap();
        st.current_paths = paths;
        st.dragging_internal = from_enclave;
        st.ctrl_up = None;
        let eff = self.compute_effect((key_state.0 & MK_CONTROL_FLAG) != 0, &mut st);
        (st.handler.on_hover)(Some(*pt));
        // SAFETY: `pdw_effect` fourni par OLE.
        unsafe {
            *pdw_effect = eff;
        }
        Ok(())
    }

    fn DragOver(
        &self,
        key_state: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdw_effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let mut st = self.state.lock().unwrap();
        let eff = self.compute_effect((key_state.0 & MK_CONTROL_FLAG) != 0, &mut st);
        (st.handler.on_hover)(Some(*pt));
        // SAFETY: `pdw_effect` fourni par OLE.
        unsafe {
            *pdw_effect = eff;
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows_core::Result<()> {
        let mut st = self.state.lock().unwrap();
        st.current_paths.clear();
        (st.handler.on_hover)(None);
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        key_state: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdw_effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let (paths, from_enclave, _) = data.as_ref().map(extract_drop_data).unwrap_or_default();
        let mut st = self.state.lock().unwrap();
        st.current_paths = paths.clone();
        st.dragging_internal = from_enclave;
        let eff = self.compute_effect((key_state.0 & MK_CONTROL_FLAG) != 0, &mut st);
        (st.handler.on_hover)(None);
        // SAFETY: `pdw_effect` fourni par OLE.
        unsafe {
            *pdw_effect = eff;
        }
        if eff != DROPEFFECT_NONE && !paths.is_empty() {
            (st.handler.on_drop)(DropInfo {
                paths,
                from_enclave,
                copy: eff == DROPEFFECT_COPY,
                pt: *pt,
            });
        }
        Ok(())
    }
}

/// Démarre un glisser-déposer OLE synchrone depuis une zone.
pub fn start_drag(paths: Vec<String>) -> DROPEFFECT {
    if paths.is_empty() {
        return DROPEFFECT_NONE;
    }
    let obj: IDataObject = EnclaveDataObject {
        paths,
        effect: DROPEFFECT_MOVE.0 | DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0,
    }
    .into();
    let src: IDropSource = EnclaveDropSource.into();
    let mut out = DROPEFFECT_NONE;
    // SAFETY: OleInitialize actif sur le thread UI.
    unsafe {
        let _ = DoDragDrop(
            &obj,
            &src,
            DROPEFFECT_MOVE | DROPEFFECT_COPY | DROPEFFECT_LINK,
            &mut out,
        );
    }
    out
}

pub fn register_drop_target(hwnd: HWND, handler: DropHandler) -> bool {
    #[allow(clippy::arc_with_non_send_sync)]
    // STA uniquement (`RegisterDragDrop` sur fenêtre du thread UI).
    let target: IDropTarget = ZoneDropTarget {
        state: Arc::new(Mutex::new(DropState {
            handler,
            ctrl_up: None,
            dragging_internal: false,
            current_paths: Vec::new(),
        })),
    }
    .into();
    // SAFETY: `hwnd` valide sur thread STA OLE.
    unsafe { RegisterDragDrop(hwnd, &target).is_ok() }
}

pub fn revoke_drop_target(hwnd: HWND) {
    // SAFETY: `hwnd` valide.
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

/// Copie ou coupe des fichiers dans le presse-papiers Windows (`CF_HDROP` + `Preferred DropEffect`).
pub fn clipboard_put_files(paths: &[String], cut: bool) -> bool {
    if paths.is_empty() {
        return false;
    }
    let hdrop_bytes = make_hdrop_bytes(paths);
    let eff: u32 = if cut {
        DROPEFFECT_MOVE.0
    } else {
        DROPEFFECT_COPY.0
    };
    // SAFETY: accès presse-papiers standard.
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let alloc = |bytes: &[u8]| {
            if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len().max(1)) {
                let p = GlobalLock(h) as *mut u8;
                if !p.is_null() {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
                    let _ = GlobalUnlock(h);
                    return Some(windows::Win32::Foundation::HANDLE(h.0));
                }
            }
            None
        };
        if let Some(h) = alloc(&hdrop_bytes) {
            let _ = SetClipboardData(CF_HDROP.0 as u32, Some(h));
        }
        if let Some(h) = alloc(&eff.to_le_bytes()) {
            let _ = SetClipboardData(cf_drop_effect() as u32, Some(h));
        }
        let _ = CloseClipboard();
    }
    true
}

/// Lit les fichiers du presse-papiers (`CF_HDROP`) et indique s'il s'agit d'un « Couper ».
pub fn clipboard_get_files() -> (Vec<String>, bool) {
    let mut paths = Vec::new();
    let mut cut = false;
    // SAFETY: lecture presse-papiers standard.
    unsafe {
        if OpenClipboard(None).is_err() {
            return (paths, cut);
        }
        if let Ok(h) = GetClipboardData(CF_HDROP.0 as u32) {
            paths = read_hdrop_paths(HDROP(h.0));
        }
        if let Ok(h) = GetClipboardData(cf_drop_effect() as u32) {
            let hg = windows::Win32::Foundation::HGLOBAL(h.0);
            let p = GlobalLock(hg) as *const u8;
            if !p.is_null() {
                let mut b = [0u8; 4];
                std::ptr::copy_nonoverlapping(p, b.as_mut_ptr(), 4);
                let eff = u32::from_le_bytes(b);
                cut = (eff & DROPEFFECT_MOVE.0) != 0 && (eff & DROPEFFECT_COPY.0) == 0;
                let _ = GlobalUnlock(hg);
            }
        }
        let _ = CloseClipboard();
    }
    (paths, cut)
}
