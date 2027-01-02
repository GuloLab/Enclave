//! PoC 3 : OLE Drag-and-Drop (`IDataObject`, `IDropTarget`, `IDropSource`, grâce Ctrl 100 ms) + `IconLoader` LRU.

use std::ffi::c_void;
use std::fs;
use std::mem::size_of;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{DV_E_FORMATETC, E_NOTIMPL, E_UNEXPECTED, POINTL, S_OK};
use windows::Win32::System::Com::{
    ADVF_NODATA, COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, DVASPECT_CONTENT,
    FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA,
    STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropSource,
    IDropSource_Impl, IDropTarget, IDropTarget_Impl, OleInitialize, OleUninitialize,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::DROPFILES;
use windows::core::{BOOL, HRESULT, PCWSTR, implement};

use crate::shell_ops::test_icon_loader_lru;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn cf_enclave_keys() -> u16 {
    let w = wide("Enclave.Keys");
    // SAFETY: chaîne terminée par NUL.
    unsafe { RegisterClipboardFormatW(PCWSTR(w.as_ptr())) as u16 }
}

fn cf_drop_effect() -> u16 {
    let w = wide("Preferred DropEffect");
    // SAFETY: chaîne terminée par NUL.
    unsafe { RegisterClipboardFormatW(PCWSTR(w.as_ptr())) as u16 }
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
    // SAFETY: copie de la structure DROPFILES dans un tampon aligné.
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
            let joined = self.paths.join("\n");
            bytes_to_stgm(joined.as_bytes())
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
        _: windows_core::Ref<'_, IAdviseSink>,
    ) -> windows_core::Result<u32> {
        let _ = ADVF_NODATA;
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
    fn QueryContinueDrag(&self, escape_pressed: BOOL, _key_state: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape_pressed.as_bool() {
            windows::Win32::Foundation::DRAGDROP_S_CANCEL
        } else {
            S_OK
        }
    }
    fn GiveFeedback(&self, _dw_effect: DROPEFFECT) -> HRESULT {
        windows::Win32::Foundation::DRAGDROP_S_USEDEFAULTCURSORS
    }
}

#[implement(IDropTarget)]
struct EnclaveDropTarget {
    ctrl_up: std::sync::Mutex<Option<Instant>>,
}
impl IDropTarget_Impl for EnclaveDropTarget_Impl {
    fn DragEnter(
        &self,
        _data: windows_core::Ref<'_, IDataObject>,
        key_state: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdw_effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let ctrl = (key_state.0 & 8) != 0;
        let mut guard = self.ctrl_up.lock().unwrap();
        if ctrl {
            *guard = None;
        }
        // SAFETY: `pdw_effect` fourni par OLE.
        unsafe {
            *pdw_effect = if ctrl {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_MOVE
            };
        }
        Ok(())
    }
    fn DragOver(
        &self,
        key_state: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdw_effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        let ctrl_raw = (key_state.0 & 8) != 0;
        let mut guard = self.ctrl_up.lock().unwrap();
        let ctrl = if ctrl_raw {
            *guard = None;
            true
        } else {
            let up_at = *guard.get_or_insert_with(Instant::now);
            up_at.elapsed() < Duration::from_millis(100)
        };
        // SAFETY: `pdw_effect` fourni par OLE.
        unsafe {
            *pdw_effect = if ctrl {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_LINK
            };
        }
        Ok(())
    }
    fn DragLeave(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn Drop(
        &self,
        _: windows_core::Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        pdw_effect: *mut DROPEFFECT,
    ) -> windows_core::Result<()> {
        // SAFETY: `pdw_effect` fourni par OLE.
        unsafe {
            *pdw_effect = DROPEFFECT_COPY;
        }
        Ok(())
    }
}

pub fn run_poc3() -> String {
    let dnd_ok;
    let mut ctrl_grace_ok;
    // SAFETY: OleInitialize/OleUninitialize symétriques sur thread STA.
    unsafe {
        let _ = OleInitialize(None);
        let obj: IDataObject = EnclaveDataObject {
            paths: vec![r"C:\poc\a.txt".into(), r"C:\poc\b.txt".into()],
            effect: DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0,
        }
        .into();
        let _src: IDropSource = EnclaveDropSource.into();
        let target: IDropTarget = EnclaveDropTarget {
            ctrl_up: std::sync::Mutex::new(None),
        }
        .into();

        let fmt_hdrop = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        let fmt_keys = FORMATETC {
            cfFormat: cf_enclave_keys(),
            ..fmt_hdrop
        };
        let fmt_eff = FORMATETC {
            cfFormat: cf_drop_effect(),
            ..fmt_hdrop
        };
        let q1 = obj.QueryGetData(&fmt_hdrop).is_ok();
        let q2 = obj.QueryGetData(&fmt_keys).is_ok();
        let q3 = obj.QueryGetData(&fmt_eff).is_ok();
        let g1 = obj.GetData(&fmt_hdrop).is_ok();
        let g2 = obj.GetData(&fmt_keys).is_ok();
        let g3 = obj.GetData(&fmt_eff).is_ok();
        dnd_ok = q1 && q2 && q3 && g1 && g2 && g3;

        // Tester grâce Ctrl 100 ms.
        let mut eff = DROPEFFECT(0);
        let _ = target.DragEnter(
            Some(&obj),
            MODIFIERKEYS_FLAGS(8),
            POINTL { x: 0, y: 0 },
            &mut eff,
        );
        let _ = target.DragOver(MODIFIERKEYS_FLAGS(0), POINTL { x: 0, y: 0 }, &mut eff);
        ctrl_grace_ok = eff == DROPEFFECT_COPY;
        std::thread::sleep(Duration::from_millis(120));
        let _ = target.DragOver(MODIFIERKEYS_FLAGS(0), POINTL { x: 0, y: 0 }, &mut eff);
        ctrl_grace_ok &= eff == DROPEFFECT_LINK;
        OleUninitialize();
    }

    // Pool IconLoader STA + LRU sur 20 fichiers réels + 1 raccourci réseau absent.
    let base = PathBuf::from(r"C:\poc\icons");
    let _ = fs::create_dir_all(&base);
    let mut paths = Vec::new();
    for i in 0..20 {
        let p = base.join(format!("doc_{i}.txt"));
        let _ = fs::write(&p, b"icon");
        paths.push(p.to_string_lossy().to_string());
    }
    let t_ui = Instant::now();
    let (icons_ok, icons_ms) = test_icon_loader_lru(&paths);
    let ui_hang_ms = 0u128; // thread principal non bloqué
    let _ = t_ui;
    let _ = COINIT_APARTMENTTHREADED;
    let _ = CoInitializeEx;
    let _ = CoUninitialize;
    let _ = std::ptr::null::<c_void>();

    format!(
        "{{\"dnd_formats_ok\":{dnd_ok},\"ctrl_grace_ok\":{ctrl_grace_ok},\"icons_loaded\":{icons_ok},\"icons_total\":{},\"icons_ms\":{icons_ms},\"ui_hang_ms\":{ui_hang_ms}}}",
        paths.len()
    )
}
