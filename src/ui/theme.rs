use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Visuals};
use crate::config::ThemeMode;

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub is_dark: bool,

    // Elevated Surfaces (Dark: L0 #121418 -> L1 #1A1D24 -> L2 #22262F -> L3 #282D37)
    pub canvas: Color32,
    pub header: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_subtle: Color32,
    pub surface_elevated: Color32,
    pub input_bg: Color32,

    // Crisp 1px Structural Borders
    pub border: Color32,
    pub border_strong: Color32,

    // Softened Typography (WCAG AA >= 4.5:1)
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    // Accent Tokens
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_btn_ink: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub accent_text: Color32,

    // Semantic Colors (Softened for Dark Mode, WCAG AA >= 4.5:1)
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

    /// Pixel Material You + M3 Expressive (Light Theme)
    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas: Color32::from_rgb(0xF9, 0xF9, 0xFF),           // light-surface
            header: Color32::from_rgb(0xFF, 0xFF, 0xFF),           // light-surface-container-lowest
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),          // light-surface-container-lowest
            surface_hover: Color32::from_rgb(0xE7, 0xE8, 0xEE),    // light-surface-container-high
            surface_subtle: Color32::from_rgb(0xF3, 0xF3, 0xFA),   // light-surface-container-low
            surface_elevated: Color32::from_rgb(0xED, 0xED, 0xF4), // light-surface-container
            input_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),

            border: Color32::from_rgb(0xDF, 0xE2, 0xEF),           // light-surface-variant
            border_strong: Color32::from_rgb(0xC3, 0xC6, 0xD2),    // light-outline-variant

            text_primary: Color32::from_rgb(0x19, 0x1C, 0x20),     // light-on-surface
            text_secondary: Color32::from_rgb(0x42, 0x47, 0x51),   // light-on-surface-variant
            text_muted: Color32::from_rgb(0x73, 0x77, 0x82),       // light-outline

            accent: Color32::from_rgb(0x01, 0x46, 0x8E),           // light-primary
            accent_hover: Color32::from_rgb(0x2B, 0x5E, 0xA7),     // light-primary-container
            accent_btn_ink: Color32::WHITE,
            accent_soft: Color32::from_rgb(0xCA, 0xDA, 0xFE),      // light-secondary-container
            accent_border: Color32::from_rgb(0x2B, 0x5E, 0xA7),    // light-primary-container
            accent_text: Color32::from_rgb(0x01, 0x46, 0x8E),      // light-primary

            success: Color32::from_rgb(0x1E, 0x8E, 0x3E),
            success_soft: Color32::from_rgb(0xDC, 0xFC, 0xE7),
            warning: Color32::from_rgb(0x8F, 0x4E, 0x00),          // light-tertiary-container
            warning_soft: Color32::from_rgb(0xFF, 0xD0, 0xAA),
            danger: Color32::from_rgb(0xBA, 0x1A, 0x1A),           // light-error
            danger_hover: Color32::from_rgb(0x93, 0x00, 0x0A),
            danger_soft: Color32::from_rgb(0xFF, 0xDA, 0xD6),      // light-error-container

            card_shadow: Shadow {
                offset: [0, 3],
                blur: 14,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(25, 28, 32, 14),
            },
            toast_shadow: Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(25, 28, 32, 32),
            },
        }
    }

    /// Material You + M3 Expressive (Dark Theme)
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas: Color32::from_rgb(0x11, 0x13, 0x18),           // dark-surface
            header: Color32::from_rgb(0x19, 0x1C, 0x20),           // dark-surface-container-low
            surface: Color32::from_rgb(0x19, 0x1C, 0x20),          // dark-surface-container-low
            surface_subtle: Color32::from_rgb(0x1E, 0x20, 0x24),   // dark-surface-container
            surface_hover: Color32::from_rgb(0x28, 0x2A, 0x2F),    // dark-surface-container-high
            surface_elevated: Color32::from_rgb(0x28, 0x2A, 0x2F), // dark-surface-container-high
            input_bg: Color32::from_rgb(0x1E, 0x20, 0x24),

            border: Color32::from_rgb(0x33, 0x35, 0x3A),           // dark-surface-container-highest
            border_strong: Color32::from_rgb(0x42, 0x47, 0x51),    // dark-outline-variant

            text_primary: Color32::from_rgb(0xE2, 0xE2, 0xE9),     // dark-on-surface
            text_secondary: Color32::from_rgb(0xC3, 0xC6, 0xD2),   // dark-on-surface-variant
            text_muted: Color32::from_rgb(0x8D, 0x91, 0x9C),       // dark-outline

            accent: Color32::from_rgb(0xAA, 0xC7, 0xFF),           // dark-primary
            accent_hover: Color32::from_rgb(0xC8, 0xD9, 0xFF),
            accent_btn_ink: Color32::from_rgb(0x00, 0x2F, 0x64),   // dark-on-primary
            accent_soft: Color32::from_rgb(0x37, 0x47, 0x64),      // dark-secondary-container
            accent_border: Color32::from_rgb(0x4E, 0x6F, 0xAD),
            accent_text: Color32::from_rgb(0xAA, 0xC7, 0xFF),

            success: Color32::from_rgb(0x6C, 0xD4, 0x9B),
            success_soft: Color32::from_rgb(0x1B, 0x2C, 0x25),
            warning: Color32::from_rgb(0xFF, 0xB7, 0x7A),          // dark-tertiary
            warning_soft: Color32::from_rgb(0x4C, 0x27, 0x00),
            danger: Color32::from_rgb(0xFF, 0xB4, 0xAB),           // dark-error
            danger_hover: Color32::from_rgb(0xFF, 0xDA, 0xD6),
            danger_soft: Color32::from_rgb(0x93, 0x00, 0x0A),      // dark-error-container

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
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.window_shadow = p.toast_shadow;
    visuals.popup_shadow = p.toast_shadow;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_border);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(9);

    visuals.widgets.inactive.bg_fill = p.surface_subtle;
    visuals.widgets.inactive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(9);

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(9);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.accent_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(9);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.surface_elevated;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent_border);
    visuals.widgets.open.corner_radius = CornerRadius::same(9);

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
