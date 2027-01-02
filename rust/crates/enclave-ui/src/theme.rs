//! Tokens visuels exacts issus de `assets/ThemeTokens.xaml` (Sombre / Clair / Contraste élevé),
//! lecture des préférences Windows, 8 teintes de zone et validation de police de titre.

use enclave_core::{Settings, ThemeChoice, TitleAlign};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW,
    COLOR_WINDOWFRAME, COLOR_WINDOWTEXT, GetSysColor,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::PCWSTR;

/// Couleur ARGB 8 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn mul_alpha(self, factor: f32) -> Self {
        Self {
            a: ((self.a as f32) * factor.clamp(0.0, 1.0)).round() as u8,
            ..self
        }
    }

    pub const fn to_d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r as f32 / 255.0,
            g: self.g as f32 / 255.0,
            b: self.b as f32 / 255.0,
            a: self.a as f32 / 255.0,
        }
    }

    pub const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    pub fn from_colorref(cr: u32) -> Self {
        Self::rgb(
            (cr & 0xFF) as u8,
            ((cr >> 8) & 0xFF) as u8,
            ((cr >> 16) & 0xFF) as u8,
        )
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().trim_start_matches('#');
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let a = u8::from_str_radix(&s[0..2], 16).ok()?;
                let r = u8::from_str_radix(&s[2..4], 16).ok()?;
                let g = u8::from_str_radix(&s[4..6], 16).ok()?;
                let b = u8::from_str_radix(&s[6..8], 16).ok()?;
                Some(Self::argb(a, r, g, b))
            }
            _ => None,
        }
    }
}

/// Les 8 teintes encadrées personnalisables par zone (`assets/ThemeTokens.xaml`).
pub const ZONE_TINT_NAMES: &[&str] = &[
    "Graphite",
    "Indigo",
    "Teal",
    "SlateBlue",
    "Emerald",
    "Amber",
    "Plum",
    "Terracotta",
];

pub fn zone_tint_color(name: &str, dark: bool) -> Option<Rgba> {
    let hex = match (name, dark) {
        ("Graphite", true) => "#64748B",
        ("Graphite", false) => "#475569",
        ("Indigo", true) => "#818CF8",
        ("Indigo", false) => "#4F46E5",
        ("Teal", true) => "#2DD4BF",
        ("Teal", false) => "#0F766E",
        ("SlateBlue", true) => "#60A5FA",
        ("SlateBlue", false) => "#2563EB",
        ("Emerald", true) => "#34D399",
        ("Emerald", false) => "#059669",
        ("Amber", true) => "#FBBF24",
        ("Amber", false) => "#B45309",
        ("Plum", true) => "#C084FC",
        ("Plum", false) => "#7E22CE",
        ("Terracotta", true) => "#FB923C",
        ("Terracotta", false) => "#C2410C",
        _ => return None,
    };
    Rgba::from_hex(hex)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub high_contrast: bool,
    pub accent: Rgba,
    pub accent_text: Rgba,
    pub accent_hover: Rgba,
    pub accent_primary_fill: Rgba,
    pub on_accent: Rgba,
    pub window: Rgba,
    pub nav: Rgba,
    pub nav_selected: Rgba,
    pub card: Rgba,
    pub border: Rgba,
    pub divider: Rgba,
    pub subtle: Rgba,
    pub control_border: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub disabled: Rgba,
    pub ok: Rgba,
    pub ok_fill: Rgba,
    pub warning: Rgba,
    pub warning_fill: Rgba,
    pub danger: Rgba,
    pub danger_fill: Rgba,
    pub zone_body_scrim: Rgba,
    pub zone_header_scrim: Rgba,
    pub zone_outer_border: Rgba,
    pub zone_inner_highlight: Rgba,
    pub zone_active_border: Rgba,
    pub zone_muted: Rgba,
    pub zone_accent_text: Rgba,
    pub zone_selection_fill: Rgba,
    pub zone_hover_fill: Rgba,
    pub zone_drop_fill: Rgba,
    pub zone_snap_guide: Rgba,
    pub icon_label_shadow: Rgba,
    pub filter_bar_fill: Rgba,
    pub match_highlight_fill: Rgba,
    pub zone_line_px: f32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            high_contrast: false,
            accent: Rgba::rgb(0x63, 0x66, 0xF1),
            accent_text: Rgba::rgb(0x81, 0x8C, 0xF8),
            accent_hover: Rgba::rgb(0x93, 0x9D, 0xF9),
            accent_primary_fill: Rgba::rgb(0x4F, 0x46, 0xE5),
            on_accent: Rgba::rgb(0x11, 0x13, 0x15),
            window: Rgba::rgb(0x11, 0x13, 0x15),
            nav: Rgba::rgb(0x14, 0x17, 0x1B),
            nav_selected: Rgba::rgb(0x1E, 0x22, 0x33),
            card: Rgba::rgb(0x17, 0x1B, 0x20),
            border: Rgba::rgb(0x25, 0x2D, 0x36),
            divider: Rgba::rgb(0x20, 0x27, 0x30),
            subtle: Rgba::rgb(0x1E, 0x24, 0x2B),
            control_border: Rgba::rgb(0x30, 0x3A, 0x46),
            text: Rgba::rgb(0xF8, 0xFA, 0xFC),
            muted: Rgba::rgb(0x94, 0xA3, 0xB8),
            disabled: Rgba::rgb(0x64, 0x74, 0x8B),
            ok: Rgba::rgb(0x34, 0xD3, 0x99),
            ok_fill: Rgba::rgb(0x12, 0x36, 0x2A),
            warning: Rgba::rgb(0xFD, 0xE0, 0x47),
            warning_fill: Rgba::rgb(0x3B, 0x31, 0x16),
            danger: Rgba::rgb(0xFC, 0xA5, 0xA5),
            danger_fill: Rgba::rgb(0x3F, 0x1D, 0x21),
            zone_body_scrim: Rgba::argb(0xAD, 0x11, 0x13, 0x15),
            zone_header_scrim: Rgba::argb(0xD1, 0x11, 0x13, 0x15),
            zone_outer_border: Rgba::argb(0x73, 0x00, 0x00, 0x00),
            zone_inner_highlight: Rgba::argb(0x1A, 0xFF, 0xFF, 0xFF),
            zone_active_border: Rgba::rgb(0x81, 0x8C, 0xF8),
            zone_muted: Rgba::rgb(0xE2, 0xE8, 0xF0),
            zone_accent_text: Rgba::rgb(0xA5, 0xB4, 0xFC),
            zone_selection_fill: Rgba::argb(0x33, 0x81, 0x8C, 0xF8),
            zone_hover_fill: Rgba::argb(0x14, 0xFF, 0xFF, 0xFF),
            zone_drop_fill: Rgba::argb(0x38, 0x63, 0x66, 0xF1),
            zone_snap_guide: Rgba::rgb(0x81, 0x8C, 0xF8),
            icon_label_shadow: Rgba::argb(0xD9, 0x00, 0x00, 0x00),
            filter_bar_fill: Rgba::argb(0xE6, 0x17, 0x1B, 0x20),
            match_highlight_fill: Rgba::argb(0x40, 0x81, 0x8C, 0xF8),
            zone_line_px: 1.0,
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            high_contrast: false,
            accent: Rgba::rgb(0x4F, 0x46, 0xE5),
            accent_text: Rgba::rgb(0x43, 0x38, 0xCA),
            accent_hover: Rgba::rgb(0x37, 0x30, 0xA3),
            accent_primary_fill: Rgba::rgb(0x43, 0x38, 0xCA),
            on_accent: Rgba::rgb(0xFF, 0xFF, 0xFF),
            window: Rgba::rgb(0xF8, 0xFA, 0xFC),
            nav: Rgba::rgb(0xF1, 0xF5, 0xF9),
            nav_selected: Rgba::rgb(0xE0, 0xE7, 0xFF),
            card: Rgba::rgb(0xFF, 0xFF, 0xFF),
            border: Rgba::rgb(0xE2, 0xE8, 0xF0),
            divider: Rgba::rgb(0xE2, 0xE8, 0xF0),
            subtle: Rgba::rgb(0xFF, 0xFF, 0xFF),
            control_border: Rgba::rgb(0xCB, 0xD5, 0xE1),
            text: Rgba::rgb(0x11, 0x13, 0x15),
            muted: Rgba::rgb(0x47, 0x55, 0x69),
            disabled: Rgba::rgb(0x94, 0xA3, 0xB8),
            ok: Rgba::rgb(0x04, 0x78, 0x57),
            ok_fill: Rgba::rgb(0xD1, 0xFA, 0xE5),
            warning: Rgba::rgb(0xB4, 0x53, 0x09),
            warning_fill: Rgba::rgb(0xFE, 0xF3, 0xC7),
            danger: Rgba::rgb(0xDC, 0x26, 0x26),
            danger_fill: Rgba::rgb(0xFE, 0xE2, 0xE2),
            zone_body_scrim: Rgba::argb(0xC2, 0xF8, 0xFA, 0xFC),
            zone_header_scrim: Rgba::argb(0xDB, 0xF8, 0xFA, 0xFC),
            zone_outer_border: Rgba::argb(0x29, 0x11, 0x13, 0x15),
            zone_inner_highlight: Rgba::argb(0xBF, 0xFF, 0xFF, 0xFF),
            zone_active_border: Rgba::rgb(0x43, 0x38, 0xCA),
            zone_muted: Rgba::rgb(0x33, 0x41, 0x55),
            zone_accent_text: Rgba::rgb(0x43, 0x38, 0xCA),
            zone_selection_fill: Rgba::argb(0x26, 0x4F, 0x46, 0xE5),
            zone_hover_fill: Rgba::argb(0x0F, 0x11, 0x13, 0x15),
            zone_drop_fill: Rgba::argb(0x29, 0x4F, 0x46, 0xE5),
            zone_snap_guide: Rgba::rgb(0x43, 0x38, 0xCA),
            icon_label_shadow: Rgba::argb(0x99, 0xFF, 0xFF, 0xFF),
            filter_bar_fill: Rgba::argb(0xF0, 0xFF, 0xFF, 0xFF),
            match_highlight_fill: Rgba::argb(0x33, 0x4F, 0x46, 0xE5),
            zone_line_px: 1.0,
        }
    }

    /// Contraste élevé Windows : couleurs système directes, zéro translucidité, bordure 2 px.
    pub fn high_contrast_from(
        win: Rgba,
        text: Rgba,
        hi: Rgba,
        hi_text: Rgba,
        frame: Rgba,
        btn: Rgba,
        btn_text: Rgba,
    ) -> Self {
        let is_dark = (win.r as u32 + win.g as u32 + win.b as u32) < 384;
        Self {
            dark: is_dark,
            high_contrast: true,
            accent: hi,
            accent_text: hi,
            accent_hover: hi,
            accent_primary_fill: hi,
            on_accent: hi_text,
            window: win,
            nav: btn,
            nav_selected: hi,
            card: win,
            border: frame,
            divider: frame,
            subtle: btn,
            control_border: frame,
            text,
            muted: text,
            disabled: btn_text,
            ok: text,
            ok_fill: btn,
            warning: hi,
            warning_fill: btn,
            danger: hi,
            danger_fill: btn,
            zone_body_scrim: win,
            zone_header_scrim: btn,
            zone_outer_border: frame,
            zone_inner_highlight: frame,
            zone_active_border: hi,
            zone_muted: text,
            zone_accent_text: hi,
            zone_selection_fill: hi,
            zone_hover_fill: btn,
            zone_drop_fill: hi,
            zone_snap_guide: hi,
            icon_label_shadow: win,
            filter_bar_fill: win,
            match_highlight_fill: hi,
            zone_line_px: 2.0,
        }
    }

    pub fn high_contrast_system() -> Self {
        // SAFETY: GetSysColor n'a aucune précondition.
        unsafe {
            Self::high_contrast_from(
                Rgba::from_colorref(GetSysColor(COLOR_WINDOW)),
                Rgba::from_colorref(GetSysColor(COLOR_WINDOWTEXT)),
                Rgba::from_colorref(GetSysColor(COLOR_HIGHLIGHT)),
                Rgba::from_colorref(GetSysColor(COLOR_HIGHLIGHTTEXT)),
                Rgba::from_colorref(GetSysColor(COLOR_WINDOWFRAME)),
                Rgba::from_colorref(GetSysColor(COLOR_BTNFACE)),
                Rgba::from_colorref(GetSysColor(COLOR_BTNTEXT)),
            )
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThemeState {
    pub palette: Palette,
    pub animations: bool,
    pub title_font: Option<String>,
    pub title_align: TitleAlign,
    pub title_bold: bool,
    pub title_italic: bool,
}

impl ThemeState {
    pub fn from_settings(s: &Settings) -> Self {
        let hc = system_high_contrast();
        let palette = if hc {
            Palette::high_contrast_system()
        } else {
            let dark = match s.theme {
                ThemeChoice::Auto => !apps_use_light_theme(),
                ThemeChoice::Dark => true,
                ThemeChoice::Light => false,
            };
            if dark {
                Palette::dark()
            } else {
                Palette::light()
            }
        };
        let title_font = s.title_font.as_deref().and_then(validate_title_font);
        Self {
            palette,
            animations: client_area_animations(),
            title_font,
            title_align: s.title_align,
            title_bold: s.title_bold,
            title_italic: s.title_italic,
        }
    }

    pub fn roll_duration_ms(&self) -> u32 {
        if self.animations { 140 } else { 0 }
    }

    pub fn zone_line_px(&self) -> f32 {
        self.palette.zone_line_px
    }
}

/// Valide une police personnalisée de titre (rejette `#`, `/`, `\` et les polices symboles).
pub fn validate_title_font(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 80 {
        return None;
    }
    if trimmed.contains(['#', '/', '\\']) {
        return None;
    }
    let lc = trimmed.to_ascii_lowercase();
    if lc.contains("wingdings")
        || lc.contains("webdings")
        || lc.contains("marlett")
        || lc.contains("symbol")
        || lc.contains("fluent icons")
        || lc.contains("mdl2 assets")
    {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn system_high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: `hc` initialisé avec `cbSize`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some(&mut hc as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    ok && (hc.dwFlags & HCF_HIGHCONTRASTON).0 != 0
}

pub fn client_area_animations() -> bool {
    let mut on = 1i32;
    // SAFETY: `on` est un BOOL 32 bits sur la pile.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    !ok || on != 0
}

pub fn apps_use_light_theme() -> bool {
    read_personalize_dword("AppsUseLightTheme").unwrap_or(0) != 0
}

pub fn system_uses_light_theme() -> bool {
    read_personalize_dword("SystemUsesLightTheme").unwrap_or(0) != 0
}

fn read_personalize_dword(name: &str) -> Option<u32> {
    let sub: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
        .encode_utf16()
        .chain([0])
        .collect();
    let val: Vec<u16> = name.encode_utf16().chain([0]).collect();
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
        let mut data = 0u32;
        let mut sz = 4u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val.as_ptr()),
            None,
            None,
            Some(&mut data as *mut _ as *mut u8),
            Some(&mut sz),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok { Some(data) } else { None }
    }
}

pub const GLYPH_PRIVATE: &str = "\u{ED1A}";
pub const GLYPH_LOCKED: &str = "\u{E72E}";
pub const GLYPH_FOLDER: &str = "\u{E8B7}";
pub const GLYPH_SMART: &str = "\u{E721}";
pub const GLYPH_INBOX: &str = "\u{E8DE}";
pub const GLYPH_CHEVRON_DOWN: &str = "\u{E70D}";
pub const GLYPH_CHEVRON_UP: &str = "\u{E70E}";
pub const GLYPH_MORE: &str = "\u{E712}";
pub const GLYPH_BASKET: &str = "\u{E7BF}";
