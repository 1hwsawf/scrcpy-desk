use eframe::egui::{self, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;

pub fn card_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(12))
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

pub fn page_header(ui: &mut Ui, p: &Palette, title: &str, subtitle: &str, right_content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(
                RichText::new(title)
                    .size(21.0)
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
        .inner_margin(Margin::symmetric(9, 3))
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

pub fn studio_button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    enabled: bool,
) -> Response {
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let icon_w = if icon.is_some() { 15.0 + 6.0 } else { 0.0 };
    let desired = Vec2::new((galley.size().x + icon_w + 26.0).max(74.0), 34.0);

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    let (bg, fg, stroke) = match variant {
        ButtonVariant::Primary => {
            let bg = if !enabled {
                p.border
            } else if resp.hovered() {
                p.accent_hover
            } else {
                p.accent
            };
            let fg = if enabled { Color32::WHITE } else { p.text_muted };
            (bg, fg, Stroke::NONE)
        }
        ButtonVariant::Danger => {
            let bg = if !enabled {
                p.border
            } else if resp.hovered() {
                p.danger_hover
            } else {
                p.danger
            };
            let fg = if enabled { Color32::WHITE } else { p.text_muted };
            (bg, fg, Stroke::NONE)
        }
        ButtonVariant::Secondary => {
            let bg = if resp.hovered() && enabled {
                p.surface_hover
            } else {
                p.surface
            };
            let fg = if enabled { p.text_primary } else { p.text_muted };
            let border = if resp.hovered() && enabled { p.border_strong } else { p.border };
            (bg, fg, Stroke::new(1.0_f32, border))
        }
        ButtonVariant::Subtle => {
            let bg = if resp.hovered() && enabled {
                p.accent_soft
            } else {
                p.surface_subtle
            };
            let fg = if !enabled {
                p.text_muted
            } else if resp.hovered() {
                p.accent_text
            } else {
                p.text_secondary
            };
            (bg, fg, Stroke::NONE)
        }
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(rect, CornerRadius::same(8), bg, stroke, StrokeKind::Inside);

        let content_w = galley.size().x + icon_w;
        let mut x = rect.center().x - content_w * 0.5;
        if let Some(ic) = icon {
            let ic_rect = Rect::from_center_size(Pos2::new(x + 7.5, rect.center().y), Vec2::splat(15.0));
            draw_icon(painter, ic_rect, ic, fg);
            x += 21.0;
        }
        let text_pos = Pos2::new(x, rect.center().y - galley.size().y * 0.5);
        let text_galley = painter.layout_no_wrap(label.to_string(), font, fg);
        painter.galley(text_pos, text_galley, fg);
    }

    if enabled && resp.hovered() {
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
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text_primary);
    let desired = Vec2::new((galley.size().x + 20.0).max(46.0), 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let (bg, fg, border) = if selected {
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
            CornerRadius::same(7),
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

pub fn nav_item(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    icon: Icon,
    selected: bool,
    badge: Option<&str>,
) -> Response {
    let desired = Vec2::new(ui.available_width(), 38.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let (bg, fg, stroke) = if selected {
        (p.surface, p.text_primary, Stroke::new(1.0_f32, p.border))
    } else if resp.hovered() {
        (p.surface_subtle, p.text_primary, Stroke::NONE)
    } else {
        (Color32::TRANSPARENT, p.text_secondary, Stroke::NONE)
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected {
            painter.rect(rect, CornerRadius::same(9), bg, stroke, StrokeKind::Inside);
            // Subtle accent indicator bar on the left edge
            let indicator = Rect::from_min_size(
                Pos2::new(rect.left() + 4.0, rect.center().y - 8.0),
                Vec2::new(3.0, 16.0),
            );
            painter.rect_filled(indicator, CornerRadius::same(2), p.accent);
        } else if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(9), bg);
        }

        let icon_color = if selected { p.accent } else { fg };
        let ic_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 24.0, rect.center().y),
            Vec2::splat(16.0),
        );
        draw_icon(painter, ic_rect, icon, icon_color);

        let font = FontId::proportional(13.5);
        let galley = painter.layout_no_wrap(label.to_string(), font, fg);
        painter.galley(
            Pos2::new(rect.left() + 42.0, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );

        if let Some(badge_text) = badge {
            let b_font = FontId::proportional(11.0);
            let b_galley = painter.layout_no_wrap(badge_text.to_string(), b_font, p.accent_text);
            let bw = (b_galley.size().x + 12.0).max(20.0);
            let b_rect = Rect::from_center_size(
                Pos2::new(rect.right() - bw * 0.5 - 10.0, rect.center().y),
                Vec2::new(bw, 19.0),
            );
            painter.rect_filled(b_rect, CornerRadius::same(10), p.accent_soft);
            painter.galley(b_rect.center() - b_galley.size() * 0.5, b_galley, p.accent_text);
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    resp
}

pub fn horizontal_divider(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.left(), rect.center().y), Pos2::new(rect.right(), rect.center().y)],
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
