//! Lecture des écrans (`EnumDisplayDevicesW` pour parité ID avec `.NET`) et fond d'écran flouté
//! partagé par moniteur avec grain anti-banding 1,8 % (`Size.ZoneNoiseOpacity`).

use std::collections::HashMap;
use std::path::Path;

use enclave_core::{BoxRect, Monitor};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
    MONITORINFOEXW,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapInterpolationModeLinear, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::core::{BOOL, PCWSTR};

use crate::native::wide;

const K: f64 = 8.0;
const NOISE_AMPLITUDE: i32 = 18; // 1.8%

/// Copie réduite à `1/8`, floutée et grainée (BGRA pré-multiplié), partagée entre toutes les zones d'un écran.
#[derive(Debug, Clone)]
pub struct BlurredWall {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

pub struct Screens;

impl Screens {
    /// Identique à `Screens.cs` : utilise `EnumDisplayDevicesW(..., EDD_GET_DEVICE_INTERFACE_NAME = 1)`.
    pub fn read() -> Vec<Monitor> {
        unsafe extern "system" fn cb(hm: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
            // SAFETY: `l` pointe vers le `Vec<Monitor>` vivant pendant EnumDisplayMonitors.
            let list = unsafe { &mut *(l.0 as *mut Vec<Monitor>) };
            let mut info = MONITORINFOEXW {
                monitorInfo: windows::Win32::Graphics::Gdi::MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32,
                    ..Default::default()
                },
                ..Default::default()
            };
            // SAFETY: `info` initialisé avec cbSize.
            if !unsafe { GetMonitorInfoW(hm, &mut info as *mut _ as *mut _).as_bool() } {
                return BOOL(1);
            }
            let dev_name_end = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let dev_name = String::from_utf16_lossy(&info.szDevice[..dev_name_end]);
            let mut dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            // SAFETY: EDD_GET_DEVICE_INTERFACE_NAME = 1 pour parité exacte avec Screens.cs.
            let got_dev = unsafe {
                EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut dd, 1).as_bool()
            };
            let id_end = dd
                .DeviceID
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(dd.DeviceID.len());
            let dev_id = String::from_utf16_lossy(&dd.DeviceID[..id_end]);
            let mut id = if got_dev && !dev_id.is_empty() {
                dev_id
            } else {
                dev_name
            };
            while list.iter().any(|m| m.id == id) {
                id.push('+');
            }
            let mut dpix = 96u32;
            let mut dpiy = 96u32;
            // SAFETY: lecture DPI effectif par moniteur.
            if unsafe { GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &mut dpix, &mut dpiy) }.is_err() {
                dpix = 96;
            }
            let mr = info.monitorInfo.rcMonitor;
            let wr = info.monitorInfo.rcWork;
            list.push(Monitor {
                id,
                bounds: BoxRect::new(
                    mr.left as f64,
                    mr.top as f64,
                    (mr.right - mr.left) as f64,
                    (mr.bottom - mr.top) as f64,
                ),
                work: BoxRect::new(
                    wr.left as f64,
                    wr.top as f64,
                    (wr.right - wr.left) as f64,
                    (wr.bottom - wr.top) as f64,
                ),
                scale: dpix as f64 / 96.0,
                primary: (info.monitorInfo.dwFlags & 1) != 0,
            });
            BOOL(1)
        }
        let mut list = Vec::new();
        // SAFETY: EnumDisplayMonitors est synchrone.
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut list as *mut _ as isize));
        }
        list
    }
}

pub struct Wallpaper;

impl Wallpaper {
    /// À appeler hors du thread UI. Lit le fond de chaque écran, le réduit à `1/8`, le floute et applique le grain 1,8 %.
    pub fn read(monitors: &[Monitor]) -> HashMap<String, BlurredWall> {
        let mut result = HashMap::new();
        // SAFETY: init COM STA temporaire si ce thread ne l'a pas encore fait.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let wp: Option<IDesktopWallpaper> =
            unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok() };
        let wic: Option<IWICImagingFactory> =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() };

        let (mut back_r, mut back_g, mut back_b) = (17u8, 19u8, 21u8);
        if let Some(ref w) = wp {
            // SAFETY: lecture couleur de fond (COLORREF = 0x00BBGGRR).
            if let Ok(col) = unsafe { w.GetBackgroundColor() } {
                back_r = (col.0 & 0xFF) as u8;
                back_g = ((col.0 >> 8) & 0xFF) as u8;
                back_b = ((col.0 >> 16) & 0xFF) as u8;
            }
        }

        for m in monitors {
            let path = wp.as_ref().and_then(|w| {
                let id_w = wide(&m.id);
                let p = unsafe { w.GetWallpaper(PCWSTR(id_w.as_ptr())).ok() }
                    .and_then(pwstr_to_string_free)
                    .filter(|s| !s.is_empty());
                p.or_else(|| {
                    unsafe { w.GetWallpaper(PCWSTR::null()).ok() }
                        .and_then(pwstr_to_string_free)
                        .filter(|s| !s.is_empty())
                })
            });
            let w = (m.bounds.w / K).ceil().max(1.0) as u32;
            let h = (m.bounds.h / K).ceil().max(1.0) as u32;
            let wall = path
                .as_deref()
                .filter(|p| Path::new(p).is_file())
                .and_then(|p| wic.as_ref().and_then(|f| decode_and_scale(f, p, w, h)))
                .map(|mut px| {
                    box_blur_3x(&mut px, w, h, 3);
                    apply_grain(&mut px);
                    BlurredWall { w, h, bgra: px }
                })
                .unwrap_or_else(|| solid_with_grain(w, h, back_r, back_g, back_b));
            result.insert(m.id.clone(), wall);
        }

        // SAFETY: symétrique à CoInitializeEx.
        unsafe {
            CoUninitialize();
        }
        result
    }

    /// Crée un fond uni flouté + grain 1,8 % (utile en fallback ou en test).
    pub fn solid(w: u32, h: u32, r: u8, g: u8, b: u8) -> BlurredWall {
        solid_with_grain(w, h, r, g, b)
    }
}

fn pwstr_to_string_free(p: windows::core::PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: chaîne retournée par COM (CoTaskMemAlloc), libérée ci-dessous.
    let s = unsafe { p.to_string().ok() };
    unsafe {
        CoTaskMemFree(Some(p.0 as *const std::ffi::c_void));
    }
    s
}

fn decode_and_scale(wic: &IWICImagingFactory, path: &str, w: u32, h: u32) -> Option<Vec<u8>> {
    let pw = wide(path);
    // SAFETY: décodage WIC en mémoire, mise à l'échelle linéaire et conversion BGRA pré-multiplié.
    unsafe {
        let dec = wic
            .CreateDecoderFromFilename(
                PCWSTR(pw.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )
            .ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, w, h, WICBitmapInterpolationModeLinear)
            .ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            windows::Win32::Graphics::Imaging::WICBitmapDitherTypeNone,
            None,
            0.0,
            windows::Win32::Graphics::Imaging::WICBitmapPaletteTypeCustom,
        )
        .ok()?;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut buf).ok()?;
        Some(buf)
    }
}

/// Flou séparable 3 passes (approximation gaussienne rapide, zéro dépendance GPU).
fn box_blur_3x(buf: &mut [u8], w: u32, h: u32, radius: usize) {
    let (w, h) = (w as usize, h as usize);
    if w == 0 || h == 0 || radius == 0 {
        return;
    }
    let mut tmp = vec![0u8; buf.len()];
    let r = radius as isize;
    for _ in 0..3 {
        // Passe horizontale
        for y in 0..h {
            for x in 0..w {
                let mut sums = [0u32; 3];
                let mut cnt = 0u32;
                for dx in -r..=r {
                    let nx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                    let idx = (y * w + nx) * 4;
                    sums[0] += buf[idx] as u32;
                    sums[1] += buf[idx + 1] as u32;
                    sums[2] += buf[idx + 2] as u32;
                    cnt += 1;
                }
                let out = (y * w + x) * 4;
                tmp[out] = (sums[0] / cnt) as u8;
                tmp[out + 1] = (sums[1] / cnt) as u8;
                tmp[out + 2] = (sums[2] / cnt) as u8;
                tmp[out + 3] = 255;
            }
        }
        // Passe verticale
        for y in 0..h {
            for x in 0..w {
                let mut sums = [0u32; 3];
                let mut cnt = 0u32;
                for dy in -r..=r {
                    let ny = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                    let idx = (ny * w + x) * 4;
                    sums[0] += tmp[idx] as u32;
                    sums[1] += tmp[idx + 1] as u32;
                    sums[2] += tmp[idx + 2] as u32;
                    cnt += 1;
                }
                let out = (y * w + x) * 4;
                buf[out] = (sums[0] / cnt) as u8;
                buf[out + 1] = (sums[1] / cnt) as u8;
                buf[out + 2] = (sums[2] / cnt) as u8;
                buf[out + 3] = 255;
            }
        }
    }
}

/// Applique le grain anti-banding `1,8 %` (`Size.ZoneNoiseOpacity = 0.018`).
fn apply_grain(buf: &mut [u8]) {
    let mut seed: u32 = 0x5EED_CAFE;
    for px in buf.as_chunks_mut::<4>().0 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let n = (((seed >> 24) as i32) - 128) * NOISE_AMPLITUDE / 1000;
        px[0] = (px[0] as i32 + n).clamp(0, 255) as u8;
        px[1] = (px[1] as i32 + n).clamp(0, 255) as u8;
        px[2] = (px[2] as i32 + n).clamp(0, 255) as u8;
        px[3] = 255;
    }
}

fn solid_with_grain(w: u32, h: u32, r: u8, g: u8, b: u8) -> BlurredWall {
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    for px in bgra.as_chunks_mut::<4>().0 {
        px[0] = b;
        px[1] = g;
        px[2] = r;
        px[3] = 255;
    }
    apply_grain(&mut bgra);
    BlurredWall { w, h, bgra }
}
