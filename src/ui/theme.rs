use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Visuals};
use crate::config::ThemeMode;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,

    // Surfaces
    pub canvas: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_subtle: Color32,
    pub input_bg: Color32,

    // Borders
    pub border: Color32,
    pub border_strong: Color32,

    // Typography
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    // Primary Mineral Teal Accent
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,

    // Semantic colors
    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub danger: Color32,
    pub danger_hover: Color32,
    pub danger_soft: Color32,

    // Shadows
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

    /// Warm Porcelain Studio (Default Light Theme)
    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas: Color32::from_rgb(0xF6, 0xF5, 0xF1),
            sidebar: Color32::from_rgb(0xEE, 0xEC, 0xE6),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface_hover: Color32::from_rgb(0xFA, 0xF9, 0xF6),
            surface_subtle: Color32::from_rgb(0xF2, 0xF0, 0xEA),
            input_bg: Color32::from_rgb(0xFC, 0xFC, 0xFA),

            border: Color32::from_rgb(0xE5, 0xE1, 0xD8),
            border_strong: Color32::from_rgb(0xD4, 0xCF, 0xC4),

            text_primary: Color32::from_rgb(0x1C, 0x1B, 0x19),
            text_secondary: Color32::from_rgb(0x5A, 0x57, 0x51),
            text_muted: Color32::from_rgb(0x8D, 0x89, 0x80),

            accent: Color32::from_rgb(0x0F, 0x76, 0x6E),
            accent_hover: Color32::from_rgb(0x0D, 0x62, 0x5B),
            accent_soft: Color32::from_rgb(0xE4, 0xF3, 0xF1),
            accent_text: Color32::from_rgb(0x0B, 0x5E, 0x57),

            success: Color32::from_rgb(0x15, 0x80, 0x3D),
            success_soft: Color32::from_rgb(0xE7, 0xF6, 0xEC),
            warning: Color32::from_rgb(0xB4, 0x53, 0x09),
            warning_soft: Color32::from_rgb(0xFE, 0xF3, 0xC7),
            danger: Color32::from_rgb(0xC2, 0x32, 0x2B),
            danger_hover: Color32::from_rgb(0xA6, 0x28, 0x22),
            danger_soft: Color32::from_rgb(0xFC, 0xEB, 0xEA),

            card_shadow: Shadow {
                offset: [0, 2],
                blur: 10,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(28, 25, 23, 12),
            },
            toast_shadow: Shadow {
                offset: [0, 6],
                blur: 20,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(28, 25, 23, 30),
            },
        }
    }

    /// Crisp Graphite Studio (Dark Theme)
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas: Color32::from_rgb(0x13, 0x15, 0x18),
            sidebar: Color32::from_rgb(0x18, 0x1B, 0x1F),
            surface: Color32::from_rgb(0x1E, 0x21, 0x27),
            surface_hover: Color32::from_rgb(0x25, 0x29, 0x30),
            surface_subtle: Color32::from_rgb(0x19, 0x1C, 0x21),
            input_bg: Color32::from_rgb(0x15, 0x17, 0x1B),

            border: Color32::from_rgb(0x2B, 0x2F, 0x38),
            border_strong: Color32::from_rgb(0x3B, 0x41, 0x4D),

            text_primary: Color32::from_rgb(0xF2, 0xF1, 0xED),
            text_secondary: Color32::from_rgb(0xA2, 0xA7, 0xB2),
            text_muted: Color32::from_rgb(0x6E, 0x74, 0x80),

            accent: Color32::from_rgb(0x0F, 0x8F, 0x84),
            accent_hover: Color32::from_rgb(0x13, 0xA4, 0x97),
            accent_soft: Color32::from_rgb(0x15, 0x2F, 0x2E),
            accent_text: Color32::from_rgb(0x5E, 0xEA, 0xD4),

            success: Color32::from_rgb(0x34, 0xD3, 0x99),
            success_soft: Color32::from_rgb(0x13, 0x2C, 0x23),
            warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
            warning_soft: Color32::from_rgb(0x2D, 0x23, 0x11),
            danger: Color32::from_rgb(0xDC, 0x4C, 0x46),
            danger_hover: Color32::from_rgb(0xEF, 0x5B, 0x54),
            danger_soft: Color32::from_rgb(0x32, 0x19, 0x1A),

            card_shadow: Shadow {
                offset: [0, 3],
                blur: 14,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 55),
            },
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
    visuals.window_fill = p.surface;
    visuals.faint_bg_color = p.surface_subtle;
    visuals.extreme_bg_color = p.input_bg;
    visuals.code_bg_color = p.surface_subtle;
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_shadow = p.toast_shadow;
    visuals.popup_shadow = p.card_shadow;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    // Subtle crisp widgets
    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.surface;
    visuals.widgets.inactive.weak_bg_fill = p.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.accent_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.surface_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.text_edit_width = 240.0;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.interaction.tooltip_delay = 0.35;
    ctx.set_style(style);

    p
}

/// Loads crisp native OS fonts (Segoe UI + Microsoft YaHei on Windows, Noto Sans + Noto CJK on Linux)
/// so both Latin and Chinese characters render sharply without bloating the binary.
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
