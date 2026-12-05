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
use crate::ui::widgets::{
    fluent_menu_frame, fluent_menu_item, fluent_menu_separator, studio_button, studio_checkbox,
    ButtonVariant,
};

pub fn render_root(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    // Ensure Material You wallpaper texture is loaded
    app.ensure_wallpaper_texture(ctx);

    // 1. Full-bleed Portrait Canvas (Material You Wallpaper + Proportional Live Screenshot)
    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.canvas).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            let full = ui.max_rect();
            draw_immersive_background(app, ui, full, p);
            render_top_glass_bar(app, ui, full, p);

            let is_hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
            if is_hovering_files {
                draw_drop_overlay(app, ui, full, p);
            }
        });

    // 2. Active Sheet Overlay
    match app.active_tab {
        ActiveTab::Deck => deck::render_immersive_deck(app, ctx, p),
        ActiveTab::Files => files::render_files_sheet(app, ctx, p),
        ActiveTab::Wireless => wireless::render_wireless_sheet(app, ctx, p),
    }

    // 3. Full-Window Native Android 15 `投屏设置` App Overlay (animated 100% edge-to-edge)
    preferences::render_fullscreen_settings(app, ctx, p);

    // 4. Device Switcher Modal Dialog (设备菜单三)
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

    // 7. Toasts & Fixed 1:1 Circular Theme Reveal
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

/// Renders the Pixel Material You wavy wallpaper + optional proportional live screenshot.
fn draw_immersive_background(app: &ScrcpyDeskApp, ui: &egui::Ui, rect: Rect, p: &Palette) {
    let painter = ui.painter();

    // Base Material You wavy wallpaper (or smooth fallback gradient)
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
    } else {
        // MD3 tonal fallback gradient derived from the active scheme.
        let top_c = p.surface_container_high;
        let mid_c = p.surface_container;
        let bot_c = p.surface_container_low;
        let mid_y = rect.top() + rect.height() * 0.5;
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
    }

    // Soft surface veil so wallpaper harmonizes with foreground glass cards
    let veil = Color32::from_rgba_unmultiplied(
        p.canvas.r(),
        p.canvas.g(),
        p.canvas.b(),
        if p.is_dark { 150 } else { 118 },
    );
    painter.rect_filled(rect, CornerRadius::ZERO, veil);

    let preview_tex = app
        .selected_serial
        .as_ref()
        .and_then(|s| app.preview_textures.get(s));

    if let Some(tex) = preview_tex {
        let ts = tex.size_vec2();
        if ts.x > 1.0 && ts.y > 1.0 {
            let stage = if rect.width() >= 680.0 {
                // Wide mode: center inside 328px Left Control Column above controls
                Rect::from_min_max(
                    Pos2::new(rect.left() + 24.0, rect.top() + 72.0),
                    Pos2::new(rect.left() + 336.0, (rect.bottom() - 260.0).max(rect.top() + 190.0)),
                )
            } else {
                // Portrait mode: center strictly between top bar and bottom sheet with clean breathing room
                Rect::from_min_max(
                    Pos2::new(rect.left() + 20.0, rect.top() + 70.0),
                    Pos2::new(rect.right() - 20.0, (rect.bottom() - 282.0).max(rect.top() + 200.0)),
                )
            };
            let scale = (stage.width() / ts.x).min(stage.height() / ts.y);
            let draw_size = Vec2::new(ts.x * scale, ts.y * scale);
            let draw_rect = Rect::from_center_size(stage.center(), draw_size);

            // Soft elevation shadow + true rounded live phone screenshot (zero square corner bleed!)
            painter.rect_filled(
                draw_rect.translate(Vec2::new(0.0, 4.0)).expand(2.0),
                CornerRadius::same(16),
                Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 90 } else { 36 }),
            );
            egui::Image::from_texture((tex.id(), draw_size))
                .corner_radius(CornerRadius::same(16))
                .paint_at(ui, draw_rect);
            painter.rect_stroke(
                draw_rect,
                CornerRadius::same(16),
                Stroke::new(1.0_f32, p.outline_variant),
                StrokeKind::Inside,
            );
        }
    }
}

/// Top floating unified Material You capsule (图一):
/// Single full-width white pill containing Left = green status dot + device name, Right = Android 17 battery pill.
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

    // MD3 tonal top app bar: surface-container + on-surface content.
    let pill_bg = p.surface_container;
    let pill_hover = p.surface_container_high;
    let pill_ink = p.on_surface;
    let pill_border = p.outline_variant;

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
                    DeviceState::Unauthorized => p.warning,
                    _ => p.error,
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

    // Soft tonal elevation underneath the MD3 top app bar.
    ui.painter().rect_filled(
        bar_rect.translate(Vec2::new(0.0, 1.0)),
        CornerRadius::same(16),
        p.surface_container_high,
    );
    ui.painter().rect(
        bar_rect,
        CornerRadius::same(16),
        bg,
        Stroke::new(1.0_f32, pill_border),
        StrokeKind::Inside,
    );

    // Left: status dot + device name (title-medium).
    ui.painter().circle_filled(
        Pos2::new(bar_rect.left() + 18.0, bar_rect.center().y),
        4.5,
        dot_color,
    );
    ui.painter().text(
        Pos2::new(bar_rect.left() + 31.0, bar_rect.center().y),
        Align2::LEFT_CENTER,
        &dev_label,
        FontId::proportional(theme::typescale::TITLE_MEDIUM),
        pill_ink,
    );

    // Right: Android battery pill inside the same bar.
    if let Some(dev) = &selected {
        if let Some(lvl) = dev.battery_level {
            let bat_w = if dev.is_charging { 56.0 } else { 48.0 };
            let bat_center = Pos2::new(bar_rect.right() - 14.0 - bat_w * 0.5, bar_rect.center().y);
            draw_android17_battery(ui.painter(), bat_center, lvl, dev.is_charging, p);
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

/// MD3-token battery indicator: semantic fills (`error` low, `success` charging,
/// `on-surface` normal) that keep AA contrast in both themes.
fn draw_android17_battery(painter: &egui::Painter, center: Pos2, level: u8, charging: bool, p: &Palette) {
    let body_x = if charging { center.x - 5.0 } else { center.x - 1.5 };
    let body = Rect::from_center_size(Pos2::new(body_x, center.y), Vec2::new(42.0, 20.0));

    let track_bg = if charging {
        p.success_soft
    } else {
        p.surface_container_highest
    };

    painter.rect_filled(body, CornerRadius::same(6), track_bg);

    let (fill_color, text_on_fill, text_on_track) = if charging {
        (p.success, p.surface_container_lowest, p.on_surface)
    } else if level <= 20 {
        (p.error, p.on_error, p.on_error)
    } else {
        (p.on_surface, p.surface_container_lowest, p.on_surface_variant)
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
            p.on_surface,
            Stroke::new(1.4_f32, p.surface_container_lowest),
        ));
    } else {
        let cap = Rect::from_min_size(
            Pos2::new(body.right() + 2.0, center.y - 4.0),
            Vec2::new(2.5, 8.0),
        );
        painter.rect_filled(cap, CornerRadius::same(1), p.outline);
    }

    let label = format!("{}", level);
    let font = FontId::proportional(theme::typescale::LABEL_MEDIUM);
    painter.with_clip_rect(fill_rect).text(
        body.center(),
        Align2::CENTER_CENTER,
        &label,
        font.clone(),
        text_on_fill,
    );
    let unfilled_rect = Rect::from_min_max(Pos2::new(fill_rect.right(), body.top()), body.max);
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

fn draw_drop_overlay(app: &ScrcpyDeskApp, ui: &egui::Ui, full: Rect, p: &Palette) {
    let lang = app.config.language;
    let overlay = full.shrink(14.0);
    ui.painter().rect_filled(full, CornerRadius::ZERO, p.scrim);
    ui.painter().rect(
        overlay,
        CornerRadius::same(theme::shape::LARGE),
        p.primary_container,
        Stroke::new(2.0_f32, p.primary),
        StrokeKind::Inside,
    );
    let target = if app.active_tab == ActiveTab::Files {
        app.fm_current_dir.as_str()
    } else {
        app.config.push_target_dir.as_str()
    };
    ui.painter().text(
        Pos2::new(overlay.center().x, overlay.center().y - 12.0),
        Align2::CENTER_CENTER,
        format!("{} {}", t(lang, "松开上传到", "Drop to upload to"), target),
        FontId::proportional(16.0),
        p.on_primary_container,
    );
    ui.painter().text(
        Pos2::new(overlay.center().x, overlay.center().y + 16.0),
        Align2::CENTER_CENTER,
        t(lang, ".apk 文件将自动安装到手机", ".apk files will auto-install to device"),
        FontId::proportional(theme::typescale::BODY_SMALL),
        p.primary,
    );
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
                .fill(p.surface_container_high)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(theme::shape::LARGE))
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
                                    .size(theme::typescale::TITLE_MEDIUM)
                                    .strong()
                                    .color(p.on_surface),
                            );
                            let count_txt = if lang.is_en() {
                                format!("{} device(s) available", devices.len())
                            } else {
                                format!("已发现 {} 台可用设备", devices.len())
                            };
                            ui.label(
                                RichText::new(count_txt)
                                    .size(theme::typescale::BODY_SMALL)
                                    .color(p.text_secondary),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (rr, rresp) =
                                ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                            let rbg = if rresp.hovered() {
                                p.surface_container_highest
                            } else {
                                Color32::TRANSPARENT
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
                                p.secondary_container
                            } else if dresp.hovered() {
                                p.surface_container_highest
                            } else {
                                Color32::TRANSPARENT
                            };
                            let tile_fg = if is_sel {
                                p.on_secondary_container
                            } else {
                                p.on_surface
                            };
                            ui.painter()
                                .rect_filled(dr, CornerRadius::same(theme::shape::MEDIUM), tile_bg);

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
                                    p.on_primary,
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
                                    p.surface_container_highest,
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
                                    CornerRadius::same(20),
                                    if rn_resp.hovered() { p.surface_container_highest } else { Color32::TRANSPARENT },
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
                                .rect_filled(dc_r, CornerRadius::same(20), p.error_container);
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
                        if add_resp.hovered() {
                            theme::mix(p.primary, p.on_primary, 0.08)
                        } else {
                            p.primary
                        },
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

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    } else if ctx.input(|i| i.pointer.primary_clicked() || i.pointer.secondary_clicked()) {
        if let Some(pos) = ctx.pointer_interact_pos() {
            let top_pill = if is_wide_deck {
                Rect::from_min_max(Pos2::new(26.0, 26.0), Pos2::new(290.0, 72.0))
            } else {
                Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(270.0, 56.0))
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

/// Computes smart menu position that flips upward/leftward near screen edges (C5).
fn smart_menu_pos(cursor: Pos2, menu_w: f32, menu_h: f32, screen: Rect, slide_y: f32) -> Pos2 {
    let x = if cursor.x + menu_w > screen.right() - 10.0 {
        (cursor.x - menu_w).max(screen.left() + 10.0)
    } else {
        cursor.x.max(screen.left() + 10.0)
    };
    let base_y = if cursor.y + menu_h > screen.bottom() - 10.0 {
        (cursor.y - menu_h).max(screen.top() + 10.0)
    } else {
        cursor.y.max(screen.top() + 10.0)
    };
    Pos2::new(x, base_y + slide_y)
}

/// Redesigned Fluent right-click context menus with 160ms self-dismiss guard so right-clicking NEVER fails!
fn render_context_menus(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let elapsed_dur = app.context_menu_opened_at.elapsed();
    let can_dismiss_outside = elapsed_dur >= Duration::from_millis(160);
    let anim_t = (elapsed_dur.as_secs_f32() / 0.14).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - anim_t).powi(3);
    let slide_y = (1.0 - ease) * 8.0;
    let mw = 216.0_f32;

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

        let bubble_bg = p.surface_container_high;

        let area_resp = egui::Area::new(egui::Id::new("app_icon_ctx_menu_v7"))
            .order(Order::Foreground)
            .fixed_pos(clamped)
            .show(ctx, |ui| {
                ui.multiply_opacity(ease.max(0.08));
                let frame_resp = Frame::new()
                    .fill(bubble_bg)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(theme::shape::MEDIUM))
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
                                    CornerRadius::same(theme::shape::SMALL),
                                    p.surface_container_highest,
                                );
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let ic_col = if *active_tint { p.primary } else { p.on_surface };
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
                                FontId::proportional(theme::typescale::BODY_MEDIUM),
                                p.on_surface,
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

    // 2. File Manager Entry Context Menu
    if let Some((pos, entry)) = app.file_context_menu.clone() {
        let is_apk = !entry.is_dir && entry.name.to_ascii_lowercase().ends_with(".apk");
        let est_h = if is_apk { 248.0 } else { 206.0 };
        let clamped = smart_menu_pos(pos, mw + 16.0, est_h, screen, slide_y);
        let mut close = false;

        let area_resp = egui::Area::new(egui::Id::new("file_ctx_menu_v7"))
            .order(Order::Foreground)
            .fixed_pos(clamped)
            .show(ctx, |ui| {
                ui.multiply_opacity(ease.max(0.08));
                fluent_menu_frame(p).show(ui, |ui| {
                    ui.set_min_width(mw);
                    let short_n: String = if entry.name.chars().count() > 22 {
                        format!("{}…", entry.name.chars().take(21).collect::<String>())
                    } else {
                        entry.name.clone()
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(RichText::new(short_n).size(11.5).strong().color(p.text_muted));
                    });
                    fluent_menu_separator(ui, p, mw);

                    if is_apk {
                        if fluent_menu_item(
                            ui,
                            p,
                            mw,
                            Some(Icon::Package),
                            t(lang, "安装到手机 (APK)", "Install APK to phone"),
                            "Enter",
                            false,
                            true,
                        )
                        .clicked()
                        {
                            app.install_remote_apk(&entry);
                            close = true;
                        }
                        fluent_menu_separator(ui, p, mw);
                    }
                    if entry.is_dir {
                        if fluent_menu_item(
                            ui,
                            p,
                            mw,
                            Some(Icon::Folder),
                            t(lang, "打开文件夹", "Open folder"),
                            "",
                            false,
                            true,
                        )
                        .clicked()
                        {
                            app.load_remote_dir(&entry.full_path);
                            close = true;
                        }
                    } else if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::File),
                        t(lang, "打开 / 预览", "Open / Preview"),
                        "",
                        false,
                        true,
                    )
                    .clicked()
                    {
                        app.open_remote_file_in_os(&entry);
                        close = true;
                    }
                    if !entry.is_dir
                        && fluent_menu_item(
                            ui,
                            p,
                            mw,
                            Some(Icon::Download),
                            t(lang, "下载到电脑", "Download to PC"),
                            "",
                            false,
                            true,
                        )
                        .clicked()
                    {
                        app.download_remote_file(&entry);
                        close = true;
                    }
                    if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::Edit),
                        t(lang, "重命名", "Rename"),
                        "F2",
                        false,
                        true,
                    )
                    .clicked()
                    {
                        app.fm_renaming = Some((entry.clone(), entry.name.clone()));
                        close = true;
                    }
                    fluent_menu_separator(ui, p, mw);
                    if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::Trash),
                        t(lang, "删除", "Delete"),
                        "Del",
                        true,
                        true,
                    )
                    .clicked()
                    {
                        app.delete_remote_entry(&entry);
                        close = true;
                    }
                });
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
    let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("rename_device_scrim"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(screen, CornerRadius::ZERO, p.scrim);
            if resp.clicked() {
                cancel = true;
            }
        });

    egui::Window::new("rename_device_dialog")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(p.surface_container_high)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(theme::shape::EXTRA_LARGE))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::same(24)),
        )
        .fixed_size(Vec2::new(340.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(t(lang, "重命名设备", "Rename Device"))
                    .size(theme::typescale::HEADLINE_SMALL)
                    .strong()
                    .color(p.on_surface),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(t(lang, "自定义显示名称", "Custom display name"))
                    .size(theme::typescale::BODY_MEDIUM)
                    .color(p.text_secondary),
            );
            ui.add_space(8.0);
            let te = ui.add(
                egui::TextEdit::singleline(&mut app.alias_draft)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(12, 10)),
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
            ui.painter().rect_filled(screen, CornerRadius::ZERO, p.scrim);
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
                .fill(p.surface_container_high)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(theme::shape::EXTRA_LARGE))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::same(24)),
        )
        .fixed_size(Vec2::new(340.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(t(lang, "关闭 Scrcpy Desk", "Close Scrcpy Desk"))
                    .size(theme::typescale::HEADLINE_SMALL)
                    .strong()
                    .color(p.on_surface),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new(t(
                    lang,
                    "关闭窗口时希望如何处理？最小化到托盘后，左键托盘图标即可快速打开投屏。",
                    "How would you like to close the window? When minimized to tray, left-clicking the tray icon launches mirroring directly.",
                ))
                .size(theme::typescale::BODY_MEDIUM)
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
                    .fill(p.inverse_surface)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(theme::shape::EXTRA_SMALL))
                    .shadow(p.toast_shadow)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.horizontal(|ui| {
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 4.0, accent);
                            ui.label(
                                RichText::new(&toast.message)
                                    .size(theme::typescale::BODY_MEDIUM)
                                    .color(p.inverse_on_surface),
                            );
                            if let Some(dir) = &toast.open_folder {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(t(lang, "打开", "Open"))
                                                .size(theme::typescale::LABEL_LARGE)
                                                .color(p.inverse_primary),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    open_folder_req = Some(dir.clone());
                                }
                            }
                            if let Some(vd) = &toast.launch_vd_app {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(t(lang, "虚拟屏打开", "Open in VD"))
                                                .size(theme::typescale::LABEL_LARGE)
                                                .color(p.inverse_primary),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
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
