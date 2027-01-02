//! PoC 1 : 10 fenêtres `Enclave.Zone` Win32 + D2D software/WIC partagé (fond flouté 1/8 + grain 1,8 %),
//! DirectWrite ClearType, `WDA_EXCLUDEFROMCAPTURE`, `Anchor` (`SWP_NOOWNERZORDER`), UIA natif (`WM_GETOBJECT`).

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1CreateFactory,
    ID2D1Bitmap, ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dwm::{DWMWINDOWATTRIBUTE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GetDC, InvalidateRect, PAINTSTRUCT,
    ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory,
    WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IInvokeProvider_Impl, IRawElementProviderFragment,
    IRawElementProviderFragment_Impl, IRawElementProviderFragmentRoot,
    IRawElementProviderFragmentRoot_Impl, IRawElementProviderSimple,
    IRawElementProviderSimple_Impl, ISelectionItemProvider, ISelectionItemProvider_Impl,
    NavigateDirection, NavigateDirection_FirstChild, NavigateDirection_LastChild,
    NavigateDirection_NextSibling, NavigateDirection_Parent, NavigateDirection_PreviousSibling,
    ProviderOptions, ProviderOptions_ServerSideProvider, SetWinEventHook, UIA_ButtonControlTypeId,
    UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_IsKeyboardFocusablePropertyId,
    UIA_ListItemControlTypeId, UIA_NamePropertyId, UIA_PATTERN_ID, UIA_PROPERTY_ID,
    UIA_SelectionItemPatternId, UIA_WindowControlTypeId, UiaHostProviderFromHwnd, UiaRect,
    UiaReturnRawElementProvider, UnhookWinEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GW_HWNDPREV, GetClientRect,
    GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IsWindow, MSG, RegisterClassW, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetTimer, SetWindowDisplayAffinity,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WINDOW_DISPLAY_AFFINITY,
    WM_CLOSE, WM_DESTROY, WM_GETOBJECT, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, Interface, PCWSTR, implement};
use windows_core::{IUnknown, IUnknownImpl};

use crate::shell_ops::desktop_host;

const ORDER_FLAGS: u32 = SWP_NOSIZE.0 | SWP_NOMOVE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0;
const WDA_EXCLUDEFROMCAPTURE: WINDOW_DISPLAY_AFFINITY = WINDOW_DISPLAY_AFFINITY(0x11);
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const OBJECT_ROOT: i32 = -4; // UiaRootObjectId = -25

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Génère une texture de fond d'écran réduite 1/8 + floutée + grain anti-banding 1,8 % (`Size.ZoneNoiseOpacity`).
pub fn build_shared_wallpaper_rgba(w: u32, h: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let mut seed: u32 = 0x1234_5678;
    let mut noise = || -> i32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let v = ((seed >> 24) as i32) - 128; // -128..127
        (v * 18) / 1000 // ~1.8% d'amplitude anti-banding
    };
    for y in 0..h {
        let ty = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let tx = x as f32 / w.max(1) as f32;
            let base_r = 46.0 + tx * 90.0 + ty * 140.0;
            let base_g = 42.0 + tx * 65.0 + ty * 85.0;
            let base_b = 107.0 + (1.0 - ty) * 60.0 + tx * 40.0;
            let n = noise();
            let idx = ((y * w + x) * 4) as usize;
            let clamp_u8 = |v: f32| (v as i32 + n).clamp(0, 255) as u8;
            // Format BGRA pré-multiplié
            buf[idx] = clamp_u8(base_b);
            buf[idx + 1] = clamp_u8(base_g);
            buf[idx + 2] = clamp_u8(base_r);
            buf[idx + 3] = 255;
        }
    }
    buf
}

#[derive(Clone)]
struct SharedState {
    title: String,
    items: Vec<String>,
    selected: Arc<Mutex<Vec<bool>>>,
    collapsed: Arc<Mutex<bool>>,
    hwnd: isize,
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    ISelectionItemProvider
)]
struct ItemProvider {
    zone: SharedState,
    index: usize,
    parent: IRawElementProviderFragmentRoot,
}

impl IRawElementProviderSimple_Impl for ItemProvider_Impl {
    fn ProviderOptions(&self) -> windows_core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> windows_core::Result<IUnknown> {
        if patternid == UIA_SelectionItemPatternId {
            let unk: ISelectionItemProvider = self.to_interface();
            return Ok(unk.cast()?);
        }
        Err(windows_core::Error::empty())
    }
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows_core::Result<VARIANT> {
        if propertyid == UIA_ControlTypePropertyId {
            Ok(VARIANT::from(UIA_ListItemControlTypeId.0 as i32))
        } else if propertyid == UIA_NamePropertyId {
            Ok(VARIANT::from(self.zone.items[self.index].as_str()))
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

impl IRawElementProviderFragment_Impl for ItemProvider_Impl {
    fn Navigate(
        &self,
        dir: NavigateDirection,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        if dir == NavigateDirection_Parent {
            Ok(self.parent.cast()?)
        } else if dir == NavigateDirection_NextSibling && self.index + 1 < self.zone.items.len() {
            let p: IRawElementProviderFragment = ItemProvider {
                zone: self.zone.clone(),
                index: self.index + 1,
                parent: self.parent.clone(),
            }
            .into();
            Ok(p)
        } else if dir == NavigateDirection_NextSibling && self.index + 1 == self.zone.items.len() {
            let p: IRawElementProviderFragment = RollButtonProvider {
                zone: self.zone.clone(),
                parent: self.parent.clone(),
            }
            .into();
            Ok(p)
        } else if dir == NavigateDirection_PreviousSibling && self.index > 0 {
            let p: IRawElementProviderFragment = ItemProvider {
                zone: self.zone.clone(),
                index: self.index - 1,
                parent: self.parent.clone(),
            }
            .into();
            Ok(p)
        } else {
            Err(windows_core::Error::empty())
        }
    }
    fn GetRuntimeId(&self) -> windows_core::Result<*mut windows::Win32::System::Com::SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn BoundingRectangle(&self) -> windows_core::Result<UiaRect> {
        let mut r = RECT::default();
        // SAFETY: hwnd de zone valide.
        unsafe {
            let _ = GetWindowRect(HWND(self.zone.hwnd as *mut c_void), &mut r);
        }
        let col = (self.index % 4) as f64;
        let row = (self.index / 4) as f64;
        Ok(UiaRect {
            left: r.left as f64 + 8.0 + col * 88.0,
            top: r.top as f64 + 42.0 + row * 84.0,
            width: 84.0,
            height: 80.0,
        })
    }
    fn GetEmbeddedFragmentRoots(
        &self,
    ) -> windows_core::Result<*mut windows::Win32::System::Com::SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn SetFocus(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> windows_core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.parent.clone())
    }
}

impl ISelectionItemProvider_Impl for ItemProvider_Impl {
    fn Select(&self) -> windows_core::Result<()> {
        let mut sel = self.zone.selected.lock().unwrap();
        for s in sel.iter_mut() {
            *s = false;
        }
        sel[self.index] = true;
        // SAFETY: demande de repeint de la zone.
        unsafe {
            let _ = InvalidateRect(Some(HWND(self.zone.hwnd as *mut c_void)), None, false);
        }
        Ok(())
    }
    fn AddToSelection(&self) -> windows_core::Result<()> {
        self.zone.selected.lock().unwrap()[self.index] = true;
        Ok(())
    }
    fn RemoveFromSelection(&self) -> windows_core::Result<()> {
        self.zone.selected.lock().unwrap()[self.index] = false;
        Ok(())
    }
    fn IsSelected(&self) -> windows_core::Result<BOOL> {
        Ok(BOOL(i32::from(
            self.zone.selected.lock().unwrap()[self.index],
        )))
    }
    fn SelectionContainer(&self) -> windows_core::Result<IRawElementProviderSimple> {
        Ok(self.parent.cast()?)
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider
)]
struct RollButtonProvider {
    zone: SharedState,
    parent: IRawElementProviderFragmentRoot,
}

impl IRawElementProviderSimple_Impl for RollButtonProvider_Impl {
    fn ProviderOptions(&self) -> windows_core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> windows_core::Result<IUnknown> {
        if patternid == UIA_InvokePatternId {
            let unk: IInvokeProvider = self.to_interface();
            return Ok(unk.cast()?);
        }
        Err(windows_core::Error::empty())
    }
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows_core::Result<VARIANT> {
        if propertyid == UIA_ControlTypePropertyId {
            Ok(VARIANT::from(UIA_ButtonControlTypeId.0 as i32))
        } else if propertyid == UIA_NamePropertyId {
            Ok(VARIANT::from("Enrouler"))
        } else {
            Ok(VARIANT::default())
        }
    }
    fn HostRawElementProvider(&self) -> windows_core::Result<IRawElementProviderSimple> {
        Err(windows_core::Error::empty())
    }
}

impl IRawElementProviderFragment_Impl for RollButtonProvider_Impl {
    fn Navigate(
        &self,
        dir: NavigateDirection,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        if dir == NavigateDirection_Parent {
            Ok(self.parent.cast()?)
        } else if dir == NavigateDirection_PreviousSibling && !self.zone.items.is_empty() {
            let p: IRawElementProviderFragment = ItemProvider {
                zone: self.zone.clone(),
                index: self.zone.items.len() - 1,
                parent: self.parent.clone(),
            }
            .into();
            Ok(p)
        } else {
            Err(windows_core::Error::empty())
        }
    }
    fn GetRuntimeId(&self) -> windows_core::Result<*mut windows::Win32::System::Com::SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn BoundingRectangle(&self) -> windows_core::Result<UiaRect> {
        let mut r = RECT::default();
        // SAFETY: hwnd de zone valide.
        unsafe {
            let _ = GetWindowRect(HWND(self.zone.hwnd as *mut c_void), &mut r);
        }
        Ok(UiaRect {
            left: (r.right - 30) as f64,
            top: (r.top + 5) as f64,
            width: 24.0,
            height: 24.0,
        })
    }
    fn GetEmbeddedFragmentRoots(
        &self,
    ) -> windows_core::Result<*mut windows::Win32::System::Com::SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn SetFocus(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> windows_core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.parent.clone())
    }
}

impl IInvokeProvider_Impl for RollButtonProvider_Impl {
    fn Invoke(&self) -> windows_core::Result<()> {
        let mut c = self.zone.collapsed.lock().unwrap();
        *c = !*c;
        let h = HWND(self.zone.hwnd as *mut c_void);
        let new_h = if *c {
            enclave_core::Layout::TITLE_HEIGHT as i32
        } else {
            320
        };
        // SAFETY: redimensionnement de la zone.
        unsafe {
            let _ = SetWindowPos(
                h,
                None,
                0,
                0,
                380,
                new_h,
                windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(
                    SWP_NOMOVE.0
                        | SWP_NOACTIVATE.0
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER.0,
                ),
            );
            let _ = InvalidateRect(Some(h), None, false);
        }
        Ok(())
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
struct ZoneProvider {
    zone: SharedState,
}

impl IRawElementProviderSimple_Impl for ZoneProvider_Impl {
    fn ProviderOptions(&self) -> windows_core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _id: UIA_PATTERN_ID) -> windows_core::Result<IUnknown> {
        Err(windows_core::Error::empty())
    }
    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows_core::Result<VARIANT> {
        if propertyid == UIA_ControlTypePropertyId {
            Ok(VARIANT::from(UIA_WindowControlTypeId.0 as i32))
        } else if propertyid == UIA_NamePropertyId {
            Ok(VARIANT::from(self.zone.title.as_str()))
        } else {
            Ok(VARIANT::default())
        }
    }
    fn HostRawElementProvider(&self) -> windows_core::Result<IRawElementProviderSimple> {
        // SAFETY: hwnd valide.
        unsafe { UiaHostProviderFromHwnd(HWND(self.zone.hwnd as *mut c_void)) }
    }
}

impl IRawElementProviderFragment_Impl for ZoneProvider_Impl {
    fn Navigate(
        &self,
        dir: NavigateDirection,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        let root: IRawElementProviderFragmentRoot = self.to_interface();
        if dir == NavigateDirection_FirstChild && !self.zone.items.is_empty() {
            let p: IRawElementProviderFragment = ItemProvider {
                zone: self.zone.clone(),
                index: 0,
                parent: root,
            }
            .into();
            Ok(p)
        } else if dir == NavigateDirection_LastChild {
            let p: IRawElementProviderFragment = RollButtonProvider {
                zone: self.zone.clone(),
                parent: root,
            }
            .into();
            Ok(p)
        } else {
            Err(windows_core::Error::empty())
        }
    }
    fn GetRuntimeId(&self) -> windows_core::Result<*mut windows::Win32::System::Com::SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn BoundingRectangle(&self) -> windows_core::Result<UiaRect> {
        let mut r = RECT::default();
        // SAFETY: hwnd valide.
        unsafe {
            let _ = GetWindowRect(HWND(self.zone.hwnd as *mut c_void), &mut r);
        }
        Ok(UiaRect {
            left: r.left as f64,
            top: r.top as f64,
            width: (r.right - r.left) as f64,
            height: (r.bottom - r.top) as f64,
        })
    }
    fn GetEmbeddedFragmentRoots(
        &self,
    ) -> windows_core::Result<*mut windows::Win32::System::Com::SAFEARRAY> {
        Err(windows_core::Error::empty())
    }
    fn SetFocus(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> windows_core::Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for ZoneProvider_Impl {
    fn ElementProviderFromPoint(
        &self,
        _x: f64,
        _y: f64,
    ) -> windows_core::Result<IRawElementProviderFragment> {
        Err(windows_core::Error::empty())
    }
    fn GetFocus(&self) -> windows_core::Result<IRawElementProviderFragment> {
        Err(windows_core::Error::empty())
    }
}

struct GfxContext {
    d2d: ID2D1Factory,
    _dwrite: IDWriteFactory,
    wic: IWICImagingFactory,
    wall_rgba: Vec<u8>,
    wall_w: u32,
    wall_h: u32,
    title_fmt: IDWriteTextFormat,
    item_fmt: IDWriteTextFormat,
    zones: Vec<SharedState>,
    witness: HWND,
}

static mut GFX: Option<GfxContext> = None;

fn render_zone(hwnd: HWND, state: &SharedState) {
    let mut rc = RECT::default();
    // SAFETY: GetClientRect + rendu D2D software vers WIC puis BitBlt.
    unsafe {
        if GetClientRect(hwnd, &mut rc).is_err() {
            return;
        }
        let w = (rc.right - rc.left).max(1) as u32;
        let h = (rc.bottom - rc.top).max(1) as u32;
        let Some(ref gfx) = *std::ptr::addr_of!(GFX) else {
            return;
        };

        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        if let Ok(wic_bmp) =
            gfx.wic
                .CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)
        {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            if let Ok(rt) = gfx.d2d.CreateWicBitmapRenderTarget(&wic_bmp, &props) {
                let rt: ID2D1RenderTarget = rt.into();
                rt.BeginDraw();
                // Fond flouté partagé + grain 1,8 %
                let bmp_props = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: props.pixelFormat,
                    dpiX: 96.0,
                    dpiY: 96.0,
                };
                if let Ok(wall_bmp) = rt.CreateBitmap(
                    windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                        width: gfx.wall_w,
                        height: gfx.wall_h,
                    },
                    Some(gfx.wall_rgba.as_ptr() as *const c_void),
                    gfx.wall_w * 4,
                    &bmp_props,
                ) {
                    let dst = D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: w as f32,
                        bottom: h as f32,
                    };
                    rt.DrawBitmap(
                        &wall_bmp,
                        Some(&dst),
                        1.0,
                        windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
                // Voile sombre corps (68 %)
                let body_brush = rt
                    .CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.067,
                            g: 0.075,
                            b: 0.082,
                            a: 0.68,
                        },
                        None,
                    )
                    .ok();
                let header_brush = rt
                    .CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.067,
                            g: 0.075,
                            b: 0.082,
                            a: 0.82,
                        },
                        None,
                    )
                    .ok();
                let text_brush = rt
                    .CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.973,
                            g: 0.980,
                            b: 0.988,
                            a: 1.0,
                        },
                        None,
                    )
                    .ok();
                let sel_brush = rt
                    .CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.506,
                            g: 0.549,
                            b: 0.973,
                            a: 0.25,
                        },
                        None,
                    )
                    .ok();
                let accent_brush = rt
                    .CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.506,
                            g: 0.549,
                            b: 0.973,
                            a: 1.0,
                        },
                        None,
                    )
                    .ok();

                if let Some(ref b) = body_brush {
                    rt.FillRectangle(
                        &D2D_RECT_F {
                            left: 0.0,
                            top: 34.0,
                            right: w as f32,
                            bottom: h as f32,
                        },
                        b,
                    );
                }
                if let Some(ref b) = header_brush {
                    rt.FillRectangle(
                        &D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: w as f32,
                            bottom: 34.0,
                        },
                        b,
                    );
                }
                if let Some(ref b) = text_brush {
                    let tw = wide(&state.title);
                    rt.DrawText(
                        &tw[..tw.len() - 1],
                        &gfx.title_fmt,
                        &D2D_RECT_F {
                            left: 12.0,
                            top: 8.0,
                            right: w as f32 - 36.0,
                            bottom: 30.0,
                        },
                        b,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
                // Dessin des items (grille 4 colonnes)
                let sel = state.selected.lock().unwrap();
                for (i, label) in state.items.iter().enumerate() {
                    let col = (i % 4) as f32;
                    let row = (i / 4) as f32;
                    let ix = 8.0 + col * 88.0;
                    let iy = 42.0 + row * 84.0;
                    if iy > h as f32 {
                        break;
                    }
                    if sel.get(i).copied().unwrap_or(false) {
                        if let Some(ref sb) = sel_brush {
                            rt.FillRectangle(
                                &D2D_RECT_F {
                                    left: ix,
                                    top: iy,
                                    right: ix + 84.0,
                                    bottom: iy + 80.0,
                                },
                                sb,
                            );
                        }
                    }
                    if let Some(ref ab) = accent_brush {
                        rt.FillRectangle(
                            &D2D_RECT_F {
                                left: ix + 24.0,
                                top: iy + 8.0,
                                right: ix + 60.0,
                                bottom: iy + 44.0,
                            },
                            ab,
                        );
                    }
                    if let Some(ref tb) = text_brush {
                        let lw = wide(label);
                        rt.DrawText(
                            &lw[..lw.len() - 1],
                            &gfx.item_fmt,
                            &D2D_RECT_F {
                                left: ix + 2.0,
                                top: iy + 48.0,
                                right: ix + 82.0,
                                bottom: iy + 78.0,
                            },
                            tb,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
                        );
                    }
                }
                let _ = rt.EndDraw(None, None);
            }
            // Copie vers HDC via DIBSection
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            if wic_bmp
                .CopyPixels(std::ptr::null(), w * 4, &mut pixels)
                .is_ok()
            {
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w as i32,
                        biHeight: -(h as i32), // top-down
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mem_dc = CreateCompatibleDC(Some(hdc));
                let mut bits = null_mut();
                if let Ok(dib) =
                    CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                {
                    if !bits.is_null() {
                        std::ptr::copy_nonoverlapping(
                            pixels.as_ptr(),
                            bits as *mut u8,
                            pixels.len(),
                        );
                    }
                    let old = SelectObject(mem_dc, dib.into());
                    let _ = BitBlt(hdc, 0, 0, w as i32, h as i32, Some(mem_dc), 0, 0, SRCCOPY);
                    SelectObject(mem_dc, old);
                    let _ = DeleteObject(dib.into());
                }
                let _ = DeleteDC(mem_dc);
            }
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn above(a: HWND, b: HWND) -> bool {
    let mut h = b;
    loop {
        // SAFETY: parcours chaîne Z-order.
        h = unsafe { GetWindow(h, GW_HWNDPREV).unwrap_or_default() };
        if h.is_invalid() || h.0.is_null() {
            return false;
        }
        if h == a {
            return true;
        }
    }
}

fn settle_zones(raised: bool) {
    // SAFETY: appel sur le thread UI.
    unsafe {
        if let Some(ref gfx) = *std::ptr::addr_of!(GFX) {
            for z in &gfx.zones {
                let h = HWND(z.hwnd as *mut c_void);
                if !raised {
                    let _ = SetWindowPos(
                        h,
                        Some(HWND_NOTOPMOST),
                        0,
                        0,
                        0,
                        0,
                        windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(ORDER_FLAGS),
                    );
                }
                let after = if raised { HWND_TOPMOST } else { HWND_BOTTOM };
                let _ = SetWindowPos(
                    h,
                    Some(after),
                    0,
                    0,
                    0,
                    0,
                    windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(ORDER_FLAGS),
                );
            }
        }
    }
}

unsafe extern "system" fn zone_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_GETOBJECT => {
            if lparam.0 == -25 {
                // SAFETY: lecture état zone.
                if let Some(gfx) = unsafe { &*std::ptr::addr_of!(GFX) } {
                    if let Some(z) = gfx.zones.iter().find(|z| z.hwnd == hwnd.0 as isize) {
                        let prov: IRawElementProviderSimple =
                            ZoneProvider { zone: z.clone() }.into();
                        return unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &prov) };
                    }
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            // SAFETY: lecture état zone sur thread UI.
            if let Some(gfx) = unsafe { &*std::ptr::addr_of!(GFX) } {
                if let Some(z) = gfx.zones.iter().find(|z| z.hwnd == hwnd.0 as isize) {
                    render_zone(hwnd, z);
                    return LRESULT(0);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER => {
            let host = desktop_host();
            // SAFETY: lecture witness.
            if let Some(gfx) = unsafe { &*std::ptr::addr_of!(GFX) } {
                if !host.is_invalid() && !host.0.is_null() {
                    let up = above(host, gfx.witness);
                    settle_zones(up);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE | WM_DESTROY => {
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn run_poc1(_config_dir: &str) {
    // SAFETY: init COM + D2D + DirectWrite + WIC + 10 fenêtres Enclave.Zone.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d2d: ID2D1Factory =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).expect("d2d");
        let dwrite: IDWriteFactory =
            DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).expect("dwrite");
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).expect("wic");

        let fr = wide("fr-FR");
        let segoe = wide("Segoe UI");
        let title_fmt = dwrite
            .CreateTextFormat(
                PCWSTR(segoe.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                13.0,
                PCWSTR(fr.as_ptr()),
            )
            .expect("title_fmt");
        let item_fmt = dwrite
            .CreateTextFormat(
                PCWSTR(segoe.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.5,
                PCWSTR(fr.as_ptr()),
            )
            .expect("item_fmt");
        let _ = item_fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);

        let wall_w = 240u32;
        let wall_h = 135u32;
        let wall_rgba = build_shared_wallpaper_rgba(wall_w, wall_h);

        let cls = wide("Enclave.Zone");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(zone_wnd_proc),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let witness_title = wide("Enclave.Temoin");
        let witness = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(cls.as_ptr()),
            PCWSTR(witness_title.as_ptr()),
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
        let _ = SetWindowPos(
            witness,
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(ORDER_FLAGS),
        );

        GFX = Some(GfxContext {
            d2d,
            _dwrite: dwrite,
            wic,
            wall_rgba,
            wall_w,
            wall_h,
            title_fmt,
            item_fmt,
            zones: Vec::new(),
            witness,
        });

        let mut zones_created = Vec::new();
        for i in 0..10 {
            let title = format!("Zone {}", i + 1);
            let tw = wide(&title);
            let col = (i % 5) as i32;
            let row = (i / 5) as i32;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PCWSTR(cls.as_ptr()),
                PCWSTR(tw.as_ptr()),
                WS_POPUP,
                20 + col * 370,
                20 + row * 340,
                360,
                320,
                None,
                None,
                None,
                None,
            )
            .expect("create zone");
            let round: i32 = 2;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(DWMWA_WINDOW_CORNER_PREFERENCE as i32),
                &round as *const _ as *const c_void,
                4,
            );
            if i == 0 {
                let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            }
            let items: Vec<String> = (0..20)
                .map(|k| format!("Fichier {}-{}", i + 1, k + 1))
                .collect();
            zones_created.push(SharedState {
                title,
                items,
                selected: Arc::new(Mutex::new(vec![false; 20])),
                collapsed: Arc::new(Mutex::new(false)),
                hwnd: hwnd.0 as isize,
            });
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        if let Some(ref mut gfx) = *std::ptr::addr_of_mut!(GFX) {
            gfx.zones = zones_created;
            if let Some(first) = gfx.zones.first() {
                SetTimer(Some(HWND(first.hwnd as *mut c_void)), 1, 2000, None);
            }
        }
        settle_zones(false);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(gfx) = (*std::ptr::addr_of_mut!(GFX)).take() {
            for z in gfx.zones {
                let _ = DestroyWindow(HWND(z.hwnd as *mut c_void));
            }
            let _ = DestroyWindow(gfx.witness);
        }
        let _ = (
            OBJECT_ROOT,
            COLORREF(0),
            GetDC,
            ReleaseDC,
            SetWinEventHook,
            UnhookWinEvent,
            GetWindowThreadProcessId,
            GetWindowLongPtrW,
            SetWindowLongPtrW,
            IsWindow,
            ID2D1Bitmap::IID,
            IWICBitmap::IID,
        );
        CoUninitialize();
    }
}
