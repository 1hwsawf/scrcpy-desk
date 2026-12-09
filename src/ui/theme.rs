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

    /// iOS 26 Light Palette matching `ios.html` (`--app-bg: #F2F2F7`, `--app-card: #FFFFFF`, `--accent: #007AFF`)
    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas: Color32::from_rgb(0xF2, 0xF2, 0xF7),           // --app-bg #F2F2F7
            header: Color32::from_rgba_unmultiplied(246, 246, 250, 236), // Frosted translucent header
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),          // --app-card #FFFFFF
            surface_subtle: Color32::from_rgb(0xE5, 0xE5, 0xEA),   // iOS secondary fill
            surface_elevated: Color32::from_rgb(0xEF, 0xEF, 0xF4), // iOS elevated grouped fill
            surface_hover: Color32::from_rgb(0xDF, 0xE0, 0xE7),    // Subtle tap/hover feedback
            input_bg: Color32::from_rgb(0xE5, 0xE5, 0xEA),         // iOS search pill fill

            border: Color32::from_rgba_unmultiplied(60, 60, 67, 36),        // --app-sep rgba(60,60,67,0.14)
            border_strong: Color32::from_rgba_unmultiplied(60, 60, 67, 74), // 0.29 separator

            text_primary: Color32::from_rgb(0x00, 0x00, 0x00),     // --app-text #000000
            text_secondary: Color32::from_rgb(0x3C, 0x3C, 0x43),   // iOS secondary label
            text_muted: Color32::from_rgb(0x8E, 0x8E, 0x93),       // --app-subtext #8E8E93

            accent: Color32::from_rgb(0x00, 0x7A, 0xFF),           // iOS System Blue #007AFF
            accent_hover: Color32::from_rgb(0x00, 0x62, 0xCC),
            accent_btn_ink: Color32::WHITE,
            accent_soft: Color32::from_rgba_unmultiplied(0, 122, 255, 34),
            accent_border: Color32::from_rgba_unmultiplied(0, 122, 255, 110),
            accent_text: Color32::from_rgb(0x00, 0x7A, 0xFF),
            tertiary_soft: Color32::from_rgba_unmultiplied(94, 92, 230, 32),  // iOS Indigo soft
            tertiary_text: Color32::from_rgb(0x5E, 0x5C, 0xE6),               // iOS Indigo #5E5CE6

            success: Color32::from_rgb(0x34, 0xC7, 0x59),                     // iOS Green #34C759
            success_soft: Color32::from_rgba_unmultiplied(52, 199, 89, 36),
            warning: Color32::from_rgb(0xFF, 0x9F, 0x0A),                     // iOS Orange #FF9F0A
            warning_soft: Color32::from_rgba_unmultiplied(255, 159, 10, 36),
            danger: Color32::from_rgb(0xFF, 0x3B, 0x30),                      // iOS Red #FF3B30
            danger_hover: Color32::from_rgb(0xD9, 0x2B, 0x20),
            danger_soft: Color32::from_rgba_unmultiplied(255, 59, 48, 34),

            card_shadow: Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            },
            toast_shadow: Shadow {
                offset: [0, 12],
                blur: 32,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 32),
            },
        }
    }

    /// iOS 26 Dark Palette matching `ios.html` `body.dark-mode` (`--app-bg: #000000`, `--app-card: #1C1C1E`, `#0A84FF`)
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas: Color32::from_rgb(0x00, 0x00, 0x00),           // --app-bg #000000
            header: Color32::from_rgba_unmultiplied(28, 28, 30, 236),
            surface: Color32::from_rgb(0x1C, 0x1C, 0x1E),          // --app-card #1C1C1E
            surface_subtle: Color32::from_rgb(0x2C, 0x2C, 0x2E),   // iOS dark secondary fill
            surface_elevated: Color32::from_rgb(0x3A, 0x3A, 0x3C), // iOS dark tertiary fill
            surface_hover: Color32::from_rgb(0x3A, 0x3A, 0x3C),
            input_bg: Color32::from_rgb(0x2C, 0x2C, 0x2E),

            border: Color32::from_rgba_unmultiplied(84, 84, 88, 140),        // rgba(84,84,88,0.55)
            border_strong: Color32::from_rgba_unmultiplied(142, 142, 147, 130),

            text_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),     // #FFFFFF
            text_secondary: Color32::from_rgba_unmultiplied(235, 235, 245, 210),
            text_muted: Color32::from_rgb(0x8E, 0x8E, 0x93),       // #8E8E93

            accent: Color32::from_rgb(0x0A, 0x84, 0xFF),           // iOS Dark System Blue #0A84FF
            accent_hover: Color32::from_rgb(0x38, 0x9B, 0xFF),
            accent_btn_ink: Color32::WHITE,
            accent_soft: Color32::from_rgba_unmultiplied(10, 132, 255, 50),
            accent_border: Color32::from_rgba_unmultiplied(10, 132, 255, 130),
            accent_text: Color32::from_rgb(0x40, 0x9C, 0xFF),
            tertiary_soft: Color32::from_rgba_unmultiplied(94, 92, 230, 52),
            tertiary_text: Color32::from_rgb(0x7D, 0x7A, 0xFF),

            success: Color32::from_rgb(0x30, 0xD1, 0x58),          // iOS Dark Green #30D158
            success_soft: Color32::from_rgba_unmultiplied(48, 209, 88, 46),
            warning: Color32::from_rgb(0xFF, 0x9F, 0x0A),          // iOS Orange #FF9F0A
            warning_soft: Color32::from_rgba_unmultiplied(255, 159, 10, 48),
            danger: Color32::from_rgb(0xFF, 0x45, 0x3A),           // iOS Dark Red #FF453A
            danger_hover: Color32::from_rgb(0xFF, 0x69, 0x61),
            danger_soft: Color32::from_rgba_unmultiplied(255, 69, 58, 48),

            card_shadow: Shadow::NONE,
            toast_shadow: Shadow {
                offset: [0, 12],
                blur: 32,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
            },
        }
    }

    pub fn menu_bg(&self) -> Color32 {
        if self.is_dark {
            Color32::from_rgba_unmultiplied(36, 36, 40, 236) // rgba(36,36,40,0.92)
        } else {
            Color32::from_rgba_unmultiplied(246, 246, 250, 238) // rgba(246,246,250,0.93)
        }
    }

    pub fn menu_group_sep(&self) -> Color32 {
        if self.is_dark {
            Color32::from_rgba_unmultiplied(0, 0, 0, 96)
        } else {
            Color32::from_rgba_unmultiplied(60, 60, 67, 26)
        }
    }

    pub fn ios_indigo(&self) -> Color32 {
        Color32::from_rgb(0x5E, 0x5C, 0xE6)
    }

    pub fn ios_purple(&self) -> Color32 {
        Color32::from_rgb(0xAF, 0x52, 0xDE)
    }

    #[allow(dead_code)]
    pub fn ios_yellow(&self) -> Color32 {
        Color32::from_rgb(0xFF, 0xCC, 0x00)
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::for_mode(mode);

    let cache_id = egui::Id::new("ios26_applied_theme_mode");
    let already_applied = ctx
        .data(|d| d.get_temp::<ThemeMode>(cache_id))
        .map(|prev| prev == mode)
        .unwrap_or(false);
    if already_applied {
        return p;
    }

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
    visuals.window_corner_radius = CornerRadius::same(22);
    visuals.window_stroke = Stroke::new(0.8_f32, p.border);
    visuals.window_shadow = p.toast_shadow;
    visuals.popup_shadow = p.toast_shadow;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_border);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(0.8_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(14);

    visuals.widgets.inactive.bg_fill = p.surface_subtle;
    visuals.widgets.inactive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(0.8_f32, p.border);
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
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.interaction.tooltip_delay = 0.28;
    ctx.set_style(style);

    ctx.data_mut(|d| d.insert_temp(cache_id, mode));
    p
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[cfg(windows)]
    let latin_candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ];
    #[cfg(windows)]
    let cjk_candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyhbd.ttc",
        "C:\\Windows\\Fonts\\msyh.ttf",
        "C:\\Windows\\Fonts\\Deng.ttf",
        "C:\\Windows\\Fonts\\simhei.ttf",
    ];
    #[cfg(windows)]
    let mono_candidates = [
        "C:\\Windows\\Fonts\\consola.ttf",
        "C:\\Windows\\Fonts\\lucon.ttf",
    ];

    #[cfg(target_os = "macos")]
    let latin_candidates = [
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
    ];
    #[cfg(target_os = "macos")]
    let cjk_candidates = [
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
    ];
    #[cfg(target_os = "macos")]
    let mono_candidates = [
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
    ];

    #[cfg(all(not(windows), not(target_os = "macos")))]
    let latin_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let cjk_candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ];
    #[cfg(all(not(windows), not(target_os = "macos")))]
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
