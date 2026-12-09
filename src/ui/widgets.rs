use eframe::egui::{
    self, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;

#[derive(Clone, Copy)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
    Subtle,
}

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
    let font = FontId::proportional(if height >= 40.0 { 15.0 } else { 13.5 });
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.text_primary);
    let icon_w = if icon.is_some() { 15.0 + 7.0 } else { 0.0 };
    let auto_w = (galley.size().x + icon_w + 26.0).max(74.0);
    let desired = Vec2::new(forced_width.unwrap_or(auto_w), height);

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), enabled && resp.hovered());
    let is_down = enabled && resp.is_pointer_button_down_on();
    // Match `ios.html` button tactile `transform: scale(0.96)` on active press
    let draw_rect = if is_down {
        Rect::from_center_size(rect.center(), rect.size() * 0.96)
    } else {
        rect
    };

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
            let fg = if enabled {
                p.accent_btn_ink
            } else {
                p.text_muted
            };
            (bg, fg, Stroke::NONE)
        }
        ButtonVariant::Danger => {
            if p.is_dark {
                let bg = if !enabled {
                    p.surface_subtle
                } else {
                    lerp_c(p.danger_soft, Color32::from_rgba_unmultiplied(255, 69, 58, 72), hover_t)
                };
                let fg = if enabled { p.danger } else { p.text_muted };
                let st = Stroke::new(1.0_f32, if enabled { p.danger } else { p.border });
                (bg, fg, st)
            } else {
                let bg = if !enabled {
                    p.border
                } else {
                    lerp_c(p.danger, p.danger_hover, hover_t)
                };
                let fg = if enabled { Color32::WHITE } else { p.text_muted };
                (bg, fg, Stroke::NONE)
            }
        }
        ButtonVariant::Secondary => {
            let bg = lerp_c(p.surface_subtle, p.surface_elevated, hover_t);
            let fg = if enabled { p.text_primary } else { p.text_muted };
            let border = lerp_c(p.border, p.border_strong, hover_t);
            (bg, fg, Stroke::new(0.8_f32, border))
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
        let rest_r = (height * 0.5).round() as u8;
        let radius = if is_down {
            (rest_r.saturating_sub(2)).max(10)
        } else {
            rest_r
        };
        painter.rect(draw_rect, CornerRadius::same(radius), bg, stroke, StrokeKind::Inside);

        let content_w = galley.size().x + icon_w;
        let mut x = draw_rect.center().x - content_w * 0.5;
        if let Some(ic) = icon {
            let ic_size = if height >= 40.0 { 16.0 } else { 14.5 };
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

/// Authentic iOS 26 Switch matching `.ios-switch` in `ios.html`:
/// `51x31` track, `#34C759` green ON state, `27px` white floating knob that widens to `32px` on active press.
pub fn studio_toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    ios_toggle(ui, p, on)
}

pub fn ios_toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let desired = Vec2::new(51.0, 31.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let how_on = ui.ctx().animate_bool_with_time(resp.id, *on, 0.16);
    let pressed = resp.is_pointer_button_down_on();
    let stretch_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("stretch"), pressed, 0.10);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let track_off = if p.is_dark {
            Color32::from_rgba_unmultiplied(120, 120, 128, 92)
        } else {
            Color32::from_rgba_unmultiplied(120, 120, 128, 56)
        };
        let track_on = p.success; // #34C759 Light / #30D158 Dark
        let bg: Color32 = egui::lerp(
            egui::Rgba::from(track_off)..=egui::Rgba::from(track_on),
            how_on,
        )
        .into();
        let r = (rect.height() * 0.5).round() as u8;
        painter.rect_filled(rect, CornerRadius::same(r), bg);

        // White thumb: 27x27 normally, widens to 32x27 toward travel interior while pressed
        let knob_w = egui::lerp(27.0_f32..=32.0_f32, stretch_t);
        let knob_h = 27.0_f32;
        let pad = 2.0_f32;
        let left_min_x = rect.left() + pad;
        let right_min_x = rect.right() - pad - knob_w;
        let knob_x = egui::lerp(left_min_x..=right_min_x, how_on);
        let knob_rect = Rect::from_min_size(
            Pos2::new(knob_x, rect.top() + pad),
            Vec2::new(knob_w, knob_h),
        );
        // Subtle Apple thumb elevation shadow
        painter.rect_filled(
            knob_rect.translate(Vec2::new(0.0, 1.5)),
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 64 } else { 36 }),
        );
        painter.rect_filled(knob_rect, CornerRadius::same(14), Color32::WHITE);
    }

    resp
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


/// Modern Android 17 Material 3 rounded checkbox with crisp vector checkmark.
pub fn studio_checkbox(ui: &mut Ui, p: &Palette, checked: &mut bool, label: &str) -> Response {
    let font = FontId::proportional(13.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, p.text_primary);
    let box_sz = 18.0_f32;
    let gap = 10.0_f32;
    let total_w = box_sz + gap + galley.size().x + 6.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 28.0), Sense::click());

    if resp.clicked() {
        *checked = !*checked;
    }

    let box_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - box_sz * 0.5),
        Vec2::splat(box_sz),
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter()
            .circle_filled(box_rect.center(), 14.0, p.surface_hover);
    }

    if *checked {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(5), p.accent);
        let c = box_rect.center();
        let stroke = Stroke::new(2.0_f32, p.accent_btn_ink);
        ui.painter().line_segment(
            [Pos2::new(c.x - 4.2, c.y + 0.2), Pos2::new(c.x - 1.0, c.y + 3.4)],
            stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(c.x - 1.0, c.y + 3.4), Pos2::new(c.x + 4.5, c.y - 3.2)],
            stroke,
        );
    } else {
        ui.painter().rect(
            box_rect,
            CornerRadius::same(5),
            p.surface,
            Stroke::new(1.5_f32, if resp.hovered() { p.accent } else { p.border_strong }),
            StrokeKind::Inside,
        );
    }

    ui.painter().galley(
        Pos2::new(box_rect.right() + gap, rect.center().y - galley.size().y * 0.5),
        galley,
        p.text_primary,
    );
    resp
}

/// Material Design 3 Expressive split-track slider with crisp vertical handle, unified hit-test, and instant drag response.
pub fn studio_slider(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    suffix: &str,
) -> Response {
    let val_text = if suffix.is_empty() {
        format!("{}", *value)
    } else {
        format!("{} {}", *value, suffix)
    };
    studio_slider_stepped(ui, p, label, value, range, 1, &val_text)
}

/// Material Design 3 Expressive slider with custom step snapping and formatted value badge.
pub fn studio_slider_stepped(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    step: u32,
    val_text: &str,
) -> Response {
    let min_v = *range.start() as f32;
    let max_v = (*range.end() as f32).max(min_v + 1.0);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(13.5)
                .color(p.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(eframe::egui::Align::Center), |ui| {
            Frame::new()
                .fill(p.accent_soft)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(val_text)
                            .size(12.0)
                            .strong()
                            .color(p.accent_text),
                    );
                });
        });
    });
    ui.add_space(6.0);

    let w = ui.available_width().max(120.0);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click_and_drag());

    let pad = 8.0_f32;
    let usable = (rect.width() - pad * 2.0).max(1.0);

    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if resp.clicked() || resp.drag_started() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - (rect.left() + pad)) / usable).clamp(0.0, 1.0);
            let raw = min_v + frac * (max_v - min_v);
            let step_f = step.max(1) as f32;
            let snapped = ((raw - min_v) / step_f).round() * step_f + min_v;
            let clamped = (snapped.round() as u32).clamp(*range.start(), *range.end());
            if clamped != *value {
                *value = clamped;
                resp.mark_changed();
            }
        }
    }

    if ui.is_rect_visible(rect) {
        let frac = ((*value as f32 - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
        let thumb_x = rect.left() + pad + frac * usable;
        let track_h = 5.0_f32;
        let track_top = rect.center().y - track_h * 0.5;

        // Inactive right track
        let full_track = Rect::from_min_max(
            Pos2::new(rect.left() + pad * 0.5, track_top),
            Pos2::new(rect.right() - pad * 0.5, track_top + track_h),
        );
        painter_rect_slider_track(ui.painter(), full_track, p.surface_subtle);

        // Active left fill
        let active_w = (thumb_x - full_track.left()).max(0.0);
        if active_w > 1.0 {
            let active_track = Rect::from_min_size(full_track.min, Vec2::new(active_w, track_h));
            ui.painter()
                .rect_filled(active_track, CornerRadius::same(3), p.accent);
        }

        // Classic floating white iOS circular knob with soft elevation shadow
        let r = if resp.dragged() { 13.0 } else if resp.hovered() { 12.2 } else { 11.5 };
        let center = Pos2::new(thumb_x, rect.center().y);
        ui.painter().circle_filled(
            center + Vec2::new(0.0, 1.5),
            r + 0.5,
            Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 80 } else { 38 }),
        );
        ui.painter().circle_filled(center, r, Color32::WHITE);
        ui.painter().circle_stroke(
            center,
            r,
            Stroke::new(0.6_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 26)),
        );
    }

    resp
}

fn painter_rect_slider_track(painter: &egui::Painter, rect: Rect, color: Color32) {
    painter.rect_filled(rect, CornerRadius::same(3), color);
}

/// iOS 26 Segmented Control pill with sliding pill highlight (`options: &[(T, &str)]`).
#[allow(dead_code)]
pub fn ios_segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    p: &Palette,
    id: egui::Id,
    selected: &mut T,
    options: &[(T, &str)],
    width: f32,
    height: f32,
) -> bool {
    let mut changed = false;
    if options.is_empty() {
        return false;
    }
    let (outer, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let track_bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(118, 118, 128, 62)
    } else {
        Color32::from_rgba_unmultiplied(118, 118, 128, 32)
    };
    let r = (height * 0.5).round() as u8;
    ui.painter().rect_filled(outer, CornerRadius::same(r), track_bg);

    let count = options.len();
    let pad = 2.5_f32;
    let inner = outer.shrink(pad);
    let seg_w = inner.width() / count as f32;
    let active_idx = options
        .iter()
        .position(|(v, _)| *v == *selected)
        .unwrap_or(0);
    let anim_idx = ui.ctx().animate_value_with_time(id, active_idx as f32, 0.16);
    let thumb_rect = Rect::from_min_size(
        Pos2::new(inner.left() + anim_idx * seg_w, inner.top()),
        Vec2::new(seg_w, inner.height()),
    );
    let tr = (inner.height() * 0.5).round() as u8;
    ui.painter().rect_filled(
        thumb_rect.translate(Vec2::new(0.0, 1.0)),
        CornerRadius::same(tr),
        Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 58 } else { 24 }),
    );
    ui.painter().rect_filled(
        thumb_rect,
        CornerRadius::same(tr),
        if p.is_dark { p.surface_elevated } else { Color32::WHITE },
    );

    for (i, (val, label)) in options.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            Pos2::new(inner.left() + i as f32 * seg_w, inner.top()),
            Vec2::new(seg_w, inner.height()),
        );
        let resp = ui.interact(seg_rect, id.with(i), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && *val != *selected {
            *selected = *val;
            changed = true;
        }
        let col = if *val == *selected {
            p.text_primary
        } else {
            p.text_secondary
        };
        ui.painter().text(
            seg_rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.5),
            col,
        );
    }
    changed
}

