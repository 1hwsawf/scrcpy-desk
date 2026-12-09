use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Visuals};
use crate::config::ThemeMode;

/// Exact M3 Expressive typographic scale (`tokens.md`: Headline small 24, Title large 22, Title medium 16, Body/Label 14, Body small 12, Label small 11).
#[allow(dead_code)]
pub mod type_scale {
    pub const HEADLINE: f32 = 24.0;
    pub const DISPLAY: f32 = 22.0;
    pub const TITLE_LG: f32 = 22.0;
    pub const TITLE_MD: f32 = 16.0;
    pub const BODY: f32 = 14.0;
    pub const LABEL: f32 = 12.0;
    pub const CAPTION: f32 = 11.0;
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub is_dark: bool,

    // M3 Expressive Tone-Based Surfaces (surface -> containerLow -> container -> containerHigh)
    pub canvas: Color32,
    pub header: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_subtle: Color32,
    pub surface_elevated: Color32,
    pub input_bg: Color32,

    // Structural Borders (outlineVariant for cards/dividers, outline for interactive bounds)
    pub border: Color32,
    pub border_strong: Color32,

    // Typography (onSurface / onSurfaceVariant)
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    // Accent Tokens (Primary / PrimaryContainer / Tertiary)
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_btn_ink: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub accent_text: Color32,
    pub tertiary_soft: Color32,
    pub tertiary_text: Color32,

    // Semantic Colors
    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub danger: Color32,
    pub danger_hover: Color32,
    pub danger_soft: Color32,

    // Subtle Shadows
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

    /// Modern iOS/macOS Frosted Cool-Slate & Tech Blue Light Palette (#F4F6F9 canvas, #FFFFFF frosted glass, #2563EB primary)
    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas: Color32::from_rgb(0xF4, 0xF6, 0xF9),           // Crisp cool gray-white canvas
            header: Color32::from_rgb(0xFF, 0xFF, 0xFF),           // Translucent frosted top bar base
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),          // Crisp elevated glass surface
            surface_subtle: Color32::from_rgb(0xEE, 0xF2, 0xF6),   // Cool slate recessed container
            surface_elevated: Color32::from_rgb(0xE2, 0xE8, 0xF0), // Cool slate hairline/divider
            surface_hover: Color32::from_rgb(0xE6, 0xEC, 0xF4),    // Clean slate hover tint
            input_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),

            border: Color32::from_rgb(0xDC, 0xE3, 0xEE),           // Crisp hairline border
            border_strong: Color32::from_rgb(0x94, 0xA3, 0xB8),    // Slate 400 outline

            text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),     // Deep Charcoal Slate 900
            text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),   // Slate 600
            text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),       // Slate 500

            accent: Color32::from_rgb(0x25, 0x63, 0xEB),           // Clean Tech Blue 600
            accent_hover: Color32::from_rgb(0x1D, 0x4E, 0xD8),     // Tech Blue 700
            accent_btn_ink: Color32::WHITE,
            accent_soft: Color32::from_rgba_unmultiplied(37, 99, 235, 28), // Soft translucent tech-blue tint
            accent_border: Color32::from_rgb(0x93, 0xC5, 0xFD),    // Blue 300 highlight stroke
            accent_text: Color32::from_rgb(0x1D, 0x4E, 0xD8),      // High-contrast Blue 700 text
            tertiary_soft: Color32::from_rgb(0xE0, 0xF2, 0xFE),    // Sky 100
            tertiary_text: Color32::from_rgb(0x03, 0x69, 0xA1),    // Sky 700

            success: Color32::from_rgb(0x16, 0xA3, 0x4A),
            success_soft: Color32::from_rgb(0xDC, 0xFC, 0xE7),
            warning: Color32::from_rgb(0xB4, 0x53, 0x09),
            warning_soft: Color32::from_rgb(0xFE, 0xF3, 0xC7),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),           // High-contrast Red 600
            danger_hover: Color32::from_rgb(0xB9, 0x1C, 0x1C),     // Red 700
            danger_soft: Color32::from_rgba_unmultiplied(239, 68, 68, 31), // Refined coral-red frost rgba(239,68,68,0.12)

            card_shadow: Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(15, 23, 42, 16), // 0 8px 24px rgba(15,23,42,0.06)
            },
            toast_shadow: Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(15, 23, 42, 26),
            },
        }
    }

    /// Google Pixel Dark Material You Scheme (authentic tonal dark surfaces + pastel blue primary)
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas: Color32::from_rgb(0x11, 0x13, 0x18),           // surface
            header: Color32::from_rgb(0x1C, 0x1F, 0x26),           // surfaceContainerLow
            surface: Color32::from_rgb(0x1C, 0x1F, 0x26),          // surfaceContainerLow
            surface_subtle: Color32::from_rgb(0x23, 0x27, 0x30),   // surfaceContainer
            surface_elevated: Color32::from_rgb(0x2B, 0x30, 0x3A), // surfaceContainerHigh
            surface_hover: Color32::from_rgb(0x34, 0x39, 0x45),    // surfaceContainerHighest
            input_bg: Color32::from_rgb(0x23, 0x27, 0x30),

            border: Color32::from_rgb(0x3E, 0x43, 0x4E),           // outlineVariant
            border_strong: Color32::from_rgb(0x8E, 0x90, 0x99),    // outline

            text_primary: Color32::from_rgb(0xE3, 0xE2, 0xE9),     // onSurface
            text_secondary: Color32::from_rgb(0xC4, 0xC6, 0xD0),   // onSurfaceVariant
            text_muted: Color32::from_rgb(0x8E, 0x90, 0x99),       // outline

            accent: Color32::from_rgb(0xA8, 0xC7, 0xFA),           // Google Pixel Dark primary
            accent_hover: Color32::from_rgb(0xC2, 0xD8, 0xFC),
            accent_btn_ink: Color32::from_rgb(0x06, 0x2E, 0x6F),   // onPrimary
            accent_soft: Color32::from_rgb(0x25, 0x3A, 0x5E),      // primaryContainer
            accent_border: Color32::from_rgb(0x5B, 0x78, 0xC7),
            accent_text: Color32::from_rgb(0xD3, 0xE3, 0xFD),      // onPrimaryContainer
            tertiary_soft: Color32::from_rgb(0x4F, 0x37, 0x5B),    // tertiaryContainer
            tertiary_text: Color32::from_rgb(0xF0, 0xD7, 0xFF),    // onTertiaryContainer

            success: Color32::from_rgb(0x6D, 0xD5, 0x8C),
            success_soft: Color32::from_rgb(0x14, 0x36, 0x21),
            warning: Color32::from_rgb(0xFF, 0xB7, 0x4D),
            warning_soft: Color32::from_rgb(0x46, 0x2C, 0x04),
            danger: Color32::from_rgb(0xFF, 0xB4, 0xAB),           // error
            danger_hover: Color32::from_rgb(0xFF, 0xDA, 0xD6),
            danger_soft: Color32::from_rgb(0x93, 0x00, 0x0A),      // errorContainer

            card_shadow: Shadow::NONE,
            toast_shadow: Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::for_mode(mode);

    let mut visuals = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.override_text_color = Some(p.text_primary);
    visuals.panel_fill = p.canvas;
    visuals.window_fill = p.surface_elevated;
    visuals.faint_bg_color = p.surface_subtle;
    visuals.extreme_bg_color = p.input_bg;
    visuals.code_bg_color = p.surface_subtle;
    visuals.window_corner_radius = CornerRadius::same(28);
    visuals.window_stroke = Stroke::NONE;
    visuals.window_shadow = p.toast_shadow;
    visuals.popup_shadow = p.toast_shadow;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_border);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(14);

    visuals.widgets.inactive.bg_fill = p.surface_subtle;
    visuals.widgets.inactive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(14);

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(14);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.accent_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(14);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.surface_elevated;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent_border);
    visuals.widgets.open.corner_radius = CornerRadius::same(14);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.text_edit_width = 240.0;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.interaction.tooltip_delay = 0.3;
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
