use eframe::egui::{
    self, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::config::LaunchMode;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;

pub fn card_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(18))
        .shadow(p.card_shadow)
}

pub fn subtle_card_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
}

pub fn page_header(
    ui: &mut Ui,
    p: &Palette,
    title: &str,
    subtitle: &str,
    right_content: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(
                RichText::new(title)
                    .size(20.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new(subtitle)
                    .size(12.5)
                    .color(p.text_secondary),
            );
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            right_content(ui);
        });
    });
    ui.add_space(14.0);
}

pub fn status_pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, with_dot: bool) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(100))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if with_dot {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.0, fg);
                }
                ui.label(RichText::new(text).size(11.5).strong().color(fg));
            });
        });
}

#[derive(Clone, Copy)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Subtle,
}

/// Tactile button with smooth hover color interpolation and crisp press-down motion.
pub fn studio_button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    enabled: bool,
) -> Response {
    studio_button_sized(ui, p, label, icon, variant, enabled, None, 34.0)
}

pub fn studio_button_sized(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    enabled: bool,
    forced_width: Option<f32>,
    height: f32,
) -> Response {
    let font = FontId::proportional(if height >= 42.0 { 14.5 } else { 13.0 });
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let icon_w = if icon.is_some() { 15.0 + 7.0 } else { 0.0 };
    let auto_w = (galley.size().x + icon_w + 28.0).max(76.0);
    let desired = Vec2::new(forced_width.unwrap_or(auto_w), height);

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), enabled && resp.hovered());
    let press_offset = if enabled && resp.is_pointer_button_down_on() {
        1.2
    } else {
        0.0
    };
    let draw_rect = rect.translate(Vec2::new(0.0, press_offset));

    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };

    let (bg, fg, stroke) = match variant {
        ButtonVariant::Primary => {
            let bg = if !enabled {
                p.border
            } else {
                lerp_c(p.accent, p.accent_hover, hover_t)
            };
            let fg = if enabled { Color32::WHITE } else { p.text_muted };
            (bg, fg, Stroke::NONE)
        }
        ButtonVariant::Danger => {
            let bg = if !enabled {
                p.border
            } else {
                lerp_c(p.danger, p.danger_hover, hover_t)
            };
            let fg = if enabled { Color32::WHITE } else { p.text_muted };
            (bg, fg, Stroke::NONE)
        }
        ButtonVariant::Secondary => {
            let bg = lerp_c(p.surface, p.surface_hover, hover_t);
            let fg = if enabled { p.text_primary } else { p.text_muted };
            let border = lerp_c(p.border, p.border_strong, hover_t);
            (bg, fg, Stroke::new(1.0_f32, border))
        }
        ButtonVariant::Subtle => {
            let bg = lerp_c(p.surface_subtle, p.accent_soft, hover_t);
            let fg = if !enabled {
                p.text_muted
            } else {
                lerp_c(p.text_secondary, p.accent_text, hover_t)
            };
            (bg, fg, Stroke::NONE)
        }
    };

    if ui.is_rect_visible(draw_rect) {
        let painter = ui.painter();
        let radius = if height >= 42.0 { 11 } else { 9 };
        painter.rect(draw_rect, CornerRadius::same(radius), bg, stroke, StrokeKind::Inside);

        let content_w = galley.size().x + icon_w;
        let mut x = draw_rect.center().x - content_w * 0.5;
        if let Some(ic) = icon {
            let ic_size = if height >= 42.0 { 16.5 } else { 15.0 };
            let ic_rect = Rect::from_center_size(
                Pos2::new(x + ic_size * 0.5, draw_rect.center().y),
                Vec2::splat(ic_size),
            );
            draw_icon(painter, ic_rect, ic, fg);
            x += ic_size + 7.0;
        }
        let text_galley = painter.layout_no_wrap(label.to_string(), font, fg);
        let text_pos = Pos2::new(x, draw_rect.center().y - text_galley.size().y * 0.5);
        painter.galley(text_pos, text_galley, fg);
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    resp
}

/// Tactile vertical tile button (Icon stacked above crisp label) for Focus Deck tools.
pub fn tool_tile_button(
    ui: &mut Ui,
    p: &Palette,
    icon: Icon,
    label: &str,
    width: f32,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 64.0), sense);

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), enabled && resp.hovered());
    let press_y = if enabled && resp.is_pointer_button_down_on() {
        1.5
    } else {
        -hover_t * 1.2
    };
    let draw_rect = rect.translate(Vec2::new(0.0, press_y));

    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };

    let bg = if !enabled {
        p.surface_subtle
    } else {
        lerp_c(p.surface_subtle, p.accent_soft, hover_t * 0.75)
    };
    let border = if !enabled {
        p.border
    } else {
        lerp_c(p.border, p.accent_border, hover_t)
    };
    let ic_fg = if !enabled {
        p.text_muted
    } else {
        lerp_c(p.text_secondary, p.accent_text, hover_t)
    };
    let txt_fg = if !enabled {
        p.text_muted
    } else {
        lerp_c(p.text_primary, p.accent_text, hover_t * 0.8)
    };

    if ui.is_rect_visible(draw_rect) {
        let painter = ui.painter();
        painter.rect(
            draw_rect,
            CornerRadius::same(11),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let ic_rect = Rect::from_center_size(
            Pos2::new(draw_rect.center().x, draw_rect.top() + 23.0),
            Vec2::splat(18.0),
        );
        draw_icon(painter, ic_rect, icon, ic_fg);

        let galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(12.0), txt_fg);
        painter.galley(
            Pos2::new(
                draw_rect.center().x - galley.size().x * 0.5,
                draw_rect.bottom() - galley.size().y - 10.0,
            ),
            galley,
            txt_fg,
        );
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    resp
}

/// Tactile hardware remote key (compact icon + short label) with instant press depression.
pub fn remote_key_button(
    ui: &mut Ui,
    p: &Palette,
    icon: Icon,
    label: &str,
    width: f32,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 48.0), sense);

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), enabled && resp.hovered());
    let press_y = if enabled && resp.is_pointer_button_down_on() {
        1.6
    } else {
        -hover_t * 0.8
    };
    let draw_rect = rect.translate(Vec2::new(0.0, press_y));

    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };

    let bg = if !enabled {
        p.surface_subtle
    } else {
        lerp_c(p.surface_subtle, p.surface_hover, hover_t)
    };
    let border = if !enabled {
        p.border
    } else {
        lerp_c(p.border, p.accent_border, hover_t)
    };
    let fg = if !enabled {
        p.text_muted
    } else {
        lerp_c(p.text_secondary, p.accent_text, hover_t)
    };

    if ui.is_rect_visible(draw_rect) {
        let painter = ui.painter();
        painter.rect(
            draw_rect,
            CornerRadius::same(10),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let ic_rect = Rect::from_center_size(
            Pos2::new(draw_rect.center().x, draw_rect.top() + 17.0),
            Vec2::splat(14.5),
        );
        draw_icon(painter, ic_rect, icon, fg);

        let galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(11.0), fg);
        painter.galley(
            Pos2::new(
                draw_rect.center().x - galley.size().x * 0.5,
                draw_rect.bottom() - galley.size().y - 6.0,
            ),
            galley,
            fg,
        );
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    resp
}

/// Smooth animated 3-way sliding segmented control for `实体主屏` | `虚拟屏` | `摄像头`.
pub fn sliding_mode_switch(ui: &mut Ui, p: &Palette, mode: &mut LaunchMode, width: f32) -> bool {
    let mut changed = false;
    let height = 38.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        p.surface_subtle,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    let pad = 3.0;
    let seg_w = (rect.width() - pad * 2.0) / 3.0;
    let seg_h = height - pad * 2.0;

    let modes = [
        (LaunchMode::Physical, "实体主屏", "mode_phys"),
        (LaunchMode::VirtualDisplay, "虚拟屏", "mode_vd"),
        (LaunchMode::Camera, "摄像头", "mode_cam"),
    ];

    let mut seg_rects = [Rect::NOTHING; 3];
    for (i, (m, _, id_salt)) in modes.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + pad + seg_w * i as f32, rect.top() + pad),
            Vec2::new(seg_w, seg_h),
        );
        seg_rects[i] = r;
        let resp = ui.interact(r, ui.id().with(*id_salt), Sense::click());
        if resp.clicked() && *mode != *m {
            *mode = *m;
            changed = true;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    let target = match *mode {
        LaunchMode::Physical => 0.0_f32,
        LaunchMode::VirtualDisplay => 1.0_f32,
        LaunchMode::Camera => 2.0_f32,
    };
    let slide_t = ui
        .ctx()
        .animate_value_with_time(ui.id().with("mode_slide_3way"), target, 0.22);

    let thumb_x = rect.left() + pad + seg_w * slide_t;
    let thumb_rect = Rect::from_min_size(Pos2::new(thumb_x, rect.top() + pad), Vec2::new(seg_w, seg_h));
    ui.painter().rect(
        thumb_rect,
        CornerRadius::same(8),
        p.surface,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };

    for (i, (_, label, _)) in modes.iter().enumerate() {
        let closeness = (1.0 - (slide_t - i as f32).abs()).clamp(0.0, 1.0);
        let fg = lerp_c(p.text_secondary, p.accent_text, closeness);
        let galley = ui
            .painter()
            .layout_no_wrap((*label).to_string(), FontId::proportional(12.5), fg);
        ui.painter().galley(
            seg_rects[i].center() - galley.size() * 0.5,
            galley,
            fg,
        );
    }

    changed
}

/// Top header device pill tab (Proposal C Focus Switcher).
pub fn device_pill_tab(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    dot_color: Color32,
    selected: bool,
) -> Response {
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.text_primary);
    let desired = Vec2::new(galley.size().x + 38.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), resp.hovered());
    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };

    let (bg, border, fg) = if selected {
        (p.accent_soft, p.accent_border, p.accent_text)
    } else {
        (
            lerp_c(p.surface_subtle, p.surface_hover, hover_t),
            lerp_c(p.border, p.border_strong, hover_t),
            lerp_c(p.text_secondary, p.text_primary, hover_t),
        )
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(100),
            bg,
            Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border),
            StrokeKind::Inside,
        );
        painter.circle_filled(Pos2::new(rect.left() + 14.0, rect.center().y), 3.6, dot_color);
        let text_galley = painter.layout_no_wrap(label.to_string(), font, fg);
        painter.galley(
            Pos2::new(rect.left() + 24.0, rect.center().y - text_galley.size().y * 0.5),
            text_galley,
            fg,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Top header compact navigation pill button.
pub fn header_nav_pill(
    ui: &mut Ui,
    p: &Palette,
    icon: Icon,
    label: &str,
    selected: bool,
    badge_count: usize,
) -> Response {
    let font = FontId::proportional(12.5);
    let badge_str = if badge_count > 0 {
        format!(" {}", badge_count)
    } else {
        String::new()
    };
    let full = format!("{}{}", label, badge_str);
    let galley = ui
        .painter()
        .layout_no_wrap(full.clone(), font.clone(), p.text_primary);
    let desired = Vec2::new(galley.size().x + 40.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), resp.hovered());
    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };

    let (bg, border, fg) = if selected {
        (p.accent_soft, p.accent_border, p.accent_text)
    } else {
        (
            lerp_c(p.surface, p.surface_hover, hover_t),
            lerp_c(p.border, p.border_strong, hover_t),
            lerp_c(p.text_secondary, p.text_primary, hover_t),
        )
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(9),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let ic_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 16.0, rect.center().y),
            Vec2::splat(14.5),
        );
        draw_icon(painter, ic_rect, icon, fg);

        let text_galley = painter.layout_no_wrap(full, font, fg);
        painter.galley(
            Pos2::new(rect.left() + 29.0, rect.center().y - text_galley.size().y * 0.5),
            text_galley,
            fg,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn icon_action_button(
    ui: &mut Ui,
    p: &Palette,
    icon: Icon,
    tooltip: &str,
    active: bool,
    danger: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), sense);

    let (bg, fg, border) = if !enabled {
        (p.surface_subtle, p.text_muted, p.border)
    } else if danger {
        if resp.hovered() {
            (p.danger_soft, p.danger, p.danger)
        } else {
            (p.surface, p.danger, p.border)
        }
    } else if active {
        (p.accent_soft, p.accent_text, p.accent)
    } else if resp.hovered() {
        (p.surface_hover, p.text_primary, p.border_strong)
    } else {
        (p.surface, p.text_secondary, p.border)
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(8),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let ic_rect = Rect::from_center_size(rect.center(), Vec2::splat(15.5));
        draw_icon(painter, ic_rect, icon, fg);
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    resp.on_hover_text(tooltip)
}

pub fn studio_toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let desired = Vec2::new(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    if ui.is_rect_visible(rect) {
        let bg = egui::lerp(
            egui::Rgba::from(p.border_strong)..=egui::Rgba::from(p.accent),
            how_on,
        );
        let bg_color: Color32 = bg.into();
        let radius = rect.height() * 0.5;
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius as u8), bg_color);

        let knob_radius = radius - 3.0;
        let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        ui.painter()
            .circle_filled(Pos2::new(knob_x, rect.center().y), knob_radius, Color32::WHITE);
    }

    resp
}

pub fn segmented_chip(ui: &mut Ui, p: &Palette, label: &str, selected: bool) -> Response {
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.text_primary);
    let desired = Vec2::new((galley.size().x + 22.0).max(48.0), 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let (bg, fg, border) = if selected {
        (p.accent_soft, p.accent_text, p.accent_border)
    } else if resp.hovered() {
        (p.surface_hover, p.text_primary, p.border_strong)
    } else {
        (p.surface, p.text_secondary, p.border)
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(8),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let text_galley = painter.layout_no_wrap(label.to_string(), font, fg);
        let pos = rect.center() - text_galley.size() * 0.5;
        painter.galley(pos, text_galley, fg);
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    resp
}

pub fn setting_toggle_row(
    ui: &mut Ui,
    p: &Palette,
    title: &str,
    description: &str,
    value: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.5;
            ui.label(RichText::new(title).size(13.0).strong().color(p.text_primary));
            ui.label(RichText::new(description).size(11.5).color(p.text_muted));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if studio_toggle(ui, p, value).changed() {
                changed = true;
            }
        });
    });
    changed
}

pub fn horizontal_divider(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0_f32, p.border),
    );
}

pub fn studio_text_edit(
    ui: &mut Ui,
    p: &Palette,
    text: &mut String,
    width: f32,
    hint: &str,
) -> Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .desired_width(width)
            .margin(Margin::symmetric(10, 7))
            .hint_text(RichText::new(hint).color(p.text_muted)),
    )
}

/// Sleek, Light/Dark theme-adapted Fluent context menu container.
pub fn fluent_menu_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::same(6))
        .shadow(p.toast_shadow)
}

/// Crisp hoverable row inside a Fluent context menu with optional icon and right-aligned shortcut hint.
pub fn fluent_menu_item(
    ui: &mut Ui,
    p: &Palette,
    width: f32,
    icon: Option<Icon>,
    label: &str,
    hint: &str,
    accent: bool,
    danger: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 31.0), Sense::click());
    let hovered = resp.hovered();

    let (bg, fg, hint_fg) = if danger {
        if hovered {
            (p.danger_soft, p.danger, p.danger)
        } else {
            (Color32::TRANSPARENT, p.danger, p.danger)
        }
    } else if accent {
        if hovered {
            (p.accent, Color32::WHITE, Color32::from_rgba_unmultiplied(255, 255, 255, 210))
        } else {
            (p.accent_soft, p.accent_text, p.accent_text)
        }
    } else if hovered {
        (p.accent_soft, p.accent_text, p.accent_text)
    } else {
        (Color32::TRANSPARENT, p.text_primary, p.text_muted)
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(8), bg);
        }
        let mut x = rect.left() + 10.0;
        if let Some(ic) = icon {
            let ic_rect = Rect::from_center_size(Pos2::new(x + 7.0, rect.center().y), Vec2::splat(14.0));
            draw_icon(painter, ic_rect, ic, fg);
            x += 22.0;
        }
        let font = FontId::proportional(12.5);
        let galley = painter.layout_no_wrap(label.to_string(), font, fg);
        painter.galley(Pos2::new(x, rect.center().y - galley.size().y * 0.5), galley, fg);

        if !hint.is_empty() {
            let hfont = FontId::proportional(10.5);
            let hgalley = painter.layout_no_wrap(hint.to_string(), hfont, hint_fg);
            painter.galley(
                Pos2::new(
                    rect.right() - 10.0 - hgalley.size().x,
                    rect.center().y - hgalley.size().y * 0.5,
                ),
                hgalley,
                hint_fg,
            );
        }
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn fluent_menu_separator(ui: &mut Ui, p: &Palette, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 9.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 8.0, rect.center().y),
            Pos2::new(rect.right() - 8.0, rect.center().y),
        ],
        Stroke::new(1.0_f32, p.border),
    );
}
