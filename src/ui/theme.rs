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

    /// Swiss Cool White + Deep Cobalt (Light Theme — Unchanged)
    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas: Color32::from_rgb(0xF3, 0xF5, 0xF9),
            header: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface_hover: Color32::from_rgb(0xF8, 0xFA, 0xFC),
            surface_subtle: Color32::from_rgb(0xF1, 0xF5, 0xF9),
            surface_elevated: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            input_bg: Color32::from_rgb(0xF8, 0xFA, 0xFC),

            border: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            border_strong: Color32::from_rgb(0xCB, 0xD5, 0xE1),

            text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),
            text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),
            text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),

            accent: Color32::from_rgb(0x1D, 0x4E, 0xD8),
            accent_hover: Color32::from_rgb(0x1E, 0x40, 0xAF),
            accent_btn_ink: Color32::WHITE,
            accent_soft: Color32::from_rgb(0xEF, 0xF6, 0xFF),
            accent_border: Color32::from_rgb(0x25, 0x63, 0xEB),
            accent_text: Color32::from_rgb(0x1D, 0x4E, 0xD8),

            success: Color32::from_rgb(0x16, 0xA3, 0x4A),
            success_soft: Color32::from_rgb(0xDC, 0xFC, 0xE7),
            warning: Color32::from_rgb(0xB4, 0x53, 0x09),
            warning_soft: Color32::from_rgb(0xFE, 0xF3, 0xC7),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            danger_hover: Color32::from_rgb(0xB9, 0x1C, 0x1C),
            danger_soft: Color32::from_rgb(0xFE, 0xE2, 0xE2),

            card_shadow: Shadow {
                offset: [0, 3],
                blur: 14,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(15, 23, 42, 13),
            },
            toast_shadow: Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
            },
        }
    }

    /// Redesigned Elevated Dark Theme (Near-Black Charcoal + Softened WCAG AA Accents)
    /// Elevation ladder: #121418 (L0) -> #1A1D24 (L1) -> #22262F (L2) -> #282D37 (L3)
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas: Color32::from_rgb(0x12, 0x14, 0x18),           // L0: near-black charcoal (NOT #000000)
            header: Color32::from_rgb(0x1A, 0x1D, 0x24),           // L1: elevated header
            surface: Color32::from_rgb(0x1A, 0x1D, 0x24),          // L1: primary cards & grouped sections
            surface_subtle: Color32::from_rgb(0x22, 0x26, 0x2F),   // L2: inset wells, spec tiles, inputs
            surface_hover: Color32::from_rgb(0x26, 0x2B, 0x35),    // L2.5: subtle hover lift
            surface_elevated: Color32::from_rgb(0x28, 0x2D, 0x37), // L3: floating menus, popups, active thumbs
            input_bg: Color32::from_rgb(0x22, 0x26, 0x2F),         // L2: full-width input surfaces

            border: Color32::from_rgb(0x29, 0x2E, 0x39),           // Crisp subtle 1px structural border
            border_strong: Color32::from_rgb(0x36, 0x3D, 0x4B),    // Elevated 1px border for L2/L3

            text_primary: Color32::from_rgb(0xE6, 0xE8, 0xEC),     // Softened off-white (~15.1:1 on #121418)
            text_secondary: Color32::from_rgb(0xA1, 0xA7, 0xB4),   // Muted silver (~7.4:1 on #121418)
            text_muted: Color32::from_rgb(0x7E, 0x85, 0x94),       // Tertiary gray (~4.9:1 on #121418, WCAG AA)

            accent: Color32::from_rgb(0x6A, 0x96, 0xEE),           // Softened desaturated cobalt fill
            accent_hover: Color32::from_rgb(0x7C, 0xA7, 0xF8),     // Lighter soft hover cobalt
            accent_btn_ink: Color32::from_rgb(0x0F, 0x14, 0x1E),   // Deep ink on soft cobalt (~6.0:1 contrast)
            accent_soft: Color32::from_rgb(0x20, 0x29, 0x3B),      // Calm tinted selection surface
            accent_border: Color32::from_rgb(0x4E, 0x6F, 0xAD),    // Soft accent border
            accent_text: Color32::from_rgb(0x7C, 0xA7, 0xF8),      // Soft periwinkle text (~6.9:1 on #1A1D24)

            success: Color32::from_rgb(0x6C, 0xD4, 0x9B),          // Softened emerald (~9.2:1)
            success_soft: Color32::from_rgb(0x1B, 0x2C, 0x25),
            warning: Color32::from_rgb(0xEA, 0xB6, 0x6A),          // Softened warm amber (~8.9:1)
            warning_soft: Color32::from_rgb(0x2E, 0x27, 0x1B),
            danger: Color32::from_rgb(0xEE, 0x83, 0x88),           // Softened coral (~6.7:1)
            danger_hover: Color32::from_rgb(0xF4, 0x98, 0x9C),
            danger_soft: Color32::from_rgb(0x31, 0x20, 0x24),

            // Rely primarily on lightness + 1px borders; keep shadows restrained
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
