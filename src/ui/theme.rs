//! Material Design 3 (Material You) design tokens for the egui renderer.
//!
//! Implements the token layer described by the `material-3` skill:
//!  - Color roles with correct tonal pairing (`primary` + `on-primary`, …)
//!  - 15-step baseline type scale, shape corner tokens, tonal elevation levels
//!  - Expressive motion durations/easing used by the custom painters
//!
//! Screens must reference these semantic roles instead of raw hex values so
//! light/dark themes and future dynamic-color seeds stay coherent.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Visuals};
use crate::config::ThemeMode;

/// MD3 baseline type scale (sp == logical px in egui).
#[allow(dead_code)]
pub mod typescale {
    pub const DISPLAY_LARGE: f32 = 57.0;
    pub const DISPLAY_MEDIUM: f32 = 45.0;
    pub const DISPLAY_SMALL: f32 = 36.0;
    pub const HEADLINE_LARGE: f32 = 32.0;
    pub const HEADLINE_MEDIUM: f32 = 28.0;
    pub const HEADLINE_SMALL: f32 = 24.0;
    pub const TITLE_LARGE: f32 = 22.0;
    pub const TITLE_MEDIUM: f32 = 16.0;
    pub const TITLE_SMALL: f32 = 14.0;
    pub const BODY_LARGE: f32 = 16.0;
    pub const BODY_MEDIUM: f32 = 14.0;
    pub const BODY_SMALL: f32 = 12.0;
    pub const LABEL_LARGE: f32 = 14.0;
    pub const LABEL_MEDIUM: f32 = 12.0;
    pub const LABEL_SMALL: f32 = 11.0;

    /// Compressed aliases kept for the existing compact 420px workspace.
    pub const HEADLINE: f32 = HEADLINE_SMALL;
    pub const DISPLAY: f32 = TITLE_LARGE;
    pub const TITLE_LG: f32 = TITLE_LARGE;
    pub const TITLE_MD: f32 = TITLE_MEDIUM;
    pub const BODY: f32 = BODY_MEDIUM;
    pub const LABEL: f32 = BODY_SMALL;
    pub const CAPTION: f32 = LABEL_SMALL;
}

pub use typescale as type_scale;

/// MD3 shape corner tokens (dp == px).
#[allow(dead_code)]
pub mod shape {
    pub const NONE: u8 = 0;
    pub const EXTRA_SMALL: u8 = 4;
    pub const SMALL: u8 = 8;
    pub const MEDIUM: u8 = 12;
    pub const LARGE: u8 = 16;
    pub const LARGE_INCREASED: u8 = 20;
    pub const EXTRA_LARGE: u8 = 28;
    pub const EXTRA_LARGE_INCREASED: u8 = 32;
    /// Runtime pill value: clamp to half of the component height.
    pub const FULL: u8 = 255;

    pub fn radius(token: u8) -> eframe::egui::CornerRadius {
        eframe::egui::CornerRadius::same(token)
    }
}

/// MD3 Expressive motion (seconds) and transition curves.
#[allow(dead_code)]
pub mod motion {
    pub const SHORT4: f32 = 0.20;
    pub const MEDIUM1: f32 = 0.25;
    pub const MEDIUM2: f32 = 0.30;
    pub const MEDIUM4: f32 = 0.40;
    pub const LONG2: f32 = 0.50;

    /// Emphasized: cubic-bezier(0.2, 0, 0, 1)
    pub fn emphasized(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }

    /// Emphasized decelerate: cubic-bezier(0.05, 0.7, 0.1, 1)
    pub fn emphasized_decelerate(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(4)
    }
}

/// Blend two colors in linear-ish sRGB space (egui's `lerp` on `Rgba`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t.clamp(0.0, 1.0)).into()
}

/// MD3 state layer: apply `role` at the given opacity over `surface`.
#[allow(dead_code)]
pub fn state_layer(surface: Color32, role: Color32, opacity: f32) -> Color32 {
    mix(surface, role, opacity)
}

/// MD3 `with-alpha` helper.
pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub is_dark: bool,

    // ── Canonical MD3 color roles ───────────────────────────────────────────
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary: Color32,
    pub on_secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub on_tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub error: Color32,
    pub on_error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,

    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub surface_dim: Color32,
    pub surface_bright: Color32,
    pub surface_container_lowest: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub inverse_surface: Color32,
    pub inverse_on_surface: Color32,
    pub inverse_primary: Color32,
    pub scrim: Color32,

    // ── Legacy semantic aliases (used by all screens) ───────────────────────
    pub canvas: Color32,
    pub header: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_subtle: Color32,
    pub surface_elevated: Color32,
    pub input_bg: Color32,

    pub border: Color32,
    pub border_strong: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_btn_ink: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub accent_text: Color32,
    pub tertiary_soft: Color32,
    pub tertiary_text: Color32,

    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub danger: Color32,
    pub danger_hover: Color32,
    pub danger_soft: Color32,

    pub card_shadow: Shadow,
    pub toast_shadow: Shadow,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    /// Light scheme generated from the brand indigo seed `#5B4BD6` using the
    /// MD3 tonal mapping (Primary/Secondary/Tertiary/Neutral/Neutral-Variant).
    pub fn light() -> Self {
        let primary = Color32::from_rgb(0x5B, 0x4B, 0xD6); // Primary tone 40
        let on_primary = Color32::WHITE; // tone 100
        let primary_container = Color32::from_rgb(0xE6, 0xDE, 0xFF); // tone 90
        let on_primary_container = Color32::from_rgb(0x1C, 0x0A, 0x6E); // tone 10
        let secondary = Color32::from_rgb(0x62, 0x5B, 0x71);
        let on_secondary = Color32::WHITE;
        let secondary_container = Color32::from_rgb(0xE8, 0xDE, 0xF8);
        let on_secondary_container = Color32::from_rgb(0x1D, 0x19, 0x2B);
        let tertiary = Color32::from_rgb(0x7D, 0x52, 0x60);
        let on_tertiary = Color32::WHITE;
        let tertiary_container = Color32::from_rgb(0xFF, 0xD8, 0xE4);
        let on_tertiary_container = Color32::from_rgb(0x31, 0x11, 0x1D);
        let error = Color32::from_rgb(0xB3, 0x26, 0x1E);
        let on_error = Color32::WHITE;
        let error_container = Color32::from_rgb(0xF9, 0xDE, 0xDC);
        let on_error_container = Color32::from_rgb(0x41, 0x0E, 0x0B);

        let surface_lowest = Color32::from_rgb(0xFF, 0xFF, 0xFF); // Neutral 100
        let surface_low = Color32::from_rgb(0xF7, 0xF4, 0xFC); // Neutral 96
        let surface_container = Color32::from_rgb(0xF1, 0xEE, 0xF6); // Neutral 94
        let surface_container_high = Color32::from_rgb(0xEB, 0xE8, 0xF0); // Neutral 92
        let surface_container_highest = Color32::from_rgb(0xE5, 0xE2, 0xEA); // Neutral 90
        let surface = Color32::from_rgb(0xFB, 0xF8, 0xFF); // Neutral 98
        let on_surface = Color32::from_rgb(0x1B, 0x1B, 0x21); // Neutral 10
        let on_surface_variant = Color32::from_rgb(0x47, 0x46, 0x4F); // NV 30
        let outline = Color32::from_rgb(0x78, 0x76, 0x80); // NV 50
        let outline_variant = Color32::from_rgb(0xC9, 0xC6, 0xD0); // NV 80

        Self {
            is_dark: false,

            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary,
            on_secondary,
            secondary_container,
            on_secondary_container,
            tertiary,
            on_tertiary,
            tertiary_container,
            on_tertiary_container,
            error,
            on_error,
            error_container,
            on_error_container,

            on_surface,
            on_surface_variant,
            surface_dim: Color32::from_rgb(0xDB, 0xD9, 0xE0),
            surface_bright: surface,
            surface_container_lowest: surface_lowest,
            surface_container_low: surface_low,
            surface_container,
            surface_container_high,
            surface_container_highest,
            outline,
            outline_variant,
            inverse_surface: Color32::from_rgb(0x30, 0x30, 0x36),
            inverse_on_surface: Color32::from_rgb(0xF3, 0xEF, 0xF7),
            inverse_primary: Color32::from_rgb(0xC9, 0xBF, 0xFF),
            scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 85),

            canvas: surface,
            header: surface_lowest,
            surface: surface_lowest,
            surface_hover: surface_container_highest,
            surface_subtle: surface_container,
            surface_elevated: surface_container_high,
            input_bg: surface_container_highest,

            border: outline_variant,
            border_strong: outline,

            text_primary: on_surface,
            text_secondary: on_surface_variant,
            text_muted: outline,

            accent: primary,
            accent_hover: Color32::from_rgb(0x4A, 0x3A, 0xC4),
            accent_btn_ink: on_primary,
            accent_soft: primary_container,
            accent_border: primary,
            accent_text: on_primary_container,
            tertiary_soft: tertiary_container,
            tertiary_text: on_tertiary_container,

            success: Color32::from_rgb(0x1E, 0x8E, 0x3E),
            success_soft: Color32::from_rgb(0xC4, 0xEE, 0xD0),
            warning: Color32::from_rgb(0x9A, 0x5B, 0x00),
            warning_soft: Color32::from_rgb(0xFF, 0xE0, 0xB2),
            danger: error,
            danger_hover: Color32::from_rgb(0x8C, 0x1D, 0x18),
            danger_soft: error_container,

            card_shadow: Shadow {
                offset: [0, 1],
                blur: 3,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            },
            toast_shadow: Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 34),
            },
        }
    }

    /// Dark scheme from the same seed (MD3 dark tonal mapping).
    pub fn dark() -> Self {
        let primary = Color32::from_rgb(0xC9, 0xBF, 0xFF); // tone 80
        let on_primary = Color32::from_rgb(0x2C, 0x1C, 0x86); // tone 20
        let primary_container = Color32::from_rgb(0x3F, 0x2E, 0x9B); // tone 30
        let on_primary_container = Color32::from_rgb(0xE6, 0xDE, 0xFF); // tone 90
        let secondary = Color32::from_rgb(0xCC, 0xC2, 0xDC);
        let on_secondary = Color32::from_rgb(0x33, 0x2D, 0x41);
        let secondary_container = Color32::from_rgb(0x4A, 0x44, 0x58);
        let on_secondary_container = Color32::from_rgb(0xE8, 0xDE, 0xF8);
        let tertiary = Color32::from_rgb(0xEF, 0xB8, 0xC8);
        let on_tertiary = Color32::from_rgb(0x49, 0x25, 0x32);
        let tertiary_container = Color32::from_rgb(0x63, 0x3B, 0x48);
        let on_tertiary_container = Color32::from_rgb(0xFF, 0xD8, 0xE4);
        let error = Color32::from_rgb(0xF2, 0xB8, 0xB5);
        let on_error = Color32::from_rgb(0x60, 0x14, 0x10);
        let error_container = Color32::from_rgb(0x8C, 0x1D, 0x18);
        let on_error_container = Color32::from_rgb(0xF9, 0xDE, 0xDC);

        let surface = Color32::from_rgb(0x13, 0x13, 0x18); // Neutral 6
        let surface_lowest = Color32::from_rgb(0x0E, 0x0E, 0x13); // Neutral 4
        let surface_low = Color32::from_rgb(0x1B, 0x1B, 0x21); // Neutral 10
        let surface_container = Color32::from_rgb(0x1F, 0x1F, 0x25); // Neutral 12
        let surface_container_high = Color32::from_rgb(0x2A, 0x29, 0x30); // Neutral 17
        let surface_container_highest = Color32::from_rgb(0x35, 0x34, 0x3B); // Neutral 22
        let on_surface = Color32::from_rgb(0xE5, 0xE1, 0xE9); // Neutral 90
        let on_surface_variant = Color32::from_rgb(0xC8, 0xC5, 0xD0); // NV 80
        let outline = Color32::from_rgb(0x92, 0x8F, 0x99); // NV 60
        let outline_variant = Color32::from_rgb(0x46, 0x46, 0x4F); // NV 30

        Self {
            is_dark: true,

            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary,
            on_secondary,
            secondary_container,
            on_secondary_container,
            tertiary,
            on_tertiary,
            tertiary_container,
            on_tertiary_container,
            error,
            on_error,
            error_container,
            on_error_container,

            on_surface,
            on_surface_variant,
            surface_dim: surface,
            surface_bright: Color32::from_rgb(0x39, 0x38, 0x3F),
            surface_container_lowest: surface_lowest,
            surface_container_low: surface_low,
            surface_container,
            surface_container_high,
            surface_container_highest,
            outline,
            outline_variant,
            inverse_surface: on_surface,
            inverse_on_surface: Color32::from_rgb(0x30, 0x30, 0x36),
            inverse_primary: Color32::from_rgb(0x5B, 0x4B, 0xD6),
            scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 140),

            canvas: surface,
            header: surface_low,
            surface: surface_low,
            surface_hover: surface_container_highest,
            surface_subtle: surface_container,
            surface_elevated: surface_container_high,
            input_bg: surface_container_highest,

            border: outline_variant,
            border_strong: outline,

            text_primary: on_surface,
            text_secondary: on_surface_variant,
            text_muted: outline,

            accent: primary,
            accent_hover: Color32::from_rgb(0xDC, 0xD4, 0xFF),
            accent_btn_ink: on_primary,
            accent_soft: primary_container,
            accent_border: primary,
            accent_text: on_primary_container,
            tertiary_soft: tertiary_container,
            tertiary_text: on_tertiary_container,

            success: Color32::from_rgb(0x6D, 0xD5, 0x8C),
            success_soft: Color32::from_rgb(0x14, 0x36, 0x21),
            warning: Color32::from_rgb(0xFF, 0xB7, 0x4D),
            warning_soft: Color32::from_rgb(0x46, 0x2C, 0x04),
            danger: error,
            danger_hover: Color32::from_rgb(0xFF, 0xDA, 0xD6),
            danger_soft: error_container,

            card_shadow: Shadow::NONE,
            toast_shadow: Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            },
        }
    }

    /// Standard state-layer opacities from the MD3 spec.
    #[allow(dead_code)]
    pub fn hover_layer(&self, surface: Color32, role: Color32) -> Color32 {
        state_layer(surface, role, 0.08)
    }
    #[allow(dead_code)]
    pub fn pressed_layer(&self, surface: Color32, role: Color32) -> Color32 {
        state_layer(surface, role, 0.12)
    }
}

/// Applies the MD3 token layer to egui's global `Visuals` and `Style`.
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::for_mode(mode);

    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.override_text_color = Some(p.text_primary);
    visuals.panel_fill = p.canvas;
    visuals.window_fill = p.surface_container_high;
    visuals.faint_bg_color = p.surface_container_low;
    visuals.extreme_bg_color = p.input_bg;
    visuals.code_bg_color = p.surface_container;
    // MD3 dialogs / sheets: extra-large corners, elevation 3 shadow.
    visuals.window_corner_radius = CornerRadius::same(shape::EXTRA_LARGE);
    visuals.window_stroke = Stroke::NONE;
    visuals.window_shadow = p.toast_shadow;
    visuals.popup_shadow = p.toast_shadow;
    visuals.selection.bg_fill = p.primary_container;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary);

    // Generic controls follow the MD3 component tokens (outline-variant rest,
    // surface-container-highest hover, primary-container selected).
    visuals.widgets.noninteractive.bg_fill = p.surface_container_low;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_container;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface_variant);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(shape::SMALL);

    visuals.widgets.inactive.bg_fill = p.surface_container;
    visuals.widgets.inactive.weak_bg_fill = p.surface_container;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(shape::SMALL);

    visuals.widgets.hovered.bg_fill = p.surface_container_highest;
    visuals.widgets.hovered.weak_bg_fill = p.surface_container_highest;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.outline);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(shape::SMALL);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.primary_container;
    visuals.widgets.active.weak_bg_fill = p.primary_container;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.on_primary_container);
    visuals.widgets.active.corner_radius = CornerRadius::same(shape::SMALL);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.surface_container_high;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.open.corner_radius = CornerRadius::same(shape::SMALL);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    // 8dp spacing system.
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    style.spacing.text_edit_width = 240.0;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.interaction.tooltip_delay = 0.3;
    style.animation_time = motion::SHORT4;

    // MD3 type styles bound to egui's semantic text styles.
    use egui::{FontFamily::Proportional, FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Heading, FontId::new(typescale::TITLE_LARGE, Proportional)),
        (TextStyle::Body, FontId::new(typescale::BODY_MEDIUM, Proportional)),
        (TextStyle::Button, FontId::new(typescale::LABEL_LARGE, Proportional)),
        (TextStyle::Small, FontId::new(typescale::BODY_SMALL, Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, egui::FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);

    p
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[cfg(windows)]
    let latin_candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ];
    #[cfg(windows)]
    let cjk_candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyh.ttf",
        "C:\\Windows\\Fonts\\Deng.ttf",
        "C:\\Windows\\Fonts\\simhei.ttf",
    ];
    #[cfg(windows)]
    let mono_candidates = [
        "C:\\Windows\\Fonts\\consola.ttf",
        "C:\\Windows\\Fonts\\lucon.ttf",
    ];

    #[cfg(not(windows))]
    let latin_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    #[cfg(not(windows))]
    let cjk_candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ];
    #[cfg(not(windows))]
    let mono_candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    ];

    let mut prop_insert_idx = 0usize;

    if let Some(bytes) = load_first_existing(&latin_candidates) {
        fonts
            .font_data
            .insert("ui_latin".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(prop_insert_idx, "ui_latin".to_owned());
        prop_insert_idx += 1;
    }

    if let Some(bytes) = load_first_existing(&cjk_candidates) {
        fonts
            .font_data
            .insert("ui_cjk".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(prop_insert_idx, "ui_cjk".to_owned());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("ui_cjk".to_owned());
    }

    if let Some(bytes) = load_first_existing(&mono_candidates) {
        fonts
            .font_data
            .insert("ui_mono".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "ui_mono".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn load_first_existing(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}
