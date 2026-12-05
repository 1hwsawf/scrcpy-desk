//! Material Design 3 component primitives painted on top of egui.
//!
//! Every helper follows the MD3 component spec from the `material-3` skill:
//! full-shape buttons with state layers, 52×32 switches, 18dp checkboxes,
//! expressive split-track sliders, elevated menus, and tonal cards.

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::{self, shape, with_alpha, typescale, Palette};

#[derive(Clone, Copy, PartialEq)]
pub enum ButtonVariant {
    /// Filled button — highest emphasis (`primary` + `on-primary`).
    Primary,
    /// Filled tonal button (`secondary-container` + `on-secondary-container`).
    Secondary,
    /// Outlined button — medium emphasis.
    Outlined,
    /// Text button — lowest emphasis.
    Subtle,
    /// Error / destructive filled button.
    Danger,
}

pub fn studio_button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    enabled: bool,
) -> Response {
    studio_button_sized(ui, p, label, icon, variant, enabled, None, 40.0)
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
    // MD3 Label Large for button labels.
    let font = FontId::proportional(typescale::LABEL_LARGE);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.on_surface);
    let icon_w = if icon.is_some() { 18.0 + 8.0 } else { 0.0 };
    // Horizontal padding 24dp (12dp when compact).
    let pad = if height >= 40.0 { 24.0 } else { 16.0 };
    let auto_w = (galley.size().x + icon_w + pad).max(64.0);
    let desired = Vec2::new(forced_width.unwrap_or(auto_w), height);

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), enabled && resp.hovered());
    let pressed = enabled && resp.is_pointer_button_down_on();
    let press_offset = if pressed { 1.0 } else { 0.0 };
    let draw_rect = rect.translate(Vec2::new(0.0, press_offset));

    let (bg, fg, stroke) = if !enabled {
        match variant {
            ButtonVariant::Primary | ButtonVariant::Danger => (
                mix_role(p, 0.12),
                with_alpha(p.on_surface, 0x61),
                Stroke::NONE,
            ),
            ButtonVariant::Secondary => (
                with_alpha(p.on_surface, 0x1F),
                with_alpha(p.on_surface, 0x61),
                Stroke::NONE,
            ),
            ButtonVariant::Outlined => (
                Color32::TRANSPARENT,
                with_alpha(p.on_surface, 0x61),
                Stroke::new(1.0_f32, with_alpha(p.on_surface, 0x1F)),
            ),
            ButtonVariant::Subtle => (
                Color32::TRANSPARENT,
                with_alpha(p.on_surface, 0x61),
                Stroke::NONE,
            ),
        }
    } else {
        match variant {
            ButtonVariant::Primary => (
                mix(
                    mix(p.primary, p.on_primary, hover_t * 0.08),
                    p.on_primary,
                    if pressed { 0.12 } else { 0.0 },
                ),
                p.on_primary,
                Stroke::NONE,
            ),
            ButtonVariant::Danger => (
                mix(
                    mix(p.error, p.on_error, hover_t * 0.08),
                    p.on_error,
                    if pressed { 0.12 } else { 0.0 },
                ),
                p.on_error,
                Stroke::NONE,
            ),
            ButtonVariant::Secondary => (
                mix(
                    mix(p.secondary_container, p.on_secondary_container, hover_t * 0.08),
                    p.on_secondary_container,
                    if pressed { 0.12 } else { 0.0 },
                ),
                p.on_secondary_container,
                Stroke::NONE,
            ),
            ButtonVariant::Outlined => (
                with_alpha(p.primary, (hover_t * 26.0) as u8),
                p.primary,
                Stroke::new(1.0_f32, p.outline),
            ),
            ButtonVariant::Subtle => (
                with_alpha(p.primary, (hover_t * 22.0) as u8),
                p.primary,
                Stroke::NONE,
            ),
        }
    };

    if ui.is_rect_visible(draw_rect) {
        let painter = ui.painter();
        // MD3 buttons are fully rounded pills.
        let radius = ((draw_rect.height() * 0.5).round() as u8).min(shape::FULL);
        painter.rect(draw_rect, CornerRadius::same(radius), bg, stroke, StrokeKind::Inside);

        let content_w = galley.size().x + icon_w;
        let mut x = draw_rect.center().x - content_w * 0.5;
        if let Some(ic) = icon {
            let ic_size = if height >= 40.0 { 18.0 } else { 16.0 };
            let ic_rect = Rect::from_center_size(
                Pos2::new(x + ic_size * 0.5, draw_rect.center().y),
                Vec2::splat(ic_size),
            );
            draw_icon(painter, ic_rect, ic, fg);
            x += ic_size + 8.0;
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

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    theme::mix(a, b, t)
}

/// Disabled filled-button container: 12% `on-surface` over `surface`.
fn mix_role(p: &Palette, t: f32) -> Color32 {
    mix(p.surface, p.on_surface, t)
}

/// MD3 switch: 52×32 track, 2dp outline when off, handles grow 18 → 26 with
/// an on-state checkmark.
pub fn studio_toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let desired = Vec2::new(52.0, 32.0);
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
        // Track: surface-container-highest + outline when off; primary when on.
        let track_off = p.surface_container_highest;
        let bg: Color32 = mix(track_off, p.primary, how_on);
        let border_col: Color32 = mix(p.outline, p.primary, how_on);
        let radius = rect.height() * 0.5;
        ui.painter().rect(
            rect,
            CornerRadius::same(radius as u8),
            bg,
            Stroke::new(2.0_f32, border_col),
            StrokeKind::Inside,
        );

        let knob_radius = egui::lerp(9.0..=13.0, how_on);
        let knob_x = egui::lerp((rect.left() + 16.0)..=(rect.right() - 16.0), how_on);
        let center = Pos2::new(knob_x, rect.center().y);
        let knob_col: Color32 = mix(p.outline, p.on_primary, how_on);
        ui.painter().circle_filled(center, knob_radius, knob_col);

        // Selected checkmark inside the handle.
        if how_on > 0.5 {
            let a = (((how_on - 0.5) * 2.0) * 255.0).round() as u8;
            let ic_col = with_alpha(p.primary, a);
            let st = Stroke::new(1.9_f32, ic_col);
            ui.painter().line_segment(
                [
                    Pos2::new(center.x - 4.0, center.y + 0.2),
                    Pos2::new(center.x - 1.0, center.y + 3.1),
                ],
                st,
            );
            ui.painter().line_segment(
                [
                    Pos2::new(center.x - 1.0, center.y + 3.1),
                    Pos2::new(center.x + 4.2, center.y - 3.0),
                ],
                st,
            );
        }
    }

    resp
}

/// MD3 filled text field (body-large input, label-large hint).
pub fn studio_text_edit(
    ui: &mut Ui,
    p: &Palette,
    text: &mut String,
    width: f32,
    hint: &str,
) -> Response {
    let mut inner = None;
    Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .corner_radius(CornerRadius::same(shape::SMALL))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            // Account for the 12dp horizontal inner padding on both sides.
            ui.set_width((width - 24.0).max(56.0));
            inner = Some(ui.add(
                TextEdit::singleline(text)
                    .frame(false)
                    .font(FontId::proportional(typescale::BODY_LARGE))
                    .desired_width(f32::INFINITY)
                    .hint_text(RichText::new(hint).size(typescale::BODY_LARGE).color(p.text_muted)),
            ));
        });
    inner.unwrap()
}

/// MD3 elevated menu container (surface-container, small shape, elevation 2).
pub fn fluent_menu_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface_container_high)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(shape::SMALL))
        .inner_margin(Margin::symmetric(6, 8))
        .shadow(p.toast_shadow)
}

/// MD3 menu item: 44dp row, 8dp inner shape, 8% state layer on hover.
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
    fluent_menu_item_tinted(ui, p, width, icon, None, label, hint, accent, danger)
}

pub fn fluent_menu_item_tinted(
    ui: &mut Ui,
    p: &Palette,
    width: f32,
    icon: Option<Icon>,
    icon_tint: Option<Color32>,
    label: &str,
    hint: &str,
    accent: bool,
    danger: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click());
    let hovered = resp.hovered();

    let (bg, fg, hint_fg) = if danger {
        (
            if hovered { with_alpha(p.error, 22) } else { Color32::TRANSPARENT },
            p.error,
            p.error,
        )
    } else if accent {
        (
            if hovered { p.primary_container } else { Color32::TRANSPARENT },
            if hovered { p.on_primary_container } else { p.on_surface },
            if hovered { p.on_primary_container } else { p.text_secondary },
        )
    } else {
        (
            if hovered { p.surface_container_highest } else { Color32::TRANSPARENT },
            p.on_surface,
            p.text_muted,
        )
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(shape::SMALL), bg);
        }
        let mut x = rect.left() + 12.0;
        if let Some(ic) = icon {
            let ic_rect = Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(18.0));
            let ic_col = if danger || hovered {
                fg
            } else {
                icon_tint.unwrap_or(p.on_surface_variant)
            };
            draw_icon(painter, ic_rect, ic, ic_col);
            x += 30.0;
        }
        let font = FontId::proportional(typescale::BODY_MEDIUM);
        let galley = painter.layout_no_wrap(label.to_string(), font, fg);
        painter.galley(Pos2::new(x, rect.center().y - galley.size().y * 0.5), galley, fg);

        if !hint.is_empty() {
            let hfont = FontId::proportional(typescale::LABEL_SMALL);
            let hgalley = painter.layout_no_wrap(hint.to_string(), hfont, hint_fg);
            painter.galley(
                Pos2::new(
                    rect.right() - 12.0 - hgalley.size().x,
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

/// Dividers use `outline-variant`, never `outline`.
pub fn fluent_menu_separator(ui: &mut Ui, p: &Palette, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 9.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 8.0, rect.center().y),
            Pos2::new(rect.right() - 8.0, rect.center().y),
        ],
        Stroke::new(1.0_f32, p.outline_variant),
    );
}

/// MD3 checkbox: 18dp container, 2dp outline, primary fill + on-primary check.
pub fn studio_checkbox(ui: &mut Ui, p: &Palette, checked: &mut bool, label: &str) -> Response {
    let font = FontId::proportional(typescale::BODY_MEDIUM);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, p.on_surface);
    let box_sz = 18.0_f32;
    let gap = 10.0_f32;
    let total_w = box_sz + gap + galley.size().x + 6.0;
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(total_w, 40.0), Sense::click());

    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }

    let box_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - box_sz * 0.5),
        Vec2::splat(box_sz),
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().circle_filled(
            box_rect.center(),
            18.0,
            with_alpha(p.primary, 18),
        );
    }

    if *checked {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(shape::EXTRA_SMALL), p.primary);
        let c = box_rect.center();
        let stroke = Stroke::new(2.0_f32, p.on_primary);
        ui.painter().line_segment(
            [Pos2::new(c.x - 4.6, c.y + 0.2), Pos2::new(c.x - 1.2, c.y + 3.5)],
            stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(c.x - 1.2, c.y + 3.5), Pos2::new(c.x + 4.8, c.y - 3.4)],
            stroke,
        );
    } else {
        ui.painter().rect(
            box_rect,
            CornerRadius::same(shape::EXTRA_SMALL),
            Color32::TRANSPARENT,
            Stroke::new(2.0_f32, if resp.hovered() { p.primary } else { p.outline }),
            StrokeKind::Inside,
        );
    }

    ui.painter().galley(
        Pos2::new(box_rect.right() + gap, rect.center().y - galley.size().y * 0.5),
        galley,
        p.on_surface,
    );
    resp
}

/// MD3 Expressive split-track slider: 16dp track, 4×44dp rounded handle.
pub fn studio_slider(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    suffix: &str,
) -> Response {
    let min_v = *range.start() as f32;
    let max_v = (*range.end() as f32).max(min_v + 1.0);
    let val_text = if suffix.is_empty() {
        format!("{}", *value)
    } else {
        format!("{} {}", *value, suffix)
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(typescale::BODY_MEDIUM)
                .color(p.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(val_text)
                    .size(typescale::LABEL_LARGE)
                    .strong()
                    .color(p.primary),
            );
        });
    });
    ui.add_space(4.0);

    let w = ui.available_width().max(120.0);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click_and_drag());

    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let pad = 6.0;
            let usable = (rect.width() - pad * 2.0).max(1.0);
            let frac = ((pos.x - (rect.left() + pad)) / usable).clamp(0.0, 1.0);
            let next = (min_v + frac * (max_v - min_v)).round() as u32;
            let clamped = next.clamp(*range.start(), *range.end());
            if clamped != *value {
                *value = clamped;
                resp.mark_changed();
            }
        }
    }

    if ui.is_rect_visible(rect) {
        let frac = ((*value as f32 - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
        let pad = 4.0;
        let usable = (rect.width() - pad * 2.0).max(1.0);
        let handle_x = rect.left() + pad + frac * usable;
        let track_h = 16.0_f32;
        let track_top = rect.center().y - track_h * 0.5;
        let gap = 6.0_f32;

        // Inactive track (secondary-container), active track (primary).
        let left_end = (handle_x - gap).max(rect.left());
        if left_end > rect.left() + 2.0 {
            let left_rect = Rect::from_min_max(
                Pos2::new(rect.left(), track_top),
                Pos2::new(left_end, track_top + track_h),
            );
            ui.painter().rect_filled(
                left_rect,
                CornerRadius { nw: 8, sw: 8, ne: 4, se: 4 },
                p.primary,
            );
        }

        let right_start = (handle_x + gap).min(rect.right());
        if rect.right() > right_start + 2.0 {
            let right_rect = Rect::from_min_max(
                Pos2::new(right_start, track_top),
                Pos2::new(rect.right(), track_top + track_h),
            );
            ui.painter().rect_filled(
                right_rect,
                CornerRadius { nw: 4, sw: 4, ne: 8, se: 8 },
                p.secondary_container,
            );
        }

        let handle_rect = Rect::from_center_size(
            Pos2::new(handle_x, rect.center().y),
            Vec2::new(4.0, 44.0),
        );
        ui.painter()
            .rect_filled(handle_rect, CornerRadius::same(shape::FULL), p.primary);
    }

    resp
}

/// MD3 filled card container (surface-container-low, medium shape, no shadow).
#[allow(dead_code)]
pub fn md_card_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface_container_low)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(shape::MEDIUM))
        .inner_margin(Margin::same(16))
}

/// MD3 outlined card container (outline-variant border, medium shape).
#[allow(dead_code)]
pub fn md_outlined_card_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .corner_radius(CornerRadius::same(shape::MEDIUM))
        .inner_margin(Margin::same(16))
}

/// MD3 filter chip / assist chip (small shape, 8dp side padding).
#[allow(dead_code)]
pub fn md_chip(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    icon: Option<Icon>,
    selected: bool,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(typescale::LABEL_LARGE), p.on_surface);
    let icon_w = if icon.is_some() { 18.0 + 8.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + icon_w + 24.0, 32.0),
        Sense::click(),
    );

    let (bg, fg, stroke) = if selected {
        (p.secondary_container, p.on_secondary_container, Stroke::NONE)
    } else if resp.hovered() {
        (
            p.surface_container,
            p.on_surface,
            Stroke::new(1.0_f32, p.outline),
        )
    } else {
        (Color32::TRANSPARENT, p.on_surface_variant, Stroke::new(1.0_f32, p.outline_variant))
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(shape::SMALL),
        bg,
        stroke,
        StrokeKind::Inside,
    );

    let mut x = rect.center().x - (galley.size().x + icon_w) * 0.5;
    if let Some(ic) = icon {
        let ic_rect = Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(16.0));
        draw_icon(ui.painter(), ic_rect, ic, if selected { p.on_secondary_container } else { p.primary });
        x += 26.0;
    }
    ui.painter().text(
        Pos2::new(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(typescale::LABEL_LARGE),
        fg,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
