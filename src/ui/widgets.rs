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
                    lerp_c(p.danger_soft, Color32::from_rgb(0x3D, 0x24, 0x2A), hover_t)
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
        let rest_r = (height * 0.5).round() as u8;
        let radius = if enabled && resp.is_pointer_button_down_on() {
            12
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

/// Material Design 3 Switch (52×30 pill: OFF outline + r=7.5 thumb, ON primary fill + r=11 thumb + ✓, hover/press halo).
pub fn studio_toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let desired = Vec2::new(52.0, 30.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let how_on = ui.ctx().animate_bool_with_time(resp.id, *on, 0.16);
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let pressed = resp.is_pointer_button_down_on();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let track_off = if p.is_dark {
            Color32::from_rgb(0x2B, 0x30, 0x3B)
        } else {
            Color32::from_rgb(0xE6, 0xE8, 0xF0)
        };
        let border_off = if p.is_dark {
            Color32::from_rgb(0x8E, 0x91, 0x9B)
        } else {
            Color32::from_rgb(0x74, 0x77, 0x7F)
        };
        let bg: Color32 = egui::lerp(
            egui::Rgba::from(track_off)..=egui::Rgba::from(p.accent),
            how_on,
        )
        .into();
        let border_col: Color32 = egui::lerp(
            egui::Rgba::from(border_off)..=egui::Rgba::from(p.accent),
            how_on,
        )
        .into();
        let radius = (rect.height() * 0.5).round() as u8;
        painter.rect(
            rect,
            CornerRadius::same(radius),
            bg,
            Stroke::new(1.8_f32, border_col),
            StrokeKind::Inside,
        );

        // Authentic M3 thumb morph: r=7.5 (15px) when OFF -> r=11.0 (22px) when ON, +1.5px when pressed
        let base_r = egui::lerp(7.5_f32..=11.0_f32, how_on);
        let knob_radius = if pressed { base_r + 1.5 } else { base_r };
        let knob_x = egui::lerp((rect.left() + 15.0)..=(rect.right() - 15.0), how_on);
        let center = Pos2::new(knob_x, rect.center().y);

        // M3 hover / press state layer halo
        if hover_t > 0.01 || pressed {
            let halo_alpha = if pressed { 38 } else { (hover_t * 24.0) as u8 };
            let halo_base = if *on { p.accent } else { p.text_secondary };
            painter.circle_filled(
                center,
                16.0,
                Color32::from_rgba_unmultiplied(
                    halo_base.r(),
                    halo_base.g(),
                    halo_base.b(),
                    halo_alpha,
                ),
            );
        }

        let off_knob = if p.is_dark {
            Color32::from_rgb(0x9C, 0xA3, 0xAF)
        } else {
            Color32::from_rgb(0x74, 0x77, 0x7F)
        };
        let on_knob = if p.is_dark {
            p.accent_btn_ink
        } else {
            Color32::WHITE
        };
        let knob_col: Color32 = egui::lerp(
            egui::Rgba::from(off_knob)..=egui::Rgba::from(on_knob),
            how_on,
        )
        .into();
        painter.circle_filled(center, knob_radius, knob_col);

        // Crisp M3 vector ✓ inside thumb when ON
        if how_on > 0.5 {
            let a = (((how_on - 0.5) * 2.0) * 255.0).round() as u8;
            let ic_col = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), a);
            let st = Stroke::new(1.9_f32, ic_col);
            painter.line_segment(
                [
                    Pos2::new(center.x - 4.0, center.y + 0.2),
                    Pos2::new(center.x - 1.0, center.y + 3.2),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 1.0, center.y + 3.2),
                    Pos2::new(center.x + 4.3, center.y - 3.1),
                ],
                st,
            );
        }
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

/// Material 3 standard elevated popup menu container.
pub fn fluent_menu_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(
            p.border_strong.r(),
            p.border_strong.g(),
            p.border_strong.b(),
            100,
        )))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(6))
        .shadow(p.toast_shadow)
}

/// Crisp hoverable row inside a Material 3 popup menu with optional icon and right-aligned hint.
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    let hovered = resp.hovered();

    let (bg, fg, hint_fg) = if danger {
        if hovered {
            (p.danger_soft, p.danger, p.danger)
        } else {
            (Color32::TRANSPARENT, p.danger, p.danger)
        }
    } else if accent {
        if hovered {
            (p.accent, p.accent_btn_ink, p.accent_btn_ink)
        } else {
            (p.accent_soft, p.text_primary, p.text_secondary)
        }
    } else if hovered {
        (p.accent_soft, p.text_primary, p.text_secondary)
    } else {
        (Color32::TRANSPARENT, p.text_primary, p.text_muted)
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(8), bg);
        }
        let mut x = rect.left() + 12.0;
        if let Some(ic) = icon {
            let ic_rect = Rect::from_center_size(Pos2::new(x + 8.0, rect.center().y), Vec2::splat(16.0));
            let ic_col = if danger || hovered {
                fg
            } else {
                icon_tint.unwrap_or(p.text_secondary)
            };
            draw_icon(painter, ic_rect, ic, ic_col);
            x += 26.0;
        }
        let font = FontId::proportional(13.5);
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
        Stroke::new(1.0_f32, p.border_strong),
    );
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
        let handle_x = rect.left() + pad + frac * usable;
        let track_h = 14.0_f32;
        let track_top = rect.center().y - track_h * 0.5;
        let gap = 6.0_f32;

        // Left active track
        let left_end = (handle_x - gap).max(rect.left());
        if left_end > rect.left() + 2.0 {
            let left_rect = Rect::from_min_max(
                Pos2::new(rect.left(), track_top),
                Pos2::new(left_end, track_top + track_h),
            );
            ui.painter().rect_filled(
                left_rect,
                CornerRadius { nw: 7, sw: 7, ne: 3, se: 3 },
                p.accent,
            );
        }

        // Right inactive track
        let right_start = (handle_x + gap).min(rect.right());
        if rect.right() > right_start + 2.0 {
            let right_rect = Rect::from_min_max(
                Pos2::new(right_start, track_top),
                Pos2::new(rect.right(), track_top + track_h),
            );
            ui.painter().rect_filled(
                right_rect,
                CornerRadius { nw: 3, sw: 3, ne: 7, se: 7 },
                p.accent_soft,
            );
        }

        // M3 Expressive vertical pill handle (widens slightly & adds subtle halo when hovered/dragged)
        let handle_w = if resp.dragged() { 5.5 } else if resp.hovered() { 4.8 } else { 4.0 };
        let handle_h = if resp.dragged() { 28.0 } else { 26.0 };
        let handle_rect = Rect::from_center_size(
            Pos2::new(handle_x, rect.center().y),
            Vec2::new(handle_w, handle_h),
        );
        if resp.hovered() || resp.dragged() {
            let halo = Color32::from_rgba_unmultiplied(
                p.accent.r(),
                p.accent.g(),
                p.accent.b(),
                if resp.dragged() { 40 } else { 24 },
            );
            ui.painter().rect_filled(
                handle_rect.expand(4.0),
                CornerRadius::same(6),
                halo,
            );
        }
        ui.painter()
            .rect_filled(handle_rect, CornerRadius::same(3), p.accent);
    }

    resp
}

