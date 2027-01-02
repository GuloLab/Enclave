//! Moteur partagé Direct2D / DirectWrite / WIC software (compatible `<VGpu>Disable</VGpu>`).
//! Une seule instance par processus ; chaque fenêtre détient un tampon WIC `Surface` présenté
//! via `CreateDIBSection` + `BitBlt` (avec recadrage sale optionnel).

use std::collections::HashMap;
use std::ffi::c_void;

use enclave_core::{BoxRect, Monitor, Zone};
use enclave_shell::{BlurredWall, IconRgba};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Factory, ID2D1RenderTarget, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, HDC, SRCCOPY, SelectObject,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory,
    WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{Interface, PCWSTR};

use crate::theme::{GLYPH_PRIVATE, Palette, Rgba, zone_tint_color};

pub struct D2dEngine {
    pub d2d: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub wic: IWICImagingFactory,
    pub dashed_stroke: Option<ID2D1StrokeStyle>,
}

impl D2dEngine {
    pub fn new() -> windows_core::Result<Self> {
        // SAFETY: création des factories D2D/DirectWrite/WIC (thread STA unique).
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let props = D2D1_STROKE_STYLE_PROPERTIES {
                dashStyle: windows::Win32::Graphics::Direct2D::D2D1_DASH_STYLE_DASH,
                ..Default::default()
            };
            let dashed_stroke = d2d.CreateStrokeStyle(&props, None).ok();
            Ok(Self {
                d2d,
                dwrite,
                wic,
                dashed_stroke,
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_format(
        &self,
        family: &str,
        size: f32,
        bold: bool,
        italic: bool,
        wrap: bool,
        h_align: i32,
        v_center: bool,
    ) -> windows_core::Result<IDWriteTextFormat> {
        let fam_w: Vec<u16> = family.encode_utf16().chain([0]).collect();
        let loc_w: Vec<u16> = "fr-FR".encode_utf16().chain([0]).collect();
        let weight = if bold {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        };
        let style = if italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        // SAFETY: factories et chaînes valides.
        unsafe {
            let fmt = self.dwrite.CreateTextFormat(
                PCWSTR(fam_w.as_ptr()),
                None,
                weight,
                style,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(loc_w.as_ptr()),
            )?;
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            let _ = fmt.SetTextAlignment(match h_align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            });
            let _ = fmt.SetParagraphAlignment(if v_center {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            });
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let _ = fmt.SetTrimming(&trimming, Some(&ellipsis));
            }
            Ok(fmt)
        }
    }

    pub fn text_layout(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        max_w: f32,
        max_h: f32,
    ) -> windows_core::Result<IDWriteTextLayout> {
        let w: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: `w` valide pendant CreateTextLayout.
        unsafe {
            self.dwrite
                .CreateTextLayout(&w, fmt, max_w.max(1.0), max_h.max(1.0))
        }
    }

    pub fn bitmap_from_bgra(
        &self,
        rt: &ID2D1RenderTarget,
        w: u32,
        h: u32,
        bgra: &[u8],
    ) -> windows_core::Result<ID2D1Bitmap> {
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let sz = windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
            width: w.max(1),
            height: h.max(1),
        };
        // SAFETY: `bgra` doit contenir au moins `w * h * 4` octets.
        unsafe { rt.CreateBitmap(sz, Some(bgra.as_ptr() as *const c_void), w * 4, &props) }
    }

    pub fn bitmap_from_icon(
        &self,
        rt: &ID2D1RenderTarget,
        icon: &IconRgba,
    ) -> windows_core::Result<ID2D1Bitmap> {
        self.bitmap_from_bgra(rt, icon.w, icon.h, &icon.bgra)
    }
}

/// Tampon logiciel WIC + render target D2D réutilisable d'une fenêtre.
pub struct Surface {
    pub w: u32,
    pub h: u32,
    pub wic_bmp: IWICBitmap,
    pub rt: ID2D1RenderTarget,
    stride: usize,
    pixels: Vec<u8>,
}

impl Surface {
    pub fn new(engine: &D2dEngine, w: u32, h: u32) -> windows_core::Result<Self> {
        let w = w.max(1);
        let h = h.max(1);
        // SAFETY: création bitmap WIC 32bpp PBGRA + render target logiciel D2D.
        unsafe {
            let wic_bmp = engine.wic.CreateBitmap(
                w,
                h,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )?;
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
            let rt = engine.d2d.CreateWicBitmapRenderTarget(&wic_bmp, &props)?;
            let stride = (w * 4) as usize;
            Ok(Self {
                w,
                h,
                wic_bmp,
                rt,
                stride,
                pixels: vec![0u8; stride * h as usize],
            })
        }
    }

    pub fn ensure_size(&mut self, engine: &D2dEngine, w: u32, h: u32) -> windows_core::Result<()> {
        let w = w.max(1);
        let h = h.max(1);
        if self.w != w || self.h != h {
            *self = Self::new(engine, w, h)?;
        }
        Ok(())
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn copy_out(&mut self) -> windows_core::Result<&[u8]> {
        let rect = windows::Win32::Graphics::Imaging::WICRect {
            X: 0,
            Y: 0,
            Width: self.w as i32,
            Height: self.h as i32,
        };
        // SAFETY: copie des pixels WIC dans `self.pixels`.
        unsafe {
            self.wic_bmp
                .CopyPixels(&rect, self.stride as u32, &mut self.pixels)?;
        }
        Ok(&self.pixels)
    }

    /// Copie le tampon dans le DC cible (zone sale optionnelle).
    pub fn present(&mut self, hdc: HDC, dirty: Option<RECT>) -> windows_core::Result<()> {
        let _ = self.copy_out()?;
        let (dx, dy, dw, dh) = match dirty {
            Some(r) => {
                let x = r.left.clamp(0, self.w as i32);
                let y = r.top.clamp(0, self.h as i32);
                let rgt = r.right.clamp(x, self.w as i32);
                let btm = r.bottom.clamp(y, self.h as i32);
                (x, y, rgt - x, btm - y)
            }
            None => (0, 0, self.w as i32, self.h as i32),
        };
        if dw <= 0 || dh <= 0 {
            return Ok(());
        }
        // SAFETY: création DIB section temporaire, copie des pixels et BitBlt sur `hdc`.
        unsafe {
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: self.w as i32,
                    biHeight: -(self.h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            if !bits.is_null() {
                std::ptr::copy_nonoverlapping(
                    self.pixels.as_ptr(),
                    bits as *mut u8,
                    self.pixels.len(),
                );
            }
            let mem = CreateCompatibleDC(Some(hdc));
            let old = SelectObject(mem, dib.into());
            let _ = BitBlt(hdc, dx, dy, dw, dh, Some(mem), dx, dy, SRCCOPY);
            SelectObject(mem, old);
            let _ = DeleteDC(mem);
            let _ = DeleteObject(dib.into());
        }
        Ok(())
    }
}

pub fn fill_rect(rt: &ID2D1RenderTarget, r: D2D_RECT_F, color: Rgba) {
    // SAFETY: brush temporaire valide pour le draw.
    unsafe {
        if let Ok(b) = rt.CreateSolidColorBrush(&color.to_d2d(), None) {
            rt.FillRectangle(&r, &b);
        }
    }
}

pub fn draw_rect(rt: &ID2D1RenderTarget, r: D2D_RECT_F, color: Rgba, stroke: f32) {
    // SAFETY: brush temporaire valide pour le draw.
    unsafe {
        if let Ok(b) = rt.CreateSolidColorBrush(&color.to_d2d(), None) {
            rt.DrawRectangle(&r, &b, stroke, None);
        }
    }
}

pub fn draw_rect_dashed(
    rt: &ID2D1RenderTarget,
    r: D2D_RECT_F,
    color: Rgba,
    stroke: f32,
    style: Option<&ID2D1StrokeStyle>,
) {
    // SAFETY: brush et style valides.
    unsafe {
        if let Ok(b) = rt.CreateSolidColorBrush(&color.to_d2d(), None) {
            rt.DrawRectangle(&r, &b, stroke, style);
        }
    }
}

pub fn fill_round_rect(rt: &ID2D1RenderTarget, r: D2D_RECT_F, rad: f32, color: Rgba) {
    let rr = D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: rad,
        radiusY: rad,
    };
    // SAFETY: brush temporaire valide.
    unsafe {
        if let Ok(b) = rt.CreateSolidColorBrush(&color.to_d2d(), None) {
            rt.FillRoundedRectangle(&rr, &b);
        }
    }
}

pub fn draw_round_rect(
    rt: &ID2D1RenderTarget,
    r: D2D_RECT_F,
    rad: f32,
    color: Rgba,
    stroke: f32,
    style: Option<&ID2D1StrokeStyle>,
) {
    let rr = D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: rad,
        radiusY: rad,
    };
    // SAFETY: brush temporaire valide.
    unsafe {
        if let Ok(b) = rt.CreateSolidColorBrush(&color.to_d2d(), None) {
            rt.DrawRoundedRectangle(&rr, &b, stroke, style);
        }
    }
}

pub fn draw_line(
    rt: &ID2D1RenderTarget,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Rgba,
    stroke: f32,
) {
    let half = (stroke * 0.5).max(0.5);
    let r = if (y1 - y0).abs() <= (x1 - x0).abs() {
        D2D_RECT_F {
            left: x0.min(x1),
            top: y0 - half,
            right: x0.max(x1),
            bottom: y0 + half,
        }
    } else {
        D2D_RECT_F {
            left: x0 - half,
            top: y0.min(y1),
            right: x0 + half,
            bottom: y0.max(y1),
        }
    };
    fill_rect(rt, r, color);
}

pub fn draw_text(
    rt: &ID2D1RenderTarget,
    text: &str,
    fmt: &IDWriteTextFormat,
    r: D2D_RECT_F,
    color: Rgba,
) {
    let w: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: `w` et `fmt` valides.
    unsafe {
        if let Ok(b) = rt.CreateSolidColorBrush(&color.to_d2d(), None) {
            rt.DrawText(
                &w,
                fmt,
                &r,
                &b,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                Default::default(),
            );
        }
    }
}

/// Dessine la tranche du fond d'écran flouté alignée sur les coordonnées écran de la fenêtre.
pub fn draw_wall_slice(
    engine: &D2dEngine,
    rt: &ID2D1RenderTarget,
    wall: &BlurredWall,
    monitor_bounds: BoxRect,
    win_rect: BoxRect,
    dst: D2D_RECT_F,
) {
    let Ok(bmp) = engine.bitmap_from_bgra(rt, wall.w, wall.h, &wall.bgra) else {
        return;
    };
    let sx = wall.w as f64 / monitor_bounds.w.max(1.0);
    let sy = wall.h as f64 / monitor_bounds.h.max(1.0);
    let src = D2D_RECT_F {
        left: ((win_rect.x - monitor_bounds.x) * sx).clamp(0.0, wall.w as f64) as f32,
        top: ((win_rect.y - monitor_bounds.y) * sy).clamp(0.0, wall.h as f64) as f32,
        right: ((win_rect.right() - monitor_bounds.x) * sx).clamp(0.0, wall.w as f64) as f32,
        bottom: ((win_rect.bottom() - monitor_bounds.y) * sy).clamp(0.0, wall.h as f64) as f32,
    };
    // SAFETY: `bmp` valide pendant DrawBitmap.
    unsafe {
        rt.DrawBitmap(
            &bmp,
            Some(&dst),
            1.0,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            Some(&src),
        );
    }
    let _ = Interface::cast::<windows_core::IUnknown>(&bmp);
}

/// Port fidèle de `UI/Miniature.cs` : rend un aperçu de disposition des zones dans un tampon BGRA.
/// Les noms des zones discrètes (`private == true`) sont masqués et remplacés par l'œil barré `\u{ED1A}`.
pub fn draw_miniature(
    engine: &D2dEngine,
    zones: &[Zone],
    monitors: &[Monitor],
    walls: &HashMap<String, BlurredWall>,
    width: u32,
    height: u32,
    pal: &Palette,
) -> windows_core::Result<Vec<u8>> {
    let mut surface = Surface::new(engine, width, height)?;
    let fmt = engine.text_format("Segoe UI", 10.0, true, false, false, 0, true)?;
    let icon_fmt = engine.text_format("Segoe Fluent Icons", 10.0, false, false, false, 0, true)?;

    let bounds = if monitors.is_empty() {
        BoxRect::new(0.0, 0.0, 1920.0, 1080.0)
    } else {
        let mut x0 = f64::MAX;
        let mut y0 = f64::MAX;
        let mut x1 = f64::MIN;
        let mut y1 = f64::MIN;
        for m in monitors {
            x0 = x0.min(m.bounds.x);
            y0 = y0.min(m.bounds.y);
            x1 = x1.max(m.bounds.right());
            y1 = y1.max(m.bounds.bottom());
        }
        BoxRect::new(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
    };

    let scale = ((width as f64 - 8.0) / bounds.w)
        .min((height as f64 - 8.0) / bounds.h)
        .max(0.01);
    let ox = (width as f64 - bounds.w * scale) / 2.0;
    let oy = (height as f64 - bounds.h * scale) / 2.0;
    let map_rect = |r: BoxRect| D2D_RECT_F {
        left: (ox + (r.x - bounds.x) * scale) as f32,
        top: (oy + (r.y - bounds.y) * scale) as f32,
        right: (ox + (r.right() - bounds.x) * scale) as f32,
        bottom: (oy + (r.bottom() - bounds.y) * scale) as f32,
    };

    let placements = enclave_core::Layout::place(zones, monitors);
    let rt = &surface.rt;
    // SAFETY: BeginDraw/EndDraw appariés sur render target logiciel.
    unsafe {
        rt.BeginDraw();
        rt.Clear(Some(&pal.card.to_d2d()));

        for m in monitors {
            let mr = map_rect(m.bounds);
            if let Some(wall) = walls.get(&m.id)
                && let Ok(bmp) = engine.bitmap_from_bgra(rt, wall.w, wall.h, &wall.bgra)
            {
                rt.DrawBitmap(
                    &bmp,
                    Some(&mr),
                    0.85,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            } else {
                fill_rect(rt, mr, pal.window);
            }
            draw_rect(rt, mr, pal.border, 1.0);
        }

        for z in zones {
            let Some(p) = placements.get(&z.id) else {
                continue;
            };
            let mon_scale = monitors
                .iter()
                .find(|m| m.id == z.monitor_id)
                .map(|m| m.scale)
                .unwrap_or(1.0);
            let vis = enclave_core::Layout::visible(
                z,
                p.rect,
                mon_scale,
                z.collapsed || p.forced_collapsed,
            );
            let zr = map_rect(vis);
            fill_round_rect(rt, zr, 3.0, pal.zone_body_scrim);
            if let Some(tint) = z.tint.as_deref().and_then(|n| zone_tint_color(n, pal.dark)) {
                fill_round_rect(rt, zr, 3.0, tint.mul_alpha(0.18));
            }
            let border_col = if z.is_inbox {
                Rgba::rgb(0xFB, 0xBF, 0x24)
            } else if let Some(tint) = z.tint.as_deref().and_then(|n| zone_tint_color(n, pal.dark))
            {
                tint
            } else {
                pal.zone_active_border
            };
            if z.private {
                draw_round_rect(rt, zr, 3.0, border_col, 1.2, engine.dashed_stroke.as_ref());
            } else {
                draw_round_rect(rt, zr, 3.0, border_col, 1.0, None);
            }
            if zr.right - zr.left > 24.0 && zr.bottom - zr.top > 12.0 {
                let inner = D2D_RECT_F {
                    left: zr.left + 4.0,
                    top: zr.top + 1.0,
                    right: zr.right - 4.0,
                    bottom: (zr.top + 15.0).min(zr.bottom),
                };
                if z.private {
                    // Jamais de nom en clair pour une zone discrète.
                    draw_text(rt, GLYPH_PRIVATE, &icon_fmt, inner, pal.text);
                } else {
                    draw_text(rt, &z.title, &fmt, inner, pal.text);
                }
            }
        }
        let _ = rt.EndDraw(None, None);
    }

    Ok(surface.copy_out()?.to_vec())
}
