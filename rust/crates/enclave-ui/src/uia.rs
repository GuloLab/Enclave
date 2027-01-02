//! Fournisseurs UI Automation natifs (`WM_GETOBJECT`) :
//! - `ZoneUiaProvider` : `Window` + `ListItem` (`ISelectionItemProvider`) + `Button` (`IInvokeProvider`)
//! - `ButtonsUiaProvider` : pour `DialogBar` (`"Aller à <Title>"`) et `SearchBar` (`ListItem`).

use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IInvokeProvider_Impl, IRawElementProviderFragment,
    IRawElementProviderFragment_Impl, IRawElementProviderFragmentRoot,
    IRawElementProviderFragmentRoot_Impl, IRawElementProviderSimple,
    IRawElementProviderSimple_Impl, ISelectionItemProvider, ISelectionItemProvider_Impl,
    NavigateDirection, NavigateDirection_FirstChild, NavigateDirection_LastChild,
    NavigateDirection_NextSibling, NavigateDirection_Parent, NavigateDirection_PreviousSibling,
    ProviderOptions, ProviderOptions_ServerSideProvider, UIA_ButtonControlTypeId,
    UIA_ControlTypePropertyId, UIA_HelpTextPropertyId, UIA_InvokePatternId,
    UIA_IsKeyboardFocusablePropertyId, UIA_ListItemControlTypeId, UIA_NamePropertyId,
    UIA_PATTERN_ID, UIA_PROPERTY_ID, UIA_SelectionItemPatternId, UIA_TextControlTypeId,
    UIA_WindowControlTypeId, UiaHostProviderFromHwnd, UiaRect, UiaReturnRawElementProvider,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows::core::{BOOL, Interface, implement};
use windows_core::{IUnknown, IUnknownImpl};

#[derive(Clone)]
pub struct UiaChild {
    pub name: String,
    pub help_text: String,
    pub is_button: bool,
    pub rect_rel: [f64; 4], // x, y, w, h relative to hwnd
    pub selected: bool,
    pub on_select: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_invoke: Option<Arc<dyn Fn() + Send + Sync>>,
}

#[derive(Clone)]
pub struct UiaSnapshot {
    pub hwnd: isize,
    pub title: String,
    pub children: Vec<UiaChild>,
}

pub type SharedUia = Arc<Mutex<UiaSnapshot>>;

fn win_rect(hwnd: isize) -> RECT {
    let mut r = RECT::default();
    // SAFETY: lecture du rectangle écran d'une fenêtre du processus.
    unsafe {
        let _ = GetWindowRect(HWND(hwnd as *mut c_void), &mut r);
    }
    r
}

pub fn handle_wm_getobject(
    hwnd: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    state: &SharedUia,
) -> Option<LRESULT> {
    // UiaRootObjectId = -25
    if (lparam.0 as i32) != -25 {
        return None;
    }
    let root: IRawElementProviderSimple = RootProvider {
        state: state.clone(),
    }
    .into();
    // SAFETY: UiaReturnRawElementProvider standard sur WM_GETOBJECT.
    let res = unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &root) };
    Some(res)
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
struct RootProvider {
    state: SharedUia,
}

impl IRawElementProviderSimple_Impl for RootProvider_Impl {
    fn ProviderOptions(&self) -> windows_core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> windows_core::Result<IUnknown> {
        Err(windows_core::Error::empty())
    }
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows_core::Result<VARIANT> {
        let st = self.state.lock().unwrap();
        if propertyid == UIA_ControlTypePropertyId {
            Ok(VARIANT::from(UIA_WindowControlTypeId.0))
        } else if propertyid == UIA_NamePropertyId {
            Ok(VARIANT::from(st.title.as_str()))
        } else {
            Ok(VARIANT::default())
        }
    }
    fn HostRawElementProvider(&self) -> windows_core::Result<IRawElementProviderSimple> {
        let hwnd = self.state.lock().unwrap().hwnd;
        // SAFETY: hwnd de fenêtre valide appartenant au processus.
        unsafe { UiaHostProviderFromHwnd(HWND(hwnd as *mut c_void)) }
    }
}

impl IRawElementProviderFragment_Impl for RootProvider_Impl {
    fn Navigate(
        &self,
        dir: NavigateDirection,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        let count = self.state.lock().unwrap().children.len();
        if count == 0 {
            return Err(windows_core::Error::empty());
        }
        let idx = if dir == NavigateDirection_FirstChild {
            0
        } else if dir == NavigateDirection_LastChild {
            count - 1
        } else {
            return Err(windows_core::Error::empty());
        };
        let parent: IRawElementProviderFragmentRoot = self.to_interface();
        let child: IRawElementProviderFragment = ChildProvider {
            state: self.state.clone(),
            index: idx,
            parent,
        }
        .into();
        Ok(child)
    }
    fn GetRuntimeId(&self) -> windows_core::Result<*mut SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn BoundingRectangle(&self) -> windows_core::Result<UiaRect> {
        let r = win_rect(self.state.lock().unwrap().hwnd);
        Ok(UiaRect {
            left: r.left as f64,
            top: r.top as f64,
            width: (r.right - r.left) as f64,
            height: (r.bottom - r.top) as f64,
        })
    }
    fn GetEmbeddedFragmentRoots(&self) -> windows_core::Result<*mut SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn SetFocus(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> windows_core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for RootProvider_Impl {
    fn ElementProviderFromPoint(
        &self,
        x: f64,
        y: f64,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        let st = self.state.lock().unwrap();
        let r = win_rect(st.hwnd);
        let rx = x - r.left as f64;
        let ry = y - r.top as f64;
        let found = st.children.iter().position(|c| {
            rx >= c.rect_rel[0]
                && rx <= c.rect_rel[0] + c.rect_rel[2]
                && ry >= c.rect_rel[1]
                && ry <= c.rect_rel[1] + c.rect_rel[3]
        });
        if let Some(idx) = found {
            let parent: IRawElementProviderFragmentRoot = self.to_interface();
            Ok(ChildProvider {
                state: self.state.clone(),
                index: idx,
                parent,
            }
            .into())
        } else {
            Ok(self.to_interface())
        }
    }
    fn GetFocus(&self) -> windows_core::Result<IRawElementProviderFragment> {
        Err(windows_core::Error::empty())
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    ISelectionItemProvider,
    IInvokeProvider
)]
struct ChildProvider {
    state: SharedUia,
    index: usize,
    parent: IRawElementProviderFragmentRoot,
}

impl IRawElementProviderSimple_Impl for ChildProvider_Impl {
    fn ProviderOptions(&self) -> windows_core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> windows_core::Result<IUnknown> {
        let is_button = self
            .state
            .lock()
            .unwrap()
            .children
            .get(self.index)
            .is_some_and(|c| c.is_button);
        if is_button && patternid == UIA_InvokePatternId {
            let p: IInvokeProvider = self.to_interface();
            return p.cast();
        }
        if !is_button && patternid == UIA_SelectionItemPatternId {
            let p: ISelectionItemProvider = self.to_interface();
            return p.cast();
        }
        if !is_button && patternid == UIA_InvokePatternId {
            let p: IInvokeProvider = self.to_interface();
            return p.cast();
        }
        Err(windows_core::Error::empty())
    }
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows_core::Result<VARIANT> {
        let st = self.state.lock().unwrap();
        let Some(c) = st.children.get(self.index) else {
            return Ok(VARIANT::default());
        };
        if propertyid == UIA_ControlTypePropertyId {
            let cid = if c.is_button {
                UIA_ButtonControlTypeId.0
            } else if c.on_select.is_none() && c.on_invoke.is_none() {
                UIA_TextControlTypeId.0
            } else {
                UIA_ListItemControlTypeId.0
            };
            Ok(VARIANT::from(cid))
        } else if propertyid == UIA_NamePropertyId {
            Ok(VARIANT::from(c.name.as_str()))
        } else if propertyid == UIA_HelpTextPropertyId && !c.help_text.is_empty() {
            Ok(VARIANT::from(c.help_text.as_str()))
        } else if propertyid == UIA_IsKeyboardFocusablePropertyId {
            Ok(VARIANT::from(true))
        } else {
            Ok(VARIANT::default())
        }
    }
    fn HostRawElementProvider(&self) -> windows_core::Result<IRawElementProviderSimple> {
        Err(windows_core::Error::empty())
    }
}

impl IRawElementProviderFragment_Impl for ChildProvider_Impl {
    fn Navigate(
        &self,
        dir: NavigateDirection,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        let len = self.state.lock().unwrap().children.len();
        if dir == NavigateDirection_Parent {
            Ok(self.parent.cast()?)
        } else if dir == NavigateDirection_NextSibling && self.index + 1 < len {
            Ok(ChildProvider {
                state: self.state.clone(),
                index: self.index + 1,
                parent: self.parent.clone(),
            }
            .into())
        } else if dir == NavigateDirection_PreviousSibling && self.index > 0 {
            Ok(ChildProvider {
                state: self.state.clone(),
                index: self.index - 1,
                parent: self.parent.clone(),
            }
            .into())
        } else {
            Err(windows_core::Error::empty())
        }
    }
    fn GetRuntimeId(&self) -> windows_core::Result<*mut SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn BoundingRectangle(&self) -> windows_core::Result<UiaRect> {
        let st = self.state.lock().unwrap();
        let r = win_rect(st.hwnd);
        let rel = st
            .children
            .get(self.index)
            .map(|c| c.rect_rel)
            .unwrap_or([0.0; 4]);
        Ok(UiaRect {
            left: r.left as f64 + rel[0],
            top: r.top as f64 + rel[1],
            width: rel[2],
            height: rel[3],
        })
    }
    fn GetEmbeddedFragmentRoots(&self) -> windows_core::Result<*mut SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn SetFocus(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> windows_core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.parent.clone())
    }
}

impl ISelectionItemProvider_Impl for ChildProvider_Impl {
    fn Select(&self) -> windows_core::Result<()> {
        let cb = self
            .state
            .lock()
            .unwrap()
            .children
            .get(self.index)
            .and_then(|c| c.on_select.clone());
        if let Some(f) = cb {
            f();
        }
        Ok(())
    }
    fn AddToSelection(&self) -> windows_core::Result<()> {
        self.Select()
    }
    fn RemoveFromSelection(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn IsSelected(&self) -> windows_core::Result<BOOL> {
        let sel = self
            .state
            .lock()
            .unwrap()
            .children
            .get(self.index)
            .is_some_and(|c| c.selected);
        Ok(BOOL(i32::from(sel)))
    }
    fn SelectionContainer(&self) -> windows_core::Result<IRawElementProviderSimple> {
        self.parent.cast()
    }
}

impl IInvokeProvider_Impl for ChildProvider_Impl {
    fn Invoke(&self) -> windows_core::Result<()> {
        let cb = self
            .state
            .lock()
            .unwrap()
            .children
            .get(self.index)
            .and_then(|c| c.on_invoke.clone());
        if let Some(f) = cb {
            f();
        }
        Ok(())
    }
}
