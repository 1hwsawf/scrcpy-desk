pub mod deck;
pub mod files;
pub mod icons;
pub mod preferences;
pub mod theme;
pub mod widgets;
pub mod wireless;

use std::f32::consts::TAU;
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Mesh, Order, Pos2, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, Vec2,
};

use crate::adb::DeviceState;
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp, ThemeRevealState};
use crate::config::{CloseAction, LaunchMode};
use crate::i18n::t;
use crate::paths;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, studio_checkbox, ButtonVariant};

pub fn render_root(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    // Ensure Material You wallpaper texture is loaded
    app.ensure_wallpaper_texture(ctx);

    // 1. Full-bleed Portrait Canvas (Cool-Slate Frosted Gradient / Dark Material You Wallpaper + Dynamic Stage)
    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.canvas).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            let full = ui.max_rect();
            draw_immersive_background(app, ui, full, p);
            render_top_glass_bar(app, ui, full, p);
        });

    // 2. Active Sheet Overlay
    match app.active_tab {
        ActiveTab::Deck => deck::render_immersive_deck(app, ctx, p),
        ActiveTab::Files => files::render_files_sheet(app, ctx, p),
        ActiveTab::Wireless => wireless::render_wireless_sheet(app, ctx, p),
    }

    // 3. Full-Window Native iOS/Android 15+ `投屏设置` App Overlay (GPU-composited Push/Pop)
    preferences::render_fullscreen_settings(app, ctx, p);

    // 4. Device Switcher Modal Dialog
    if app.device_dropdown_open && !app.settings_open {
        render_device_dropdown(app, ctx, p);
    }

    // 5. Redesigned Animated Right-Click Context Menus (with 160ms self-dismiss guard + smart flip)
    render_context_menus(app, ctx, p);

    // 6. Modals
    if app.editing_alias_serial.is_some() {
        render_alias_modal(app, ctx, p);
    }
    if app.editing_app_override.is_some() {
        deck::render_app_override_modal(app, ctx, p);
    }
    if app.show_close_dialog {
        render_close_choice_dialog(app, ctx, p);
    }

    // 7. Frosted Drag-and-Drop Overlay (Order::Tooltip so it covers Files & Deck cleanly)
    if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
        render_drop_overlay_layer(app, ctx, p);
    }

    // 8. Toasts & Fixed 1:1 Circular Theme Reveal
    render_toasts(app, ctx, p);
    if let Some(ThemeRevealState::Animating {
        origin,
        started_at,
        old_tex,
    }) = app.theme_reveal.clone()
    {
        render_true_circular_reveal(ctx, origin, started_at, &old_tex);
    }
}

/// Renders the background + dynamic mode-aware central preview stage:
/// - Light Mode: soft cool-gray gradient (#EEF2F6 -> #E2E8F0) with subtle atmospheric shimmer for frosted glass depth
/// - Dark Mode: preserved Pixel Material You dark wallpaper & veil
fn draw_immersive_background(app: &mut ScrcpyDeskApp, ui: &mut egui::Ui, rect: Rect, p: &Palette) {
    let painter = ui.painter();

    if !p.is_dark {
        // Refined iOS/macOS cool-slate vertical gradient (#EEF2F6 -> #E8EEF5 -> #E2E8F0)
        let top_c = Color32::from_rgb(0xEE, 0xF2, 0xF6);
        let mid_c = Color32::from_rgb(0xE8, 0xEE, 0xF5);
        let bot_c = Color32::from_rgb(0xE2, 0xE8, 0xF0);
        let mid_y = rect.top() + rect.height() * 0.52;
        let mut grad = Mesh::default();
        grad.colored_vertex(rect.left_top(), top_c);
        grad.colored_vertex(rect.right_top(), top_c);
        grad.colored_vertex(Pos2::new(rect.left(), mid_y), mid_c);
        grad.colored_vertex(Pos2::new(rect.right(), mid_y), mid_c);
        grad.colored_vertex(rect.left_bottom(), bot_c);
        grad.colored_vertex(rect.right_bottom(), bot_c);
        grad.add_triangle(0, 1, 2);
        grad.add_triangle(1, 3, 2);
        grad.add_triangle(2, 3, 4);
        grad.add_triangle(3, 5, 4);
        painter.add(Shape::mesh(grad));

        // Ultra-soft ambient cool-blue & ice-slate shimmer orbs so frosted glass cards visibly float
        let orb1 = Pos2::new(rect.left() + rect.width() * 0.22, rect.top() + rect.height() * 0.24);
        let orb2 = Pos2::new(rect.left() + rect.width() * 0.80, rect.top() + rect.height() * 0.54);
        for (c, base_r, col) in [
            (orb1, rect.width() * 0.42, Color32::from_rgb(0x3B, 0x82, 0xF6)),
            (orb2, rect.width() * 0.38, Color32::from_rgb(0x0E, 0xA5, 0xE9)),
        ] {
            for (scale, alpha) in [(1.0_f32, 7u8), (0.68, 10u8), (0.40, 11u8)] {
                painter.circle_filled(
                    c,
                    base_r * scale,
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha),
                );
            }
        }
    } else {
        // Dark Mode preserved untouched
        if let Some(wp) = &app.wallpaper_texture {
            let ts = wp.size_vec2();
            if ts.x > 1.0 && ts.y > 1.0 {
                let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
                let draw_w = ts.x * scale;
                let draw_h = ts.y * scale;
                let uv_w = (rect.width() / draw_w).clamp(0.0, 1.0);
                let uv_h = (rect.height() / draw_h).clamp(0.0, 1.0);
                let uv = Rect::from_min_max(
                    Pos2::new((1.0 - uv_w) * 0.5, (1.0 - uv_h) * 0.5),
                    Pos2::new(1.0 - (1.0 - uv_w) * 0.5, 1.0 - (1.0 - uv_h) * 0.5),
                );
                painter.image(wp.id(), rect, uv, Color32::WHITE);
            }
        }
        painter.rect_filled(
            rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0x11, 0x13, 0x18, 145),
        );
    }

    // Only draw the central stage when Deck is visible and the bottom drawer isn't covering it
    let is_wide = rect.width() >= 680.0;
    if app.active_tab != ActiveTab::Deck
        || app.settings_open
        || (!is_wide && app.app_drawer_anim > 0.45)
    {
        return;
    }

    let stage = if is_wide {
        // Wide mode: center inside Left Control Column above controls
        Rect::from_min_max(
            Pos2::new(rect.left() + 18.0, rect.top() + 72.0),
            Pos2::new(
                rect.left() + 342.0,
                (rect.bottom() - 256.0).max(rect.top() + 190.0),
            ),
        )
    } else {
        // Portrait mode: center strictly between top bar and collapsed bottom sheet
        Rect::from_min_max(
            Pos2::new(rect.left() + 16.0, rect.top() + 68.0),
            Pos2::new(
                rect.right() - 16.0,
                (rect.bottom() - 262.0).max(rect.top() + 200.0),
            ),
        )
    };

    if stage.width() < 120.0 || stage.height() < 100.0 {
        return;
    }

    match app.config.launch_mode {
        LaunchMode::Physical => draw_physical_preview_stage(app, ui, stage, p),
        LaunchMode::VirtualDisplay => draw_virtual_display_stage(app, ui, stage, p),
        LaunchMode::Camera => draw_camera_preview_stage(app, ui, stage, p),
    }
}

/// Physical Mirror mode central stage: live rounded smartphone screenshot or minimalist device card.
fn draw_physical_preview_stage(app: &ScrcpyDeskApp, ui: &egui::Ui, stage: Rect, p: &Palette) {
    let painter = ui.painter();
    let preview_tex = app
        .selected_serial
        .as_ref()
        .and_then(|s| app.preview_textures.get(s));

    if let Some(tex) = preview_tex {
        let ts = tex.size_vec2();
        if ts.x > 1.0 && ts.y > 1.0 {
            let inset_stage = stage.shrink2(Vec2::new(4.0, 8.0));
            let scale = (inset_stage.width() / ts.x).min(inset_stage.height() / ts.y);
            let draw_size = Vec2::new(ts.x * scale, ts.y * scale);
            let draw_rect = Rect::from_center_size(inset_stage.center(), draw_size);

            painter.rect_filled(
                draw_rect.translate(Vec2::new(0.0, 4.0)).expand(2.0),
                CornerRadius::same(18),
                Color32::from_rgba_unmultiplied(15, 23, 42, 42),
            );
            egui::Image::from_texture((tex.id(), draw_size))
                .corner_radius(CornerRadius::same(18))
                .paint_at(ui, draw_rect);
            painter.rect_stroke(
                draw_rect,
                CornerRadius::same(18),
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                ),
                StrokeKind::Inside,
            );
            return;
        }
    }

    // Minimalist rounded smartphone frame placeholder when waiting for screenshot or offline
    let lang = app.config.language;
    let phone_h = (stage.height() - 16.0).clamp(150.0, 270.0);
    let phone_w = (phone_h * 0.48).min(stage.width() - 32.0).max(118.0);
    let phone_r = Rect::from_center_size(stage.center(), Vec2::new(phone_w, phone_h));

    let shell_bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(0x1E, 0x22, 0x2C, 226)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 224)
    };
    let shell_stroke = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(25, 36, 58, 28)
    };
    painter.rect_filled(
        phone_r.translate(Vec2::new(0.0, 4.0)),
        CornerRadius::same(24),
        Color32::from_rgba_unmultiplied(15, 23, 42, if p.is_dark { 60 } else { 26 }),
    );
    painter.rect(
        phone_r,
        CornerRadius::same(24),
        shell_bg,
        Stroke::new(1.2_f32, shell_stroke),
        StrokeKind::Inside,
    );
    // Top speaker notch pill
    let notch = Rect::from_center_size(
        Pos2::new(phone_r.center().x, phone_r.top() + 14.0),
        Vec2::new(34.0, 4.5),
    );
    painter.rect_filled(notch, CornerRadius::same(3), p.border_strong);

    // Center smartphone badge
    let badge_c = Pos2::new(phone_r.center().x, phone_r.center().y - 12.0);
    painter.circle_filled(badge_c, 24.0, p.accent_soft);
    draw_icon(
        painter,
        Rect::from_center_size(badge_c, Vec2::splat(22.0)),
        Icon::Smartphone,
        p.accent_text,
    );
    let has_dev = app
        .selected_device()
        .is_some_and(|d| d.state == DeviceState::Online);
    let hint = if has_dev {
        t(lang, "主屏预览就绪", "Screen Ready")
    } else {
        t(lang, "等待连接设备", "No Device")
    };
    painter.text(
        Pos2::new(phone_r.center().x, phone_r.center().y + 26.0),
        Align2::CENTER_CENTER,
        hint,
        FontId::proportional(12.0),
        p.text_secondary,
    );
}

/// Computes the space-optimal `(cols, rows)` grid layout for `count` cards inside `avail`.
fn compute_optimal_vd_grid(count: usize, avail: Vec2, gap: f32) -> (usize, usize) {
    if count <= 1 {
        return (1, 1);
    }
    let max_cols = count.min(4);
    let mut best_cols = 2usize.min(count);
    let mut best_score = f32::NEG_INFINITY;

    for cols in 1..=max_cols {
        let rows = (count + cols - 1) / cols;
        let cw = (avail.x - gap * (cols.saturating_sub(1) as f32)) / cols as f32;
        let ch = (avail.y - gap * (rows.saturating_sub(1) as f32)) / rows as f32;
        if cw < 64.0 || ch < 64.0 {
            continue;
        }
        let area = cw * ch;
        let ratio = (cw / ch).max(ch / cw);
        // Prefer balanced cards with maximum usable area and minimal empty slots
        let empty_slots = (cols * rows).saturating_sub(count) as f32;
        let ratio_penalty = if ratio > 1.75 {
            1.0 / (1.0 + (ratio - 1.75) * 0.9)
        } else {
            1.0
        };
        let empty_penalty = 1.0 - (empty_slots / (cols * rows) as f32) * 0.18;
        let score = area * ratio_penalty * empty_penalty;
        if score > best_score {
            best_score = score;
            best_cols = cols;
        }
    }
    let best_rows = (count + best_cols - 1) / best_cols;
    (best_cols, best_rows)
}

/// Virtual Display central stage:
/// - 0 running VD apps: graphical floating desktop illustration + resolution/DPI chips
/// - 1 running VD app: centered spacious Hero running app card with icon, live badge & close button
/// - 2+ running VD apps: space-optimal adaptive grid maximizing tile area
fn draw_virtual_display_stage(
    app: &mut ScrcpyDeskApp,
    ui: &mut egui::Ui,
    stage: Rect,
    p: &Palette,
) {
    let lang = app.config.language;
    let serial = app.selected_serial.clone().unwrap_or_default();
    let is_online = app
        .selected_device()
        .is_some_and(|d| d.state == DeviceState::Online);
    let vd_sessions: Vec<(String, String, Option<String>)> = if serial.is_empty() {
        Vec::new()
    } else {
        app.scrcpy
            .active_sessions_for(&serial)
            .into_iter()
            .filter(|(_, _, mode, _)| *mode == LaunchMode::VirtualDisplay)
            .map(|(k, l, _, pkg)| (k, l, pkg))
            .collect()
    };

    // Prefetch real Android app icons for every running VD app
    if is_online && !serial.is_empty() {
        for (_, _, pkg) in &vd_sessions {
            if let Some(pkg_name) = pkg {
                app.request_app_icon(&serial, pkg_name);
            }
        }
    }

    let card_bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(0x1D, 0x21, 0x2B, 232)
    } else {
        // Frosted glass white rgba(255,255,255,0.74) over cool-slate gradient
        Color32::from_rgba_unmultiplied(255, 255, 255, 190)
    };
    let card_stroke = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 28)
    } else {
        // Crisp inner glass highlight stroke rgba(255,255,255,0.88)
        Color32::from_rgba_unmultiplied(255, 255, 255, 224)
    };
    let shadow_outer =
        Color32::from_rgba_unmultiplied(15, 23, 42, if p.is_dark { 58 } else { 11 });
    let shadow_inner =
        Color32::from_rgba_unmultiplied(15, 23, 42, if p.is_dark { 72 } else { 17 });
    let coral_stroke = Color32::from_rgba_unmultiplied(220, 38, 38, if p.is_dark { 90 } else { 62 });
    let coral_hover = Color32::from_rgba_unmultiplied(239, 68, 68, if p.is_dark { 190 } else { 52 });

    let mut close_key: Option<String> = None;
    let mut close_all_vd = false;
    let mut open_vd_settings = false;

    // CASE 0: No active VD apps -> rich graphical Virtual Desktop empty illustration + spec chips
    if vd_sessions.is_empty() {
        let card_w = stage.width().min(326.0);
        let card_h = stage.height().min(266.0);
        let card_r = Rect::from_center_size(stage.center(), Vec2::new(card_w, card_h));

        let painter = ui.painter();
        painter.rect_filled(
            card_r.translate(Vec2::new(0.0, 8.0)).expand(2.0),
            CornerRadius::same(28),
            shadow_outer,
        );
        painter.rect_filled(
            card_r.translate(Vec2::new(0.0, 3.0)),
            CornerRadius::same(26),
            shadow_inner,
        );
        painter.rect(
            card_r,
            CornerRadius::same(26),
            card_bg,
            Stroke::new(1.0_f32, card_stroke),
            StrokeKind::Inside,
        );

        // Vector multi-window Virtual Desktop graphic at top half
        let art_c = Pos2::new(card_r.center().x, card_r.top() + 74.0);
        painter.circle_filled(art_c, 48.0, p.accent_soft);

        // Back floating window (left-tilted)
        let back_win = Rect::from_center_size(
            Pos2::new(art_c.x - 24.0, art_c.y - 4.0),
            Vec2::new(56.0, 74.0),
        );
        painter.rect(
            back_win,
            CornerRadius::same(12),
            if p.is_dark {
                Color32::from_rgb(0x28, 0x2F, 0x3E)
            } else {
                Color32::from_rgb(0xE8, 0xEF, 0xFC)
            },
            Stroke::new(1.0_f32, p.accent_border),
            StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(back_win.left() + 8.0, back_win.top() + 10.0),
                Vec2::new(22.0, 5.0),
            ),
            CornerRadius::same(3),
            p.accent_border,
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(back_win.left() + 8.0, back_win.top() + 21.0),
                Vec2::new(38.0, 24.0),
            ),
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 45),
        );

        // Front hero floating window (right-shifted)
        let front_win = Rect::from_center_size(
            Pos2::new(art_c.x + 18.0, art_c.y + 5.0),
            Vec2::new(62.0, 82.0),
        );
        painter.rect_filled(
            front_win.translate(Vec2::new(0.0, 3.0)),
            CornerRadius::same(13),
            Color32::from_rgba_unmultiplied(15, 23, 42, if p.is_dark { 80 } else { 26 }),
        );
        painter.rect(
            front_win,
            CornerRadius::same(13),
            if p.is_dark {
                Color32::from_rgb(0x18, 0x1D, 0x28)
            } else {
                Color32::WHITE
            },
            Stroke::new(1.4_f32, p.accent),
            StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(front_win.left() + 10.0, front_win.top() + 10.0),
                Vec2::new(26.0, 5.0),
            ),
            CornerRadius::same(3),
            p.accent,
        );
        draw_icon(
            painter,
            Rect::from_center_size(
                Pos2::new(front_win.center().x, front_win.center().y + 4.0),
                Vec2::splat(26.0),
            ),
            Icon::AndroidCast,
            p.accent,
        );

        // Title & Subtitle
        painter.text(
            Pos2::new(card_r.center().x, card_r.top() + 144.0),
            Align2::CENTER_CENTER,
            t(lang, "虚拟桌面就绪", "Virtual Desktop Ready"),
            FontId::proportional(16.0),
            p.text_primary,
        );
        painter.text(
            Pos2::new(card_r.center().x, card_r.top() + 166.0),
            Align2::CENTER_CENTER,
            t(
                lang,
                "点击下方常用应用或展开抽屉独立运行窗口",
                "Tap any app below to launch in an independent window",
            ),
            FontId::proportional(11.5),
            p.text_secondary,
        );

        // Spec graphical chips (clickable to jump to VD settings)
        let res_str = format!(
            "{}×{}",
            app.config.virtual_display.default_width, app.config.virtual_display.default_height
        );
        let dpi_str = format!("{} DPI", app.config.virtual_display.default_dpi);
        let scale_str = if app.config.virtual_display.flex_display {
            t(lang, "动态缩放", "Flex")
        } else {
            t(lang, "固定比例", "Fixed")
        };
        let chips = [
            (Icon::Monitor, res_str),
            (Icon::Sliders, dpi_str),
            (Icon::ExpandMode, scale_str.to_string()),
        ];
        let chip_gap = 6.0_f32;
        let chip_w = ((card_r.width() - 32.0 - chip_gap * 2.0) / 3.0).max(74.0);
        let chip_h = 30.0_f32;
        let chips_y = card_r.bottom() - 48.0;
        let start_x = card_r.center().x - (chip_w * 3.0 + chip_gap * 2.0) * 0.5;

        for (idx, (ic, lbl)) in chips.iter().enumerate() {
            let cr = Rect::from_min_size(
                Pos2::new(start_x + idx as f32 * (chip_w + chip_gap), chips_y),
                Vec2::new(chip_w, chip_h),
            );
            let cresp = ui.interact(cr, ui.id().with(("vd_empty_chip", idx)), Sense::click());
            let cbg = if cresp.hovered() {
                p.accent_soft
            } else if p.is_dark {
                p.surface_subtle
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 13)
            };
            ui.painter().rect_filled(cr, CornerRadius::same(15), cbg);
            draw_icon(
                ui.painter(),
                Rect::from_center_size(Pos2::new(cr.left() + 14.0, cr.center().y), Vec2::splat(13.0)),
                *ic,
                p.accent_text,
            );
            ui.painter().text(
                Pos2::new(cr.left() + 25.0, cr.center().y),
                Align2::LEFT_CENTER,
                lbl,
                FontId::proportional(11.0),
                p.text_primary,
            );
            if cresp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if cresp.clicked() {
                open_vd_settings = true;
            }
        }
    } else if vd_sessions.len() == 1 {
        // CASE 1: Single active VD program -> Spacious Frosted Glass Hero Card with Radial Icon Glow
        let (key, label, pkg) = &vd_sessions[0];
        let card_w = stage.width().min(282.0);
        let card_h = stage.height().min(282.0);
        let card_r = Rect::from_center_size(stage.center(), Vec2::new(card_w, card_h));

        let painter = ui.painter();
        painter.rect_filled(
            card_r.translate(Vec2::new(0.0, 8.0)).expand(2.0),
            CornerRadius::same(28),
            shadow_outer,
        );
        painter.rect_filled(
            card_r.translate(Vec2::new(0.0, 3.0)),
            CornerRadius::same(26),
            shadow_inner,
        );
        painter.rect(
            card_r,
            CornerRadius::same(26),
            card_bg,
            Stroke::new(1.0_f32, card_stroke),
            StrokeKind::Inside,
        );

        // Top live pill + refined cool-slate resolution micro-badge
        let live_pill = Rect::from_min_size(
            Pos2::new(card_r.left() + 16.0, card_r.top() + 15.0),
            Vec2::new(86.0, 24.0),
        );
        painter.rect_filled(live_pill, CornerRadius::same(12), p.success_soft);
        painter.circle_filled(
            Pos2::new(live_pill.left() + 12.0, live_pill.center().y),
            4.0,
            p.success,
        );
        let live_txt = match app.live_fps.get(&serial).copied() {
            Some(fps) => format!("{} FPS", fps),
            None => t(lang, "运行中", "Live").to_string(),
        };
        painter.text(
            Pos2::new(live_pill.left() + 22.0, live_pill.center().y),
            Align2::LEFT_CENTER,
            &live_txt,
            FontId::proportional(11.5),
            p.success,
        );

        let (dw, dh) = pkg
            .as_ref()
            .and_then(|pk| app.config.app_overrides.get(pk))
            .map(|o| (o.width, o.height))
            .unwrap_or((
                app.config.virtual_display.default_width,
                app.config.virtual_display.default_height,
            ));
        let res_txt = format!("{}×{}", dw, dh);
        let res_pill = Rect::from_min_size(
            Pos2::new(card_r.right() - 94.0, card_r.top() + 15.0),
            Vec2::new(78.0, 24.0),
        );
        painter.rect(
            res_pill,
            CornerRadius::same(12),
            if p.is_dark {
                p.surface_subtle
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 13)
            },
            Stroke::new(
                1.0_f32,
                if p.is_dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                } else {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 16)
                },
            ),
            StrokeKind::Inside,
        );
        painter.text(
            res_pill.center(),
            Align2::CENTER_CENTER,
            &res_txt,
            FontId::monospace(10.5),
            p.text_secondary,
        );

        // Large centered rounded app icon (76x76) cradled by subtle radial glow
        let icon_sz = (card_h * 0.28).clamp(58.0, 78.0);
        let icon_r = Rect::from_center_size(
            Pos2::new(card_r.center().x, card_r.top() + 54.0 + icon_sz * 0.5),
            Vec2::splat(icon_sz),
        );
        draw_vd_session_icon(ui, icon_r, pkg.as_deref(), label, app, p);

        // App name & subtitle
        let name_y = icon_r.bottom() + 22.0;
        let short_lbl: String = if label.chars().count() > 16 {
            format!("{}…", label.chars().take(15).collect::<String>())
        } else {
            label.clone()
        };
        ui.painter().text(
            Pos2::new(card_r.center().x, name_y),
            Align2::CENTER_CENTER,
            &short_lbl,
            FontId::proportional(17.0),
            p.text_primary,
        );
        let sub_lbl = if pkg.is_some() {
            t(lang, "独立虚拟屏应用窗口", "Virtual Display App Window")
        } else {
            t(lang, "独立虚拟桌面窗口", "Virtual Desktop Window")
        };
        ui.painter().text(
            Pos2::new(card_r.center().x, name_y + 20.0),
            Align2::CENTER_CENTER,
            sub_lbl,
            FontId::proportional(11.5),
            p.text_secondary,
        );

        // Bottom Refined Coral-Red Frosted Close Window button
        let btn_r = Rect::from_center_size(
            Pos2::new(card_r.center().x, card_r.bottom() - 28.0),
            Vec2::new(146.0, 34.0),
        );
        let bresp = ui.interact(btn_r, ui.id().with(("vd_hero_close", key)), Sense::click());
        let (bbg, bfg, bbd) = if bresp.hovered() {
            if p.is_dark {
                (p.danger, Color32::WHITE, p.danger)
            } else {
                (coral_hover, p.danger_hover, Color32::from_rgba_unmultiplied(220, 38, 38, 110))
            }
        } else {
            (p.danger_soft, p.danger, coral_stroke)
        };
        ui.painter().rect(
            btn_r,
            CornerRadius::same(17),
            bbg,
            Stroke::new(1.0_f32, bbd),
            StrokeKind::Inside,
        );
        draw_icon(
            ui.painter(),
            Rect::from_center_size(Pos2::new(btn_r.center().x - 36.0, btn_r.center().y), Vec2::splat(13.0)),
            Icon::Close,
            bfg,
        );
        ui.painter().text(
            Pos2::new(btn_r.center().x + 8.0, btn_r.center().y),
            Align2::CENTER_CENTER,
            t(lang, "关闭此窗口", "Close Window"),
            FontId::proportional(12.5),
            bfg,
        );
        if bresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if bresp.clicked() {
            close_key = Some(key.clone());
        }
    } else {
        // CASE 2+: Multiple active VD apps -> Space-Optimal Frosted Glass Adaptive Grid!
        let header_h = 28.0_f32;
        let header_r = Rect::from_min_size(stage.min, Vec2::new(stage.width(), header_h));

        // Floating glass header pill ("虚拟桌面 · N 个运行中" + Coral-Red "全部关闭")
        let count_txt = if lang.is_en() {
            format!("Virtual Desktop · {} running", vd_sessions.len())
        } else {
            format!("虚拟桌面 · {} 个运行中", vd_sessions.len())
        };
        let badge_r = Rect::from_min_size(header_r.min, Vec2::new(166.0, 24.0));
        ui.painter().rect(
            badge_r,
            CornerRadius::same(12),
            card_bg,
            Stroke::new(1.0_f32, card_stroke),
            StrokeKind::Inside,
        );
        ui.painter().circle_filled(
            Pos2::new(badge_r.left() + 12.0, badge_r.center().y),
            4.0,
            p.success,
        );
        ui.painter().text(
            Pos2::new(badge_r.left() + 22.0, badge_r.center().y),
            Align2::LEFT_CENTER,
            &count_txt,
            FontId::proportional(11.5),
            p.text_primary,
        );

        let clr_r = Rect::from_min_size(
            Pos2::new(header_r.right() - 78.0, header_r.top()),
            Vec2::new(78.0, 24.0),
        );
        let clr_resp = ui.interact(clr_r, ui.id().with("vd_close_all_btn"), Sense::click());
        let (c_fill, c_ink, c_bd) = if clr_resp.hovered() {
            if p.is_dark {
                (p.danger, Color32::WHITE, p.danger)
            } else {
                (coral_hover, p.danger_hover, Color32::from_rgba_unmultiplied(220, 38, 38, 110))
            }
        } else {
            (p.danger_soft, p.danger, coral_stroke)
        };
        ui.painter().rect(
            clr_r,
            CornerRadius::same(12),
            c_fill,
            Stroke::new(1.0_f32, c_bd),
            StrokeKind::Inside,
        );
        ui.painter().text(
            clr_r.center(),
            Align2::CENTER_CENTER,
            t(lang, "全部关闭", "Close All"),
            FontId::proportional(11.5),
            c_ink,
        );
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if clr_resp.clicked() {
            close_all_vd = true;
        }

        let grid_r = Rect::from_min_max(
            Pos2::new(stage.left(), stage.top() + header_h + 6.0),
            stage.max,
        );
        let gap = 10.0_f32;
        let n = vd_sessions.len();
        let (cols, rows) = compute_optimal_vd_grid(n, grid_r.size(), gap);
        let cell_w = ((grid_r.width() - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(68.0);
        let cell_h = ((grid_r.height() - gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(68.0);

        for (idx, (key, label, pkg)) in vd_sessions.iter().enumerate() {
            let row = idx / cols;
            let col = idx % cols;
            let items_in_row = if row + 1 == rows {
                n - row * cols
            } else {
                cols
            };
            let (tile_x, tile_w) = if items_in_row < cols {
                let expanded_w = ((grid_r.width() - gap * (items_in_row.saturating_sub(1) as f32))
                    / items_in_row as f32)
                    .min(cell_w * 1.45);
                let row_total_w =
                    expanded_w * items_in_row as f32 + gap * (items_in_row.saturating_sub(1) as f32);
                let row_start = grid_r.center().x - row_total_w * 0.5;
                (row_start + col as f32 * (expanded_w + gap), expanded_w)
            } else {
                (grid_r.left() + col as f32 * (cell_w + gap), cell_w)
            };
            let tile_y = grid_r.top() + row as f32 * (cell_h + gap);
            let tile_r = Rect::from_min_size(Pos2::new(tile_x, tile_y), Vec2::new(tile_w, cell_h));

            // Layered soft ambient elevation shadow + frosted glass card with inner white highlight
            ui.painter().rect_filled(
                tile_r.translate(Vec2::new(0.0, 7.0)).expand(1.5),
                CornerRadius::same(22),
                shadow_outer,
            );
            ui.painter().rect_filled(
                tile_r.translate(Vec2::new(0.0, 2.5)),
                CornerRadius::same(20),
                shadow_inner,
            );
            ui.painter().rect(
                tile_r,
                CornerRadius::same(20),
                card_bg,
                Stroke::new(1.0_f32, card_stroke),
                StrokeKind::Inside,
            );

            // Top-left live green dot
            ui.painter().circle_filled(
                Pos2::new(tile_r.left() + 13.0, tile_r.top() + 13.0),
                3.5,
                p.success,
            );

            // Top-right circular close button
            let x_r = Rect::from_center_size(
                Pos2::new(tile_r.right() - 15.0, tile_r.top() + 15.0),
                Vec2::splat(20.0),
            );
            let x_resp = ui.interact(x_r, ui.id().with(("vd_tile_close", key)), Sense::click());
            ui.painter().circle_filled(
                x_r.center(),
                10.0,
                if x_resp.hovered() {
                    p.danger_soft
                } else if p.is_dark {
                    p.surface_subtle
                } else {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 13)
                },
            );
            draw_icon(
                ui.painter(),
                Rect::from_center_size(x_r.center(), Vec2::splat(10.0)),
                Icon::Close,
                if x_resp.hovered() {
                    p.danger
                } else {
                    p.text_secondary
                },
            );
            if x_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if x_resp.clicked() {
                close_key = Some(key.clone());
            }

            // Adaptive app icon cradled by soft radial glow
            let icon_sz = (tile_w.min(cell_h) * 0.42).clamp(32.0, 60.0);
            let show_res = cell_h >= 134.0;
            let icon_y = tile_r.center().y - if show_res { 20.0 } else { 10.0 };
            let icon_r = Rect::from_center_size(
                Pos2::new(tile_r.center().x, icon_y),
                Vec2::splat(icon_sz),
            );
            draw_vd_session_icon(ui, icon_r, pkg.as_deref(), label, app, p);

            // App name
            let max_ch = ((tile_w - 16.0) / 8.5).max(5.0) as usize;
            let short_lbl: String = if label.chars().count() > max_ch {
                format!("{}…", label.chars().take(max_ch.saturating_sub(1)).collect::<String>())
            } else {
                label.clone()
            };
            ui.painter().text(
                Pos2::new(tile_r.center().x, icon_r.bottom() + 14.0),
                Align2::CENTER_CENTER,
                &short_lbl,
                FontId::proportional(if cell_h >= 120.0 { 13.0 } else { 11.5 }),
                p.text_primary,
            );

            // Refined cool-gray resolution micro-pill badge
            if show_res {
                let (dw, dh) = pkg
                    .as_ref()
                    .and_then(|pk| app.config.app_overrides.get(pk))
                    .map(|o| (o.width, o.height))
                    .unwrap_or((
                        app.config.virtual_display.default_width,
                        app.config.virtual_display.default_height,
                    ));
                let res_s = format!("{}×{}", dw, dh);
                let badge_w = (res_s.len() as f32 * 6.4 + 14.0).clamp(58.0, tile_w - 18.0);
                let res_r = Rect::from_center_size(
                    Pos2::new(tile_r.center().x, icon_r.bottom() + 33.0),
                    Vec2::new(badge_w, 19.0),
                );
                ui.painter().rect(
                    res_r,
                    CornerRadius::same(9),
                    if p.is_dark {
                        p.surface_subtle
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 13)
                    },
                    Stroke::new(
                        1.0_f32,
                        if p.is_dark {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
                        } else {
                            Color32::from_rgba_unmultiplied(15, 23, 42, 15)
                        },
                    ),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    res_r.center(),
                    Align2::CENTER_CENTER,
                    &res_s,
                    FontId::monospace(10.0),
                    p.text_secondary,
                );
            }
        }
    }

    if let Some(k) = close_key {
        app.stop_session_by_key(&k);
    }
    if close_all_vd {
        app.stop_vd_sessions_for(&serial);
    }
    if open_vd_settings {
        app.open_settings_subpage(1, true);
    }
}

/// Renders a rounded Android app icon (or AndroidCast icon for bare VD) inside `icon_r`
/// cradled by a subtle radial glow so cards never look flat or dead-white.
fn draw_vd_session_icon(
    ui: &egui::Ui,
    icon_r: Rect,
    pkg: Option<&str>,
    label: &str,
    app: &ScrcpyDeskApp,
    p: &Palette,
) {
    let r_px = (icon_r.width() * 0.27).clamp(10.0, 22.0) as u8;
    let cr = CornerRadius::same(r_px);
    let painter = ui.painter();

    // Soft concentric radial glow cradling the app icon inside the frosted card
    let glow_tint = pkg
        .map(deck::app_fallback_color)
        .unwrap_or(p.accent);
    let base_r = icon_r.width() * 0.88;
    for (mul, alpha) in [
        (1.0_f32, if p.is_dark { 16u8 } else { 14u8 }),
        (0.76, if p.is_dark { 22u8 } else { 18u8 }),
        (0.56, if p.is_dark { 26u8 } else { 22u8 }),
    ] {
        painter.circle_filled(
            icon_r.center(),
            base_r * mul,
            Color32::from_rgba_unmultiplied(glow_tint.r(), glow_tint.g(), glow_tint.b(), alpha),
        );
    }

    painter.rect_filled(
        icon_r.translate(Vec2::new(0.0, 3.0)),
        cr,
        Color32::from_rgba_unmultiplied(15, 23, 42, if p.is_dark { 75 } else { 24 }),
    );

    if let Some(pkg_name) = pkg {
        if let Some(tex) = app.app_icons.get(pkg_name) {
            painter.rect_filled(
                icon_r,
                cr,
                if p.is_dark {
                    p.surface_subtle
                } else {
                    Color32::WHITE
                },
            );
            let inner = icon_r.shrink(1.5);
            egui::Image::from_texture((tex.id(), inner.size()))
                .corner_radius(CornerRadius::same(r_px.saturating_sub(2)))
                .paint_at(ui, inner);
        } else {
            let bg = deck::app_fallback_color(pkg_name);
            painter.rect_filled(icon_r, cr, bg);
            let initial = label.chars().next().unwrap_or('A').to_string();
            painter.text(
                icon_r.center(),
                Align2::CENTER_CENTER,
                &initial,
                FontId::proportional(icon_r.width() * 0.42),
                Color32::WHITE,
            );
        }
    } else {
        painter.rect_filled(icon_r, cr, p.accent);
        draw_icon(
            painter,
            Rect::from_center_size(icon_r.center(), Vec2::splat(icon_r.width() * 0.52)),
            Icon::AndroidCast,
            p.accent_btn_ink,
        );
    }

    painter.rect_stroke(
        icon_r,
        cr,
        Stroke::new(
            1.0_f32,
            if p.is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 34)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 210)
            },
        ),
        StrokeKind::Inside,
    );
}

/// Camera mode central stage: vector camera lens illustration + graphical 2x3 parameter cards.
fn draw_camera_preview_stage(
    app: &mut ScrcpyDeskApp,
    ui: &mut egui::Ui,
    stage: Rect,
    p: &Palette,
) {
    let lang = app.config.language;
    let serial = app.selected_serial.clone().unwrap_or_default();
    let cam_running = !serial.is_empty()
        && app
            .scrcpy
            .active_sessions_for(&serial)
            .iter()
            .any(|(_, _, m, _)| *m == LaunchMode::Camera);

    let card_w = stage.width().min(342.0);
    let card_h = stage.height().min(308.0);
    let card_r = Rect::from_center_size(stage.center(), Vec2::new(card_w, card_h));

    let card_bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(0x1D, 0x21, 0x2B, 234)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 190)
    };
    let card_stroke = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 28)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 224)
    };
    let shadow_outer = if p.is_dark {
        Color32::from_rgba_unmultiplied(0, 0, 0, 72)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 16)
    };
    let shadow_inner = if p.is_dark {
        Color32::from_rgba_unmultiplied(0, 0, 0, 38)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 10)
    };

    let painter = ui.painter();
    painter.rect_filled(
        card_r.translate(Vec2::new(0.0, 8.0)).expand(2.0),
        CornerRadius::same(28),
        shadow_outer,
    );
    painter.rect_filled(
        card_r.translate(Vec2::new(0.0, 3.0)),
        CornerRadius::same(26),
        shadow_inner,
    );
    painter.rect(
        card_r,
        CornerRadius::same(26),
        card_bg,
        Stroke::new(1.0_f32, card_stroke),
        StrokeKind::Inside,
    );

    // Top Hero Camera Module Illustration (Camera body + concentric optical lens rings + live LED)
    let compact = card_h < 250.0;
    let lens_y = card_r.top() + if compact { 44.0 } else { 58.0 };
    let body_sz = if compact {
        Vec2::new(78.0, 56.0)
    } else {
        Vec2::new(92.0, 66.0)
    };
    let body_r = Rect::from_center_size(Pos2::new(card_r.center().x, lens_y), body_sz);

    // Ambient radial halo (cool tech blue glow in Light Mode, deep violet in Dark Mode)
    let halo_r = if compact { 40.0 } else { 48.0 };
    if p.is_dark {
        painter.circle_filled(
            body_r.center(),
            halo_r,
            Color32::from_rgba_unmultiplied(0x52, 0x2E, 0x91, 95),
        );
    } else {
        for (mul, a) in [(1.12_f32, 12u8), (0.86, 18u8), (0.62, 24u8)] {
            painter.circle_filled(
                body_r.center(),
                halo_r * mul,
                Color32::from_rgba_unmultiplied(37, 99, 235, a),
            );
        }
    }
    // Camera top viewfinder hump
    let hump_r = Rect::from_center_size(
        Pos2::new(body_r.center().x, body_r.top() - 2.0),
        Vec2::new(body_sz.x * 0.38, 12.0),
    );
    let body_col = if p.is_dark {
        Color32::from_rgb(0x2F, 0x35, 0x45)
    } else {
        Color32::from_rgb(0x26, 0x2D, 0x3D)
    };
    painter.rect_filled(hump_r, CornerRadius::same(5), body_col);
    painter.rect_filled(body_r, CornerRadius::same(16), body_col);
    painter.rect_stroke(
        body_r,
        CornerRadius::same(16),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
        StrokeKind::Inside,
    );

    // Status LED on top-right of camera body
    let led_pos = Pos2::new(body_r.right() - 12.0, body_r.top() + 12.0);
    painter.circle_filled(
        led_pos,
        3.5,
        if cam_running {
            Color32::from_rgb(0x22, 0xC5, 0x5E)
        } else {
            Color32::from_rgb(0x60, 0xA5, 0xFA)
        },
    );

    // Concentric optical glass lens
    let lens_c = Pos2::new(body_r.center().x, body_r.center().y + 1.0);
    let outer_r = if compact { 19.0 } else { 23.0 };
    painter.circle_filled(lens_c, outer_r, Color32::from_rgb(0x13, 0x17, 0x22));
    painter.circle_stroke(
        lens_c,
        outer_r,
        Stroke::new(2.0_f32, Color32::from_rgb(0x94, 0xA3, 0xB8)),
    );
    painter.circle_filled(lens_c, outer_r * 0.68, Color32::from_rgb(0x1E, 0x3A, 0x5F));
    painter.circle_filled(lens_c, outer_r * 0.42, Color32::from_rgb(0x0B, 0x12, 0x20));
    // Lens glass glint highlights
    painter.circle_filled(
        Pos2::new(lens_c.x - outer_r * 0.28, lens_c.y - outer_r * 0.28),
        outer_r * 0.17,
        Color32::from_rgba_unmultiplied(191, 219, 254, 210),
    );
    painter.circle_filled(
        Pos2::new(lens_c.x + outer_r * 0.22, lens_c.y + outer_r * 0.24),
        outer_r * 0.08,
        Color32::from_rgba_unmultiplied(147, 197, 253, 140),
    );

    // Crisp non-redundant status caption beneath camera graphic (e.g. "摄像头就绪 · 1080p 60FPS")
    let title_y = body_r.bottom() + if compact { 14.0 } else { 18.0 };
    let res_tag = match app.config.camera.size.as_str() {
        "1280x720" => "720p",
        "1920x1080" => "1080p",
        "2560x1440" => "2K",
        "3840x2160" => "4K",
        "" => t(lang, "原画", "Max"),
        other => other,
    };
    let cam_title = format!(
        "{} · {} {}FPS",
        if cam_running {
            t(lang, "采集中", "Live")
        } else {
            t(lang, "摄像头就绪", "Camera Ready")
        },
        res_tag,
        app.config.camera.fps
    );
    painter.text(
        Pos2::new(card_r.center().x, title_y),
        Align2::CENTER_CENTER,
        &cam_title,
        FontId::proportional(13.5),
        if cam_running { p.success } else { p.text_primary },
    );

    // 2x3 Visual Parameter Cards Grid (Lens, FPS, Mic toggle in-place; others open settings)
    let tonal = |lb: Color32, lf: Color32, db: Color32, df: Color32| {
        if p.is_dark { (db, df) } else { (lb, lf) }
    };
    let cam = &app.config.camera;
    let res_val = if cam.size.is_empty() {
        t(lang, "默认最高", "Max").to_string()
    } else {
        cam.size.replace('x', "×")
    };
    let fps_val = format!("{} FPS", cam.fps);
    let br_val = format!("{} Mbps", cam.bit_rate_mbps);
    let mic_val = if cam.enable_mic {
        t(lang, "已开启", "On")
    } else {
        t(lang, "已关闭", "Off")
    };
    let frame_val = {
        let ar = if cam.aspect_ratio.is_empty() {
            t(lang, "原生", "Auto")
        } else {
            cam.aspect_ratio.as_str()
        };
        let ori = match cam.orientation.as_str() {
            "flip0" => t(lang, "镜像", "Mirror"),
            "0" => "0°",
            "90" => "90°",
            "180" => "180°",
            "270" => "270°",
            _ => t(lang, "自动", "Auto"),
        };
        format!("{} · {}", ar, ori)
    };
    let facing_short = match cam.facing.as_str() {
        "front" => t(lang, "前置镜头", "Front"),
        "external" => t(lang, "外置镜头", "External"),
        _ => t(lang, "后置镜头", "Back"),
    };

    let specs: [(Icon, &str, String, (Color32, Color32), &str); 6] = [
        (
            Icon::Camera,
            t(lang, "镜头", "Lens"),
            facing_short.to_string(),
            tonal(
                Color32::from_rgb(0xE8, 0xDD, 0xFC),
                Color32::from_rgb(0x52, 0x2E, 0x91),
                Color32::from_rgb(0x36, 0x26, 0x56),
                Color32::from_rgb(0xD3, 0xB8, 0xFF),
            ),
            t(lang, "点击快速切换前/后置镜头", "Click to switch Front / Back lens"),
        ),
        (
            Icon::Monitor,
            t(lang, "分辨率", "Size"),
            res_val,
            tonal(
                Color32::from_rgb(0xD3, 0xE3, 0xFD),
                Color32::from_rgb(0x0B, 0x57, 0xD0),
                Color32::from_rgb(0x1E, 0x3A, 0x68),
                Color32::from_rgb(0xA8, 0xC7, 0xFA),
            ),
            t(lang, "点击调整摄像头分辨率", "Click to configure resolution"),
        ),
        (
            Icon::Bolt,
            t(lang, "帧率", "FPS"),
            fps_val,
            tonal(
                Color32::from_rgb(0xCE, 0xEA, 0xD6),
                Color32::from_rgb(0x13, 0x73, 0x33),
                Color32::from_rgb(0x18, 0x3A, 0x26),
                Color32::from_rgb(0x81, 0xC9, 0x95),
            ),
            t(lang, "点击快速切换 30 / 60 / 120 FPS", "Click to cycle 30 / 60 / 120 FPS"),
        ),
        (
            Icon::AndroidTune,
            t(lang, "码率", "Bitrate"),
            br_val,
            tonal(
                Color32::from_rgb(0xFE, 0xE2, 0xB3),
                Color32::from_rgb(0xB0, 0x60, 0x00),
                Color32::from_rgb(0x47, 0x2F, 0x16),
                Color32::from_rgb(0xFD, 0xD6, 0x63),
            ),
            t(lang, "点击调整摄像头码率", "Click to configure bitrate"),
        ),
        (
            Icon::Mic,
            t(lang, "麦克风", "Mic"),
            mic_val.to_string(),
            if cam.enable_mic {
                tonal(
                    Color32::from_rgb(0xCB, 0xF0, 0xF8),
                    Color32::from_rgb(0x00, 0x7B, 0x83),
                    Color32::from_rgb(0x16, 0x3B, 0x42),
                    Color32::from_rgb(0x78, 0xD9, 0xEC),
                )
            } else {
                (p.surface_hover, p.text_muted)
            },
            t(lang, "点击快速开关麦克风采集", "Click to toggle microphone"),
        ),
        (
            Icon::Rotate,
            t(lang, "画幅", "Frame"),
            frame_val,
            tonal(
                Color32::from_rgb(0xF8, 0xD8, 0xEC),
                Color32::from_rgb(0x8C, 0x1D, 0x5A),
                Color32::from_rgb(0x4E, 0x22, 0x3B),
                Color32::from_rgb(0xFA, 0xB8, 0xDF),
            ),
            t(lang, "点击调整画幅比例与镜像", "Click to configure framing & mirror"),
        ),
    ];

    let grid_top = title_y + if compact { 14.0 } else { 18.0 };
    let grid_pad = 12.0_f32;
    let gap_x = 8.0_f32;
    let gap_y = 7.0_f32;
    let grid_w = card_r.width() - grid_pad * 2.0;
    let grid_h = (card_r.bottom() - grid_pad - grid_top).max(96.0);
    let tile_w = (grid_w - gap_x) * 0.5;
    let tile_h = ((grid_h - gap_y * 2.0) / 3.0).clamp(32.0, 48.0);

    let mut clicked_tile: Option<usize> = None;
    for (idx, (ic, lbl, val, (ib_bg, ib_fg), tip)) in specs.iter().enumerate() {
        let row = idx / 2;
        let col = idx % 2;
        let tr = Rect::from_min_size(
            Pos2::new(
                card_r.left() + grid_pad + col as f32 * (tile_w + gap_x),
                grid_top + row as f32 * (tile_h + gap_y),
            ),
            Vec2::new(tile_w, tile_h),
        );
        let tresp = ui.interact(tr, ui.id().with(("cam_spec_tile", idx)), Sense::click());
        let tbg = if tresp.hovered() {
            p.surface_hover
        } else {
            p.surface_subtle
        };
        ui.painter().rect_filled(tr, CornerRadius::same(14), tbg);
        if tresp.hovered() && matches!(idx, 0 | 2 | 4) {
            ui.painter().rect_stroke(
                tr,
                CornerRadius::same(14),
                Stroke::new(1.0_f32, p.accent_border),
                StrokeKind::Inside,
            );
        }

        let badge_r = (tile_h * 0.34).clamp(11.0, 14.5);
        let ic_c = Pos2::new(tr.left() + badge_r + 8.0, tr.center().y);
        ui.painter().circle_filled(ic_c, badge_r, *ib_bg);
        draw_icon(
            ui.painter(),
            Rect::from_center_size(ic_c, Vec2::splat(badge_r * 1.05)),
            *ic,
            *ib_fg,
        );

        let tx = ic_c.x + badge_r + 8.0;
        ui.painter().text(
            Pos2::new(tx, tr.center().y - 7.0),
            Align2::LEFT_CENTER,
            *lbl,
            FontId::proportional(10.0),
            p.text_muted,
        );
        ui.painter().text(
            Pos2::new(tx, tr.center().y + 6.5),
            Align2::LEFT_CENTER,
            val,
            FontId::proportional(12.0),
            p.text_primary,
        );
        if tresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let clicked = tresp.clicked();
        tresp.on_hover_text(*tip);
        if clicked {
            clicked_tile = Some(idx);
        }
    }

    if let Some(idx) = clicked_tile {
        match idx {
            0 => {
                app.config.camera.facing = match app.config.camera.facing.as_str() {
                    "back" => "front".to_string(),
                    _ => "back".to_string(),
                };
                app.save_config();
            }
            2 => {
                app.config.camera.fps = match app.config.camera.fps {
                    30 => 60,
                    60 => 120,
                    _ => 30,
                };
                app.save_config();
            }
            4 => {
                app.config.camera.enable_mic = !app.config.camera.enable_mic;
                app.save_config();
            }
            _ => {
                app.open_settings_subpage(4, true);
            }
        }
    }
}

/// Top floating frosted glass capsule bar:
/// Single full-width frosted pill containing Left = status dot + device name, Right = refined battery indicator.
fn render_top_glass_bar(app: &mut ScrcpyDeskApp, ui: &mut egui::Ui, full: Rect, p: &Palette) {
    let lang = app.config.language;
    let is_wide_deck = full.width() >= 680.0 && app.active_tab == ActiveTab::Deck && !app.settings_open;
    let bar_rect = if is_wide_deck {
        Rect::from_min_max(
            Pos2::new(full.left() + 16.0, full.top() + 16.0),
            Pos2::new(full.left() + 344.0, full.top() + 60.0),
        )
    } else {
        Rect::from_min_max(
            Pos2::new(full.left() + 14.0, full.top() + 14.0),
            Pos2::new(full.right() - 14.0, full.top() + 58.0),
        )
    };

    let (pill_bg, pill_hover, pill_ink, pill_border) = if p.is_dark {
        (
            Color32::from_rgba_unmultiplied(0x1E, 0x21, 0x28, 240),
            Color32::from_rgba_unmultiplied(0x28, 0x2C, 0x36, 248),
            Color32::from_rgb(0xE3, 0xE2, 0xE9),
            Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 212),
            Color32::from_rgba_unmultiplied(255, 255, 255, 240),
            Color32::from_rgb(0x0F, 0x17, 0x2A),
            Color32::from_rgba_unmultiplied(255, 255, 255, 238),
        )
    };

    let selected = app.selected_device().cloned();
    let (dev_label, dot_color) = match &selected {
        Some(dev) => {
            let name = app.device_display_name(dev);
            let short: String = if name.chars().count() > 20 {
                format!("{}…", name.chars().take(19).collect::<String>())
            } else {
                name
            };
            let dot = if app.is_device_mirroring(&dev.serial) {
                p.accent
            } else {
                match dev.state {
                    DeviceState::Online => p.success,
                    DeviceState::Unauthorized => Color32::from_rgb(0xE3, 0x74, 0x00),
                    _ => p.danger,
                }
            };
            (short, dot)
        }
        None => (
            t(lang, "未连接设备", "No Device").to_string(),
            p.text_muted,
        ),
    };

    let mut toggle_dev_menu = false;
    let resp = ui.interact(bar_rect, ui.id().with("unified_top_device_pill"), Sense::click());
    let bg = if resp.hovered() || app.device_dropdown_open {
        pill_hover
    } else {
        pill_bg
    };

    // Soft layered elevation shadow underneath frosted glass capsule
    if !p.is_dark {
        ui.painter().rect_filled(
            bar_rect.translate(Vec2::new(0.0, 5.0)).expand(1.0),
            CornerRadius::same(23),
            Color32::from_rgba_unmultiplied(15, 23, 42, 13),
        );
        ui.painter().rect_filled(
            bar_rect.translate(Vec2::new(0.0, 2.0)),
            CornerRadius::same(22),
            Color32::from_rgba_unmultiplied(15, 23, 42, 10),
        );
    }
    ui.painter().rect(
        bar_rect,
        CornerRadius::same(22),
        bg,
        Stroke::new(1.0_f32, pill_border),
        StrokeKind::Inside,
    );

    // Left: Status dot + Device name (exact vertical centerline)
    let cy = bar_rect.center().y;
    ui.painter().circle_filled(
        Pos2::new(bar_rect.left() + 18.0, cy),
        4.5,
        dot_color,
    );
    ui.painter().text(
        Pos2::new(bar_rect.left() + 31.0, cy),
        Align2::LEFT_CENTER,
        &dev_label,
        FontId::proportional(14.0),
        pill_ink,
    );

    // Right: Vertically centered battery indicator inside the unified frosted capsule
    if let Some(dev) = &selected {
        if let Some(lvl) = dev.battery_level {
            let bat_w = if dev.is_charging { 56.0 } else { 46.0 };
            let bat_center = Pos2::new(bar_rect.right() - 14.0 - bat_w * 0.5, cy);
            draw_android17_battery(ui.painter(), bat_center, lvl, dev.is_charging, p.is_dark);
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        toggle_dev_menu = true;
    }

    if toggle_dev_menu {
        app.device_dropdown_open = !app.device_dropdown_open;
    }
}

/// Horizontal capsule battery indicator:
/// - Light Mode: refined macOS/iOS-grade soft slate fine-border capsule + centered charcoal digits
///   (eliminates harsh black-on-white split contrast and fixes vertical alignment).
/// - Dark Mode: preserves high-contrast OLED pill (`#E8EAED` fill on `#4A4D56` track).
fn draw_android17_battery(painter: &egui::Painter, center: Pos2, level: u8, charging: bool, is_dark: bool) {
    if !is_dark {
        let body_x = if charging { center.x - 5.0 } else { center.x - 1.5 };
        let body = Rect::from_center_size(Pos2::new(body_x, center.y), Vec2::new(40.0, 19.0));

        let (track_bg, fill_col, border_col, txt_col) = if charging {
            (
                Color32::from_rgba_unmultiplied(16, 185, 129, 24),
                Color32::from_rgba_unmultiplied(16, 185, 129, 68),
                Color32::from_rgb(0x10, 0xB9, 0x81),
                Color32::from_rgb(0x06, 0x5F, 0x46),
            )
        } else if level <= 20 {
            (
                Color32::from_rgba_unmultiplied(239, 68, 68, 22),
                Color32::from_rgba_unmultiplied(239, 68, 68, 56),
                Color32::from_rgb(0xEF, 0x44, 0x44),
                Color32::from_rgb(0xB9, 0x1C, 0x1C),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(15, 23, 42, 10),
                Color32::from_rgba_unmultiplied(148, 163, 184, 88),
                Color32::from_rgb(0x94, 0xA3, 0xB8),
                Color32::from_rgb(0x33, 0x41, 0x55),
            )
        };

        // Subtle inner level bar inset by 1.5px inside the crisp hairline border
        painter.rect_filled(body, CornerRadius::same(6), track_bg);
        let inner = body.shrink(1.5);
        let fill_w = (inner.width() * (level.min(100) as f32 / 100.0)).max(5.0);
        let fill_rect = Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height()));
        let right_r = if level >= 95 { 4 } else { 1 };
        painter.rect_filled(
            fill_rect,
            CornerRadius {
                nw: 4,
                sw: 4,
                ne: right_r,
                se: right_r,
            },
            fill_col,
        );
        painter.rect_stroke(
            body,
            CornerRadius::same(6),
            Stroke::new(1.15_f32, border_col),
            StrokeKind::Inside,
        );

        // Battery terminal cap or subtle emerald charging bolt, strictly centered on center.y
        if charging {
            let bx = body.right() + 5.5;
            let by = center.y;
            let pts = [
                Pos2::new(bx + 1.0, by - 6.0),
                Pos2::new(bx - 3.6, by + 0.6),
                Pos2::new(bx - 0.2, by + 0.6),
                Pos2::new(bx - 1.1, by + 6.0),
                Pos2::new(bx + 3.6, by - 0.6),
                Pos2::new(bx + 0.2, by - 0.6),
            ];
            painter.add(Shape::convex_polygon(
                pts.to_vec(),
                Color32::from_rgb(0x10, 0xB9, 0x81),
                Stroke::NONE,
            ));
        } else {
            let cap = Rect::from_min_size(
                Pos2::new(body.right() + 1.8, center.y - 3.5),
                Vec2::new(2.2, 7.0),
            );
            painter.rect_filled(cap, CornerRadius::same(1), border_col);
        }

        let label = format!("{}", level);
        painter.text(
            Pos2::new(body.center().x, body.center().y + 0.3),
            Align2::CENTER_CENTER,
            &label,
            FontId::monospace(11.5),
            txt_col,
        );
        return;
    }

    // Dark Mode battery (preserved high-contrast OLED pill)
    let body_x = if charging { center.x - 5.0 } else { center.x - 1.5 };
    let body = Rect::from_center_size(Pos2::new(body_x, center.y), Vec2::new(42.0, 20.0));

    let track_bg = if charging {
        Color32::from_rgb(0x2A, 0x4A, 0x34)
    } else {
        Color32::from_rgb(0x4A, 0x4D, 0x56)
    };

    painter.rect_filled(body, CornerRadius::same(6), track_bg);

    let (fill_color, text_on_fill, text_on_track) = if charging {
        (
            Color32::from_rgb(0x34, 0xC7, 0x59),
            Color32::from_rgb(0x0E, 0x1A, 0x12),
            Color32::from_rgb(0xE8, 0xEA, 0xED),
        )
    } else if level <= 20 {
        (
            Color32::from_rgb(0xDC, 0x26, 0x26),
            Color32::WHITE,
            Color32::WHITE,
        )
    } else {
        (
            Color32::from_rgb(0xE8, 0xEA, 0xED),
            Color32::from_rgb(0x11, 0x13, 0x18),
            Color32::from_rgb(0xE8, 0xEA, 0xED),
        )
    };

    let fill_w = (body.width() * (level.min(100) as f32 / 100.0)).max(8.0);
    let fill_rect = Rect::from_min_size(body.min, Vec2::new(fill_w, body.height()));
    let right_r = if level >= 96 { 6 } else { 0 };
    painter.rect_filled(
        fill_rect,
        CornerRadius {
            nw: 6,
            sw: 6,
            ne: right_r,
            se: right_r,
        },
        fill_color,
    );

    if charging {
        let bx = body.right() + 5.5;
        let by = center.y;
        let pts = [
            Pos2::new(bx + 1.2, by - 6.8),
            Pos2::new(bx - 4.2, by + 0.8),
            Pos2::new(bx - 0.3, by + 0.8),
            Pos2::new(bx - 1.4, by + 6.8),
            Pos2::new(bx + 4.2, by - 0.8),
            Pos2::new(bx + 0.3, by - 0.8),
        ];
        painter.add(Shape::convex_polygon(
            pts.to_vec(),
            Color32::WHITE,
            Stroke::new(1.4_f32, Color32::from_rgb(0x11, 0x13, 0x18)),
        ));
    } else {
        let cap_col = Color32::from_rgb(0xB0, 0xB4, 0xBE);
        let cap = Rect::from_min_size(
            Pos2::new(body.right() + 2.0, center.y - 4.0),
            Vec2::new(2.5, 8.0),
        );
        painter.rect_filled(cap, CornerRadius::same(1), cap_col);
    }

    let label = format!("{}", level);
    let font = FontId::proportional(12.5);
    painter.with_clip_rect(fill_rect).text(
        body.center(),
        Align2::CENTER_CENTER,
        &label,
        font.clone(),
        text_on_fill,
    );
    let unfilled_rect = Rect::from_min_max(
        Pos2::new(fill_rect.right(), body.top()),
        body.max,
    );
    if unfilled_rect.width() > 0.5 {
        painter.with_clip_rect(unfilled_rect).text(
            body.center(),
            Align2::CENTER_CENTER,
            &label,
            font,
            text_on_track,
        );
    }
}

/// Top-most frosted glass drag-and-drop upload overlay (Order::Tooltip so it works above Deck & Files!).
fn render_drop_overlay_layer(app: &ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let full = ctx.screen_rect();
    let target = if app.active_tab == ActiveTab::Files {
        app.fm_current_dir.as_str()
    } else {
        app.config.push_target_dir.as_str()
    };

    egui::Area::new(egui::Id::new("drop_upload_overlay_v9"))
        .order(Order::Tooltip)
        .fixed_pos(full.min)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_min_size(full.size());
            let painter = ui.painter();

            // Soft atmospheric frost scrim
            painter.rect_filled(
                full,
                CornerRadius::ZERO,
                if p.is_dark {
                    Color32::from_rgba_unmultiplied(10, 14, 22, 188)
                } else {
                    Color32::from_rgba_unmultiplied(238, 242, 246, 205)
                },
            );

            // Outer dashed-feel rounded drop target border
            let outer = full.shrink(14.0);
            painter.rect(
                outer,
                CornerRadius::same(24),
                if p.is_dark {
                    Color32::from_rgba_unmultiplied(37, 99, 235, 22)
                } else {
                    Color32::from_rgba_unmultiplied(37, 99, 235, 16)
                },
                Stroke::new(2.0_f32, p.accent),
                StrokeKind::Inside,
            );

            // Centered frosted glass floating card
            let card_w = (full.width() - 56.0).clamp(240.0, 340.0);
            let card_h = 158.0_f32;
            let card_r = Rect::from_center_size(full.center(), Vec2::new(card_w, card_h));
            painter.rect_filled(
                card_r.translate(Vec2::new(0.0, 8.0)).expand(2.0),
                CornerRadius::same(24),
                Color32::from_rgba_unmultiplied(15, 23, 42, if p.is_dark { 80 } else { 22 }),
            );
            painter.rect(
                card_r,
                CornerRadius::same(22),
                if p.is_dark {
                    Color32::from_rgba_unmultiplied(0x1E, 0x22, 0x2E, 242)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 238)
                },
                Stroke::new(
                    1.0_f32,
                    if p.is_dark {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 250)
                    },
                ),
                StrokeKind::Inside,
            );

            // Upload icon badge
            let ic_c = Pos2::new(card_r.center().x, card_r.top() + 42.0);
            painter.circle_filled(ic_c, 22.0, p.accent_soft);
            draw_icon(
                painter,
                Rect::from_center_size(ic_c, Vec2::splat(22.0)),
                Icon::Upload,
                p.accent,
            );

            painter.text(
                Pos2::new(card_r.center().x, card_r.top() + 84.0),
                Align2::CENTER_CENTER,
                t(lang, "松开以上传至当前目录", "Drop to upload to current folder"),
                FontId::proportional(15.5),
                p.text_primary,
            );

            // Target directory pill
            let short_target = target
                .strip_prefix("/sdcard/")
                .map(|r| format!("内部存储 › {}", r.replace('/', " › ")))
                .unwrap_or_else(|| {
                    if target == "/sdcard" {
                        t(lang, "内部存储", "Internal Storage").to_string()
                    } else {
                        target.to_string()
                    }
                });
            let pill_r = Rect::from_center_size(
                Pos2::new(card_r.center().x, card_r.top() + 112.0),
                Vec2::new((card_w - 36.0).max(140.0), 22.0),
            );
            painter.rect_filled(pill_r, CornerRadius::same(11), p.surface_subtle);
            painter.text(
                pill_r.center(),
                Align2::CENTER_CENTER,
                &short_target,
                FontId::monospace(11.0),
                p.text_secondary,
            );

            painter.text(
                Pos2::new(card_r.center().x, card_r.bottom() - 16.0),
                Align2::CENTER_CENTER,
                t(lang, ".apk 文件将自动安装到手机", ".apk files will auto-install to device"),
                FontId::proportional(11.5),
                p.success,
            );
        });
}

fn render_device_dropdown(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let is_wide_deck = screen.width() >= 680.0 && app.active_tab == ActiveTab::Deck && !app.settings_open;
    let mut close = false;
    let mut select_serial: Option<String> = None;
    let mut rename_serial: Option<(String, String)> = None;
    let mut remove_serial: Option<String> = None;
    let mut open_wireless = false;
    let mut do_refresh = false;

    let drop_pos = if is_wide_deck {
        Pos2::new(screen.left() + 16.0, screen.top() + 68.0)
    } else {
        Pos2::new(screen.left() + 14.0, screen.top() + 66.0)
    };
    let dlg_w = if is_wide_deck {
        328.0
    } else {
        (screen.width() - 28.0).clamp(268.0, 392.0)
    };
    let devices = app.devices.clone();

    let area_resp = egui::Area::new(egui::Id::new("device_switcher_dialog_v9"))
        .order(Order::Foreground)
        .fixed_pos(drop_pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(18))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(dlg_w - 28.0);
                    let inner_w = dlg_w - 28.0;

                    // Dialog Header: Title + Subtitle + Circular Refresh Button
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new(t(lang, "切换或管理设备", "Switch or Manage Devices"))
                                    .size(18.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            let count_txt = if lang.is_en() {
                                format!("{} device(s) available", devices.len())
                            } else {
                                format!("已发现 {} 台可用设备", devices.len())
                            };
                            ui.label(
                                RichText::new(count_txt)
                                    .size(12.0)
                                    .color(p.text_secondary),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (rr, rresp) =
                                ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                            let rbg = if rresp.hovered() {
                                p.accent_soft
                            } else {
                                p.surface
                            };
                            ui.painter().circle_filled(rr.center(), 20.0, rbg);
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(rr.center(), Vec2::splat(18.0)),
                                Icon::Refresh,
                                p.text_primary,
                            );
                            if rresp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if rresp
                                .on_hover_text(t(lang, "立即刷新设备", "Refresh devices"))
                                .clicked()
                            {
                                do_refresh = true;
                            }
                        });
                    });

                    ui.add_space(12.0);

                    // Android Output-Switcher Style Device Pill Tiles
                    if devices.is_empty() {
                        Frame::new()
                            .fill(p.surface)
                            .corner_radius(CornerRadius::same(24))
                            .inner_margin(Margin::symmetric(16, 14))
                            .show(ui, |ui| {
                                ui.set_width((inner_w - 32.0).max(160.0));
                                ui.label(
                                    RichText::new(t(lang, "暂无已连接设备", "No connected devices"))
                                        .size(13.0)
                                        .color(p.text_muted),
                                );
                            });
                    } else {
                        for dev in &devices {
                            let name = app.device_display_name(dev);
                            let is_sel = app.selected_serial.as_deref() == Some(dev.serial.as_str());
                            let (dr, dresp) =
                                ui.allocate_exact_size(Vec2::new(inner_w, 52.0), Sense::click());
                            let tile_bg = if is_sel {
                                p.accent_soft
                            } else if dresp.hovered() {
                                p.surface_elevated
                            } else {
                                p.surface
                            };
                            let tile_fg = if is_sel && !p.is_dark {
                                Color32::from_rgb(0x1E, 0x31, 0x52)
                            } else {
                                p.text_primary
                            };
                            ui.painter()
                                .rect_filled(dr, CornerRadius::same(26), tile_bg);

                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(dr.left() + 24.0, dr.center().y),
                                    Vec2::splat(18.0),
                                ),
                                Icon::Smartphone,
                                if is_sel { tile_fg } else { p.text_secondary },
                            );

                            let short_name: String = if name.chars().count() > 20 {
                                format!("{}…", name.chars().take(19).collect::<String>())
                            } else {
                                name
                            };
                            ui.painter().text(
                                Pos2::new(dr.left() + 44.0, dr.center().y),
                                Align2::LEFT_CENTER,
                                &short_name,
                                FontId::proportional(14.5),
                                tile_fg,
                            );

                            if is_sel {
                                let badge_center = Pos2::new(dr.right() - 22.0, dr.center().y);
                                ui.painter().circle_filled(badge_center, 9.0, p.accent);
                                draw_icon(
                                    ui.painter(),
                                    Rect::from_center_size(badge_center, Vec2::splat(11.0)),
                                    Icon::Check,
                                    p.accent_btn_ink,
                                );
                                ui.painter().text(
                                    Pos2::new(dr.right() - 37.0, dr.center().y),
                                    Align2::RIGHT_CENTER,
                                    t(lang, "当前", "Active"),
                                    FontId::proportional(12.0),
                                    tile_fg,
                                );
                            } else {
                                let kind_lbl = dev.connection.label();
                                let pill_r = Rect::from_center_size(
                                    Pos2::new(dr.right() - 30.0, dr.center().y),
                                    Vec2::new(40.0, 22.0),
                                );
                                ui.painter().rect_filled(
                                    pill_r,
                                    CornerRadius::same(11),
                                    p.surface_elevated,
                                );
                                ui.painter().text(
                                    pill_r.center(),
                                    Align2::CENTER_CENTER,
                                    kind_lbl,
                                    FontId::proportional(11.0),
                                    p.text_secondary,
                                );
                            }

                            if dresp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if dresp.clicked() {
                                select_serial = Some(dev.serial.clone());
                                close = true;
                            }
                            ui.add_space(6.0);
                        }
                    }

                    // Current Device Quick Actions: [重命名设备] [断开连接]
                    if let Some(dev) = app.selected_device().cloned() {
                        ui.add_space(6.0);
                        let cur_name = app.device_display_name(&dev);
                        let half_w = (inner_w - 8.0) * 0.5;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            let (rn_r, rn_resp) =
                                ui.allocate_exact_size(Vec2::new(half_w, 42.0), Sense::click());
                            ui.painter().rect_filled(
                                rn_r,
                                CornerRadius::same(21),
                                if rn_resp.hovered() { p.surface_elevated } else { p.surface },
                            );
                            let rn_lbl = t(lang, "重命名设备", "Rename");
                            let rn_g = ui.painter().layout_no_wrap(
                                rn_lbl.to_string(),
                                FontId::proportional(13.0),
                                p.text_primary,
                            );
                            let rn_sx = rn_r.center().x - (16.0 + 6.0 + rn_g.size().x) * 0.5;
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(rn_sx + 8.0, rn_r.center().y),
                                    Vec2::splat(15.0),
                                ),
                                Icon::Edit,
                                p.text_secondary,
                            );
                            ui.painter().text(
                                Pos2::new(rn_sx + 22.0, rn_r.center().y),
                                Align2::LEFT_CENTER,
                                rn_lbl,
                                FontId::proportional(13.0),
                                p.text_primary,
                            );
                            if rn_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if rn_resp.clicked() {
                                rename_serial = Some((dev.serial.clone(), cur_name));
                                close = true;
                            }

                            let (dc_r, dc_resp) =
                                ui.allocate_exact_size(Vec2::new(half_w, 42.0), Sense::click());
                            ui.painter()
                                .rect_filled(dc_r, CornerRadius::same(21), p.danger_soft);
                            let dc_lbl = t(lang, "断开连接", "Disconnect");
                            let dc_g = ui.painter().layout_no_wrap(
                                dc_lbl.to_string(),
                                FontId::proportional(13.0),
                                p.danger,
                            );
                            let dc_sx = dc_r.center().x - (16.0 + 6.0 + dc_g.size().x) * 0.5;
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(dc_sx + 8.0, dc_r.center().y),
                                    Vec2::splat(15.0),
                                ),
                                Icon::Unplug,
                                p.danger,
                            );
                            ui.painter().text(
                                Pos2::new(dc_sx + 22.0, dc_r.center().y),
                                Align2::LEFT_CENTER,
                                dc_lbl,
                                FontId::proportional(13.0),
                                p.danger,
                            );
                            if dc_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if dc_resp.clicked() {
                                remove_serial = Some(dev.serial.clone());
                                close = true;
                            }
                        });
                    }

                    ui.add_space(10.0);

                    // Primary Add Wireless Device Action Pill
                    let (add_r, add_resp) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 46.0), Sense::click());
                    ui.painter().rect_filled(
                        add_r,
                        CornerRadius::same(23),
                        if add_resp.hovered() { p.accent_hover } else { p.accent },
                    );
                    let add_lbl = t(lang, "添加无线设备 / 扫码连接", "Add Wireless / QR Pair");
                    let add_g = ui.painter().layout_no_wrap(
                        add_lbl.to_string(),
                        FontId::proportional(13.5),
                        p.accent_btn_ink,
                    );
                    let add_sx = add_r.center().x - (18.0 + 8.0 + add_g.size().x) * 0.5;
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(
                            Pos2::new(add_sx + 9.0, add_r.center().y),
                            Vec2::splat(17.0),
                        ),
                        Icon::Plus,
                        p.accent_btn_ink,
                    );
                    ui.painter().text(
                        Pos2::new(add_sx + 26.0, add_r.center().y),
                        Align2::LEFT_CENTER,
                        add_lbl,
                        FontId::proportional(13.5),
                        p.accent_btn_ink,
                    );
                    if add_resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if add_resp.clicked() {
                        open_wireless = true;
                        close = true;
                    }
                });
        });

    let modal_blocked = app.show_close_dialog
        || app.editing_alias_serial.is_some()
        || app.editing_app_override.is_some();
    if !modal_blocked && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    } else if ctx.input(|i| i.pointer.primary_clicked() || i.pointer.secondary_clicked()) {
        if let Some(pos) = ctx.pointer_interact_pos() {
            let top_pill = if is_wide_deck {
                Rect::from_min_max(
                    Pos2::new(screen.left() + 16.0, screen.top() + 16.0),
                    Pos2::new(screen.left() + 344.0, screen.top() + 60.0),
                )
            } else {
                Rect::from_min_max(
                    Pos2::new(screen.left() + 14.0, screen.top() + 14.0),
                    Pos2::new(screen.right() - 14.0, screen.top() + 58.0),
                )
            };
            if !area_resp.response.rect.contains(pos) && !top_pill.contains(pos) {
                close = true;
            }
        }
    }

    if close {
        app.device_dropdown_open = false;
    }
    if let Some(s) = select_serial {
        app.select_device(s);
    }
    if let Some((s, name)) = rename_serial {
        app.editing_alias_serial = Some(s);
        app.alias_draft = name;
    }
    if let Some(s) = remove_serial {
        app.remove_or_disconnect_device(&s);
    }
    if open_wireless {
        app.switch_tab(ActiveTab::Wireless);
    }
    if do_refresh {
        app.refresh_devices();
    }
}

/// Unified Pixel Launcher M3 Expressive right-click context menus with 160ms self-dismiss guard.
fn render_context_menus(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let elapsed_dur = app.context_menu_opened_at.elapsed();
    let can_dismiss_outside = elapsed_dur >= Duration::from_millis(160);
    let anim_t = (elapsed_dur.as_secs_f32() / 0.14).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - anim_t).powi(3);
    let slide_y = (1.0 - ease) * 8.0;

    // 1. App Icon Context Menu
    if let Some((pos, serial, app_info)) = app.app_context_menu.clone() {
        let menu_w = 216.0_f32;
        let menu_h = 186.0_f32;
        // Center bubble above the app icon so the pointer arrow sits directly over the icon's top center
        let place_above = pos.y - menu_h - 14.0 >= screen.top() + 12.0;
        let clamped_x = (pos.x - menu_w * 0.5)
            .clamp(screen.left() + 12.0, (screen.right() - menu_w - 12.0).max(screen.left() + 12.0));
        let clamped_y = if place_above {
            pos.y - menu_h - 10.0 + slide_y
        } else {
            (pos.y + 44.0 + slide_y).min((screen.bottom() - menu_h - 12.0).max(screen.top() + 12.0))
        };
        let clamped = Pos2::new(clamped_x, clamped_y);
        let mut close = false;
        let is_pinned = app
            .config
            .pinned_tray_apps
            .iter()
            .any(|a| a.package == app_info.package);
        let has_custom = app.config.app_overrides.contains_key(&app_info.package);

        let bubble_bg = if p.is_dark {
            Color32::from_rgb(0x28, 0x2C, 0x36)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 246)
        };

        let area_resp = egui::Area::new(egui::Id::new("app_icon_ctx_menu_v7"))
            .order(Order::Foreground)
            .fixed_pos(clamped)
            .show(ctx, |ui| {
                ui.multiply_opacity(ease.max(0.08));
                let frame_resp = Frame::new()
                    .fill(bubble_bg)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if p.is_dark {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                        } else {
                            Color32::from_rgba_unmultiplied(15, 23, 42, 20)
                        },
                    ))
                    .corner_radius(CornerRadius::same(22))
                    .shadow(p.toast_shadow)
                    .inner_margin(Margin::symmetric(6, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(menu_w - 12.0);
                        ui.spacing_mut().item_spacing.y = 2.0;

                        let items: [(Icon, &str, bool); 4] = [
                            (
                                Icon::Monitor,
                                t(lang, "虚拟显示器打开", "Open in Virtual Display"),
                                false,
                            ),
                            (
                                Icon::Sliders,
                                if has_custom {
                                    t(lang, "画面参数（已自定）", "Display Params (Custom)")
                                } else {
                                    t(lang, "自定义画面参数", "Display Params")
                                },
                                false,
                            ),
                            (
                                Icon::Upload,
                                t(lang, "添加到主屏幕", "Create Shortcut"),
                                false,
                            ),
                            (
                                Icon::Bookmark,
                                if is_pinned {
                                    t(lang, "移出常用应用", "Remove from Favorites")
                                } else {
                                    t(lang, "添加到常用应用", "Add to Favorites")
                                },
                                is_pinned,
                            ),
                        ];

                        for (idx, (ic, lbl, active_tint)) in items.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::new(menu_w - 12.0, 40.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::same(14),
                                    if p.is_dark {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                                    } else {
                                        Color32::from_rgba_unmultiplied(11, 87, 208, 20)
                                    },
                                );
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let ic_col = if *active_tint { p.accent } else { p.text_primary };
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(r.left() + 24.0, r.center().y),
                                    Vec2::splat(18.0),
                                ),
                                *ic,
                                ic_col,
                            );
                            ui.painter().text(
                                Pos2::new(r.left() + 48.0, r.center().y),
                                Align2::LEFT_CENTER,
                                *lbl,
                                FontId::proportional(theme::type_scale::BODY),
                                p.text_primary,
                            );
                            if resp.clicked() {
                                match idx {
                                    0 => {
                                        app.start_app_session(
                                            &serial,
                                            LaunchMode::VirtualDisplay,
                                            Some((&app_info.package, &app_info.name)),
                                            false,
                                        );
                                    }
                                    1 => {
                                        let existing = app
                                            .config
                                            .app_overrides
                                            .get(&app_info.package)
                                            .cloned()
                                            .unwrap_or_default();
                                        app.editing_app_override = Some((
                                            app_info.package.clone(),
                                            app_info.name.clone(),
                                            existing,
                                        ));
                                    }
                                    2 => {
                                        app.create_app_desktop_shortcut(&serial, &app_info);
                                    }
                                    _ => {
                                        let added = app.config.toggle_pinned_tray_app(
                                            &app_info.package,
                                            &app_info.name,
                                        );
                                        app.save_config();
                                        app.push_toast(
                                            LogLevel::Info,
                                            if added {
                                                format!("已添加到常用应用：{}", app_info.name)
                                            } else {
                                                format!("已移出常用应用：{}", app_info.name)
                                            },
                                            None,
                                        );
                                    }
                                }
                                close = true;
                            }
                        }
                    });

                // Speech-bubble pointer triangle matching Pixel Launcher (image_2.png)
                let br = frame_resp.response.rect;
                let tip_x = pos.x.clamp(br.left() + 26.0, br.right() - 26.0);
                let tri = if place_above {
                    vec![
                        Pos2::new(tip_x - 7.0, br.bottom() - 1.0),
                        Pos2::new(tip_x + 7.0, br.bottom() - 1.0),
                        Pos2::new(tip_x, br.bottom() + 7.0),
                    ]
                } else {
                    vec![
                        Pos2::new(tip_x - 7.0, br.top() + 1.0),
                        Pos2::new(tip_x + 7.0, br.top() + 1.0),
                        Pos2::new(tip_x, br.top() - 7.0),
                    ]
                };
                ui.painter().add(Shape::convex_polygon(tri, bubble_bg, Stroke::NONE));
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        } else if can_dismiss_outside
            && ctx.input(|i| i.pointer.primary_clicked() || i.pointer.secondary_clicked())
        {
            if let Some(p_click) = ctx.pointer_interact_pos() {
                if !area_resp.response.rect.contains(p_click) {
                    close = true;
                }
            }
        }
        if close {
            app.app_context_menu = None;
        }
    }

    // 2. File Manager Entry Context Menu (unified Pixel Launcher M3 Expressive bubble matching main screen)
    if let Some((pos, entry)) = app.file_context_menu.clone() {
        let is_apk = !entry.is_dir && entry.name.to_ascii_lowercase().ends_with(".apk");
        let menu_w = 224.0_f32;

        #[derive(Clone, Copy)]
        enum FileMenuAction {
            InstallApk,
            Open,
            Download,
            Rename,
            MultiSelect,
            Delete,
        }
        #[derive(Clone, Copy)]
        enum RowTone {
            Normal,
            Accent,
            Danger,
        }

        let mut items: Vec<(Icon, &str, FileMenuAction, RowTone)> = Vec::with_capacity(6);
        if is_apk {
            items.push((
                Icon::Package,
                t(lang, "安装到手机 (APK)", "Install APK"),
                FileMenuAction::InstallApk,
                RowTone::Accent,
            ));
        }
        if entry.is_dir {
            items.push((
                Icon::Folder,
                t(lang, "打开文件夹", "Open Folder"),
                FileMenuAction::Open,
                RowTone::Normal,
            ));
        } else {
            items.push((
                Icon::File,
                t(lang, "打开 / 预览", "Open / Preview"),
                FileMenuAction::Open,
                RowTone::Normal,
            ));
            items.push((
                Icon::Download,
                t(lang, "下载到电脑", "Download to PC"),
                FileMenuAction::Download,
                RowTone::Normal,
            ));
        }
        items.push((
            Icon::Edit,
            t(lang, "重命名", "Rename"),
            FileMenuAction::Rename,
            RowTone::Normal,
        ));
        items.push((
            Icon::Check,
            t(lang, "多选此项", "Select Item"),
            FileMenuAction::MultiSelect,
            RowTone::Normal,
        ));
        items.push((
            Icon::Trash,
            t(lang, "删除", "Delete"),
            FileMenuAction::Delete,
            RowTone::Danger,
        ));

        let menu_h = 34.0 + items.len() as f32 * 42.0 + 18.0;
        let place_above = pos.y - menu_h - 14.0 >= screen.top() + 12.0;
        let clamped_x = (pos.x - menu_w * 0.5).clamp(
            screen.left() + 12.0,
            (screen.right() - menu_w - 12.0).max(screen.left() + 12.0),
        );
        let clamped_y = if place_above {
            pos.y - menu_h - 10.0 + slide_y
        } else {
            (pos.y + 12.0 + slide_y)
                .min((screen.bottom() - menu_h - 12.0).max(screen.top() + 12.0))
        };
        let clamped = Pos2::new(clamped_x, clamped_y);
        let mut close = false;

        let bubble_bg = if p.is_dark {
            Color32::from_rgb(0x28, 0x2C, 0x36)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 246)
        };
        let border_col = if p.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 20)
        };

        let area_resp = egui::Area::new(egui::Id::new("file_ctx_menu_v7"))
            .order(Order::Tooltip)
            .fixed_pos(clamped)
            .show(ctx, |ui| {
                ui.multiply_opacity(ease.max(0.08));
                let frame_resp = Frame::new()
                    .fill(bubble_bg)
                    .stroke(Stroke::new(1.0_f32, border_col))
                    .corner_radius(CornerRadius::same(22))
                    .shadow(p.toast_shadow)
                    .inner_margin(Margin::symmetric(6, 8))
                    .show(ui, |ui| {
                        let inner_w = menu_w - 12.0;
                        ui.set_min_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 2.0;

                        // Compact filename caption pill at top of bubble
                        let short_n: String = if entry.name.chars().count() > 20 {
                            format!("{}…", entry.name.chars().take(19).collect::<String>())
                        } else {
                            entry.name.clone()
                        };
                        let (hdr_r, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, 24.0), Sense::hover());
                        ui.painter().text(
                            Pos2::new(hdr_r.left() + 16.0, hdr_r.center().y),
                            Align2::LEFT_CENTER,
                            &short_n,
                            FontId::proportional(11.5),
                            p.text_muted,
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(hdr_r.left() + 12.0, hdr_r.bottom() - 1.0),
                                Pos2::new(hdr_r.right() - 12.0, hdr_r.bottom() - 1.0),
                            ],
                            Stroke::new(1.0_f32, border_col),
                        );

                        for (ic, lbl, action, tone) in &items {
                            if matches!(tone, RowTone::Danger) {
                                let (div_r, _) =
                                    ui.allocate_exact_size(Vec2::new(inner_w, 6.0), Sense::hover());
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(div_r.left() + 12.0, div_r.center().y),
                                        Pos2::new(div_r.right() - 12.0, div_r.center().y),
                                    ],
                                    Stroke::new(1.0_f32, border_col),
                                );
                            }

                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(inner_w, 40.0), Sense::click());
                            if resp.hovered() {
                                let hov_bg = match tone {
                                    RowTone::Danger => p.danger_soft,
                                    _ if p.is_dark => {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                                    }
                                    _ => Color32::from_rgba_unmultiplied(37, 99, 235, 18),
                                };
                                ui.painter()
                                    .rect_filled(r, CornerRadius::same(14), hov_bg);
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let (ic_col, txt_col) = match tone {
                                RowTone::Normal => (p.text_primary, p.text_primary),
                                RowTone::Accent => (p.accent, p.accent_text),
                                RowTone::Danger => (p.danger, p.danger),
                            };
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(r.left() + 24.0, r.center().y),
                                    Vec2::splat(18.0),
                                ),
                                *ic,
                                ic_col,
                            );
                            ui.painter().text(
                                Pos2::new(r.left() + 48.0, r.center().y),
                                Align2::LEFT_CENTER,
                                *lbl,
                                FontId::proportional(theme::type_scale::BODY),
                                txt_col,
                            );
                            if resp.clicked() {
                                match action {
                                    FileMenuAction::InstallApk => {
                                        app.install_remote_apk(&entry);
                                    }
                                    FileMenuAction::Open => {
                                        if entry.is_dir {
                                            app.load_remote_dir(&entry.full_path);
                                        } else {
                                            app.open_remote_file_in_os(&entry);
                                        }
                                    }
                                    FileMenuAction::Download => {
                                        app.download_remote_file(&entry);
                                    }
                                    FileMenuAction::Rename => {
                                        app.fm_renaming = Some((entry.clone(), entry.name.clone()));
                                        app.fm_request_rename_focus = true;
                                    }
                                    FileMenuAction::MultiSelect => {
                                        app.fm_selected_paths.insert(entry.full_path.clone());
                                        app.fm_multi_select = !app.fm_selected_paths.is_empty();
                                        app.fm_selected_path = Some(entry.full_path.clone());
                                        app.fm_anchor_path = Some(entry.full_path.clone());
                                        app.fm_focused_path = Some(entry.full_path.clone());
                                    }
                                    FileMenuAction::Delete => {
                                        app.delete_remote_entry(&entry);
                                    }
                                }
                                close = true;
                            }
                        }
                    });

                // Speech-bubble pointer triangle matching main screen app context menu
                let br = frame_resp.response.rect;
                let tip_x = pos.x.clamp(br.left() + 26.0, br.right() - 26.0);
                let tri = if place_above {
                    vec![
                        Pos2::new(tip_x - 7.0, br.bottom() - 1.0),
                        Pos2::new(tip_x + 7.0, br.bottom() - 1.0),
                        Pos2::new(tip_x, br.bottom() + 7.0),
                    ]
                } else {
                    vec![
                        Pos2::new(tip_x - 7.0, br.top() + 1.0),
                        Pos2::new(tip_x + 7.0, br.top() + 1.0),
                        Pos2::new(tip_x, br.top() - 7.0),
                    ]
                };
                ui.painter()
                    .add(Shape::convex_polygon(tri, bubble_bg, Stroke::NONE));
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        } else if can_dismiss_outside
            && ctx.input(|i| i.pointer.primary_clicked() || i.pointer.secondary_clicked())
        {
            if let Some(p_click) = ctx.pointer_interact_pos() {
                if !area_resp.response.rect.contains(p_click) {
                    close = true;
                }
            }
        }
        if close {
            app.file_context_menu = None;
        }
    }
}

fn render_alias_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some(serial) = app.editing_alias_serial.clone() else {
        return;
    };
    let lang = app.config.language;
    let mut save = false;
    let mut clear = false;
    let mut cancel = !app.show_close_dialog && ctx.input(|i| i.key_pressed(egui::Key::Escape));

    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("rename_device_scrim"))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 140 } else { 85 }),
            );
            if resp.clicked() {
                cancel = true;
            }
        });

    egui::Window::new("rename_device_dialog")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(28))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::same(22)),
        )
        .fixed_size(Vec2::new(340.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(t(lang, "重命名设备", "Rename Device"))
                    .size(theme::type_scale::TITLE_LG)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(t(lang, "自定义显示名称", "Custom display name"))
                    .size(theme::type_scale::LABEL)
                    .color(p.text_secondary),
            );
            ui.add_space(6.0);
            let te = ui.add(
                egui::TextEdit::singleline(&mut app.alias_draft)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(12, 8)),
            );
            if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                save = true;
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if studio_button(ui, p, t(lang, "恢复默认", "Reset"), None, ButtonVariant::Subtle, true)
                    .clicked()
                {
                    clear = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if studio_button(
                        ui,
                        p,
                        t(lang, "保存", "Save"),
                        Some(Icon::Check),
                        ButtonVariant::Primary,
                        true,
                    )
                    .clicked()
                    {
                        save = true;
                    }
                    if studio_button(ui, p, t(lang, "取消", "Cancel"), None, ButtonVariant::Subtle, true)
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
        });

    if save {
        let trimmed = app.alias_draft.trim().to_string();
        if trimmed.is_empty() {
            app.config.device_aliases.remove(&serial);
        } else {
            app.config.device_aliases.insert(serial, trimmed);
        }
        app.save_config();
        app.editing_alias_serial = None;
    } else if clear {
        app.config.device_aliases.remove(&serial);
        app.save_config();
        app.editing_alias_serial = None;
    } else if cancel {
        app.editing_alias_serial = None;
    }
}

fn render_close_choice_dialog(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let mut do_tray = false;
    let mut do_quit = false;
    let mut do_cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    // Subtle modal scrim
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("close_prompt_scrim"))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 140 } else { 85 }),
            );
            if resp.clicked() {
                do_cancel = true;
            }
        });

    egui::Window::new("close_prompt_dialog")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(28))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::same(22)),
        )
        .fixed_size(Vec2::new(340.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(t(lang, "关闭 Scrcpy Desk", "Close Scrcpy Desk"))
                    .size(theme::type_scale::TITLE_LG)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new(t(
                    lang,
                    "关闭窗口时希望如何处理？最小化到托盘后，左键托盘图标即可快速打开投屏。",
                    "How would you like to close the window? When minimized to tray, left-clicking the tray icon launches mirroring directly.",
                ))
                .size(theme::type_scale::BODY)
                .color(p.text_secondary),
            );
            ui.add_space(14.0);
            studio_checkbox(
                ui,
                p,
                &mut app.close_remember_choice,
                t(lang, "记住我的选择", "Remember my choice"),
            );
            ui.add_space(18.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if studio_button(
                    ui,
                    p,
                    t(lang, "最小化到托盘", "To tray"),
                    None,
                    ButtonVariant::Primary,
                    true,
                )
                .clicked()
                {
                    do_tray = true;
                }
                if studio_button(
                    ui,
                    p,
                    t(lang, "直接退出", "Quit"),
                    None,
                    ButtonVariant::Subtle,
                    true,
                )
                .clicked()
                {
                    do_quit = true;
                }
                if studio_button(
                    ui,
                    p,
                    t(lang, "取消", "Cancel"),
                    None,
                    ButtonVariant::Subtle,
                    true,
                )
                .clicked()
                {
                    do_cancel = true;
                }
            });
        });

    if do_tray {
        if app.close_remember_choice {
            app.config.close_action = CloseAction::MinimizeToTray;
            app.save_config();
        }
        app.minimize_to_tray_now(ctx);
    } else if do_quit {
        if app.close_remember_choice {
            app.config.close_action = CloseAction::Quit;
            app.save_config();
        }
        app.request_quit_now(ctx);
    } else if do_cancel {
        app.show_close_dialog = false;
        app.close_remember_choice = false;
    }
}

fn render_toasts(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if app.toasts.is_empty() {
        return;
    }
    let lang = app.config.language;
    let mut open_folder_req: Option<std::path::PathBuf> = None;
    let mut launch_vd_req: Option<(String, String, String)> = None;

    egui::Area::new(egui::Id::new("toast_stack_v7"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for toast in app.toasts.iter().rev().take(2) {
                let accent = match toast.level {
                    LogLevel::Success => p.success,
                    LogLevel::Warn => p.warning,
                    LogLevel::Error => p.danger,
                    LogLevel::Info => p.accent,
                };
                Frame::new()
                    .fill(p.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, p.border_strong))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(p.toast_shadow)
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.horizontal(|ui| {
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 4.0, accent);
                            ui.label(
                                RichText::new(&toast.message)
                                    .size(12.0)
                                    .color(p.text_primary),
                            );
                            if let Some(dir) = &toast.open_folder {
                                if ui.small_button(t(lang, "打开", "Open")).clicked() {
                                    open_folder_req = Some(dir.clone());
                                }
                            }
                            if let Some(vd) = &toast.launch_vd_app {
                                if ui.small_button(t(lang, "虚拟屏打开", "Open in VD")).clicked() {
                                    launch_vd_req = Some(vd.clone());
                                }
                            }
                        });
                    });
            }
        });

    if let Some(dir) = open_folder_req {
        let _ = paths::open_folder_in_explorer(&dir);
    }
    if let Some((serial, pkg, name)) = launch_vd_req {
        app.start_app_session(&serial, LaunchMode::VirtualDisplay, Some((&pkg, &name)), false);
    }
}

/// Fixed 1:1 circular clip-path theme reveal (unclamped linear UVs + screen clip rect => ZERO warping!).
fn render_true_circular_reveal(
    ctx: &egui::Context,
    origin: Pos2,
    started_at: std::time::Instant,
    old_tex: &egui::TextureHandle,
) {
    let screen = ctx.screen_rect();
    if screen.width() <= 1.0 || screen.height() <= 1.0 {
        return;
    }
    let elapsed = started_at.elapsed().as_secs_f32();
    let progress = (elapsed / 0.42).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - progress).powi(3);

    let corners = [
        screen.left_top(),
        screen.right_top(),
        screen.right_bottom(),
        screen.left_bottom(),
    ];
    let max_r = corners
        .iter()
        .map(|c| origin.distance(*c))
        .fold(0.0_f32, f32::max)
        + 16.0;
    let inner_r = (eased * max_r).max(1.0);
    let outer_r = max_r + 32.0;

    let segments = 96usize;
    let mut mesh = Mesh::with_texture(old_tex.id());
    // IMPORTANT: Do NOT clamp UVs! Unclamped linear UVs + GPU clip_rect(screen) ensures
    // every visible pixel of old_tex stays 1:1 pixel-accurate with ZERO stretching/warping!
    let uv_for = |pt: Pos2| {
        Pos2::new(
            (pt.x - screen.left()) / screen.width(),
            (pt.y - screen.top()) / screen.height(),
        )
    };

    for i in 0..=segments {
        let a = (i as f32 / segments as f32) * TAU;
        let dir = Vec2::new(a.cos(), a.sin());
        let p_in = origin + dir * inner_r;
        let p_out = origin + dir * outer_r;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_in,
            uv: uv_for(p_in),
            color: Color32::WHITE,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_out,
            uv: uv_for(p_out),
            color: Color32::WHITE,
        });
    }
    for i in 0..segments {
        let b = (i * 2) as u32;
        mesh.add_triangle(b, b + 1, b + 2);
        mesh.add_triangle(b + 1, b + 3, b + 2);
    }

    let painter = ctx
        .layer_painter(egui::LayerId::new(
            Order::Tooltip,
            egui::Id::new("theme_reveal_layer"),
        ))
        .with_clip_rect(screen);
    painter.add(Shape::mesh(mesh));
}
