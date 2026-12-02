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
    Sense, Shape, Stroke, StrokeKind, Vec2, ViewportBuilder, ViewportId,
};

use crate::adb::DeviceState;
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp, ThemeRevealState};
use crate::config::{CloseAction, LaunchMode};
use crate::i18n::t;
use crate::paths;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    fluent_menu_frame, fluent_menu_item, fluent_menu_separator, studio_button, ButtonVariant,
};

pub fn render_root(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    // 1. Standalone Pop-Out Settings Window (Native OS Window)
    if app.settings_window_open {
        let lang = app.config.language;
        let win_title = t(lang, "参数设置 - Scrcpy Desk", "Settings - Scrcpy Desk");
        let vp_id = ViewportId::from_hash_of("scrcpy_desk_settings_window");
        let builder = ViewportBuilder::default()
            .with_title(win_title)
            .with_inner_size([760.0, 620.0])
            .with_min_inner_size([620.0, 480.0]);
        ctx.show_viewport_immediate(vp_id, builder, |sctx, _class| {
            let sp = theme::apply_theme(sctx, app.config.theme);
            if sctx.input(|i| i.viewport().close_requested()) {
                app.settings_window_open = false;
                return;
            }
            preferences::render_settings_window(app, sctx, &sp);
        });
    }

    // 2. Full-bleed Portrait Canvas (Smooth GPU Gradient + Proportional Live Screenshot)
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

    // 3. Active Sheet Overlay
    match app.active_tab {
        ActiveTab::Deck => deck::render_immersive_deck(app, ctx, p),
        ActiveTab::Files => files::render_files_sheet(app, ctx, p),
        ActiveTab::Wireless => wireless::render_wireless_sheet(app, ctx, p),
    }

    // 4. Device Dropdown Popover
    if app.device_dropdown_open {
        render_device_dropdown(app, ctx, p);
    }

    // 5. Redesigned Animated Right-Click Context Menus (with 160ms self-dismiss guard + smart flip)
    render_context_menus(app, ctx, p);

    // 6. Modals
    if app.editing_alias_serial.is_some() {
        render_alias_modal(app, ctx, p);
    }
    if app.managing_favorites {
        deck::render_manage_favorites_modal(app, ctx, p);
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

/// Renders a band-free GPU vertex-color gradient backdrop + proportional live screenshot.
/// Landscape screenshots (`width > height`) are rendered Aspect-Fit centered (never stretched or clipped!).
fn draw_immersive_background(app: &ScrcpyDeskApp, ui: &egui::Ui, rect: Rect, p: &Palette) {
    let painter = ui.painter();

    // C1: Smooth GPU vertex-interpolated gradient Mesh (ZERO horizontal banding!)
    let top_c = if p.is_dark {
        Color32::from_rgb(0x3B, 0x4F, 0x7A)
    } else {
        Color32::from_rgb(0x47, 0x5E, 0x8F)
    };
    let mid_c = Color32::from_rgb(0x6C, 0x5B, 0x8F);
    let bot_c = Color32::from_rgb(0xC9, 0x8A, 0x7A);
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

    let preview_tex = app
        .selected_serial
        .as_ref()
        .and_then(|s| app.preview_textures.get(s));

    if let Some(tex) = preview_tex {
        let ts = tex.size_vec2();
        if ts.x > 1.0 && ts.y > 1.0 {
            if ts.x > ts.y {
                // A1: Landscape phone screenshot -> strict Aspect-Fit centered in upper visible stage!
                let stage = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, rect.top() + 62.0),
                    Pos2::new(rect.right() - 14.0, (rect.bottom() - 256.0).max(rect.top() + 200.0)),
                );
                let scale = (stage.width() / ts.x).min(stage.height() / ts.y);
                let draw_size = Vec2::new(ts.x * scale, ts.y * scale);
                let draw_rect = Rect::from_center_size(stage.center(), draw_size);
                painter.rect(
                    draw_rect.expand(2.0),
                    CornerRadius::same(14),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 90),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
                    StrokeKind::Outside,
                );
                painter.image(
                    tex.id(),
                    draw_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                // Portrait phone screenshot -> proportional cover without stretching
                let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
                let draw_w = ts.x * scale;
                let draw_h = ts.y * scale;
                let uv_w = (rect.width() / draw_w).clamp(0.0, 1.0);
                let uv_h = (rect.height() / draw_h).clamp(0.0, 1.0);
                let uv = Rect::from_min_max(
                    Pos2::new((1.0 - uv_w) * 0.5, (1.0 - uv_h) * 0.5),
                    Pos2::new(1.0 - (1.0 - uv_w) * 0.5, 1.0 - (1.0 - uv_h) * 0.5),
                );
                painter.image(tex.id(), rect, uv, Color32::WHITE);
            }
        }
    } else {
        // Subtle live clock & date centered in upper wallpaper area
        let now = chrono::Local::now();
        let time_str = now.format("%H:%M").to_string();
        let date_str = if app.config.language.is_en() {
            now.format("%b %d · %A").to_string()
        } else {
            now.format("%m月%d日").to_string()
        };
        painter.text(
            Pos2::new(rect.center().x, rect.top() + 148.0),
            Align2::CENTER_CENTER,
            &time_str,
            FontId::proportional(58.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 238),
        );
        painter.text(
            Pos2::new(rect.center().x, rect.top() + 198.0),
            Align2::CENTER_CENTER,
            &date_str,
            FontId::proportional(15.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 200),
        );
    }

    // Smooth GPU top scrim so glass header buttons stay legible over bright screenshots
    let mut scrim = Mesh::default();
    let scrim_bot = rect.top() + 92.0;
    let sc_top = Color32::from_rgba_unmultiplied(10, 12, 18, 105);
    let sc_bot = Color32::from_rgba_unmultiplied(10, 12, 18, 0);
    scrim.colored_vertex(rect.left_top(), sc_top);
    scrim.colored_vertex(rect.right_top(), sc_top);
    scrim.colored_vertex(Pos2::new(rect.left(), scrim_bot), sc_bot);
    scrim.colored_vertex(Pos2::new(rect.right(), scrim_bot), sc_bot);
    scrim.add_triangle(0, 1, 2);
    scrim.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(scrim));
}

/// Top floating glass bar:
/// Left = Device Switcher Pill (with crisp vector ChevronDown — ZERO tofu □!)
/// Right = [Day/Night Toggle] then [iOS Battery Pill] (no CN/EN button — language moved to Settings!)
fn render_top_glass_bar(app: &mut ScrcpyDeskApp, ui: &mut egui::Ui, full: Rect, p: &Palette) {
    let lang = app.config.language;
    let bar_rect = Rect::from_min_max(
        Pos2::new(full.left() + 14.0, full.top() + 12.0),
        Pos2::new(full.right() - 14.0, full.top() + 48.0),
    );

    let glass_bg = Color32::from_rgba_unmultiplied(18, 20, 24, 155);
    let glass_hover = Color32::from_rgba_unmultiplied(32, 36, 44, 185);
    let glass_border = Color32::from_rgba_unmultiplied(255, 255, 255, 42);

    let mut trigger_theme: Option<Pos2> = None;
    let mut toggle_dev_menu = false;

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;

            // Left: Device Selector Pill (vector ChevronDown — zero tofu!)
            let selected = app.selected_device().cloned();
            let (dev_label, dot_color) = match &selected {
                Some(dev) => {
                    let name = app.device_display_name(dev);
                    let short: String = if name.chars().count() > 16 {
                        format!("{}…", name.chars().take(15).collect::<String>())
                    } else {
                        name
                    };
                    let dot = if app.is_device_mirroring(&dev.serial) {
                        Color32::from_rgb(0x8A, 0xB4, 0xF8)
                    } else {
                        match dev.state {
                            DeviceState::Online => Color32::from_rgb(0x81, 0xC9, 0x95),
                            DeviceState::Unauthorized => Color32::from_rgb(0xFD, 0xD6, 0x63),
                            _ => Color32::from_rgb(0xF2, 0x8B, 0x82),
                        }
                    };
                    (short, dot)
                }
                None => (
                    t(lang, "未连接设备", "No Device").to_string(),
                    Color32::from_rgb(0x9E, 0xA4, 0xB0),
                ),
            };

            let galley = ui.painter().layout_no_wrap(
                dev_label.clone(),
                FontId::proportional(12.5),
                Color32::WHITE,
            );
            let pill_w = (galley.size().x + 48.0).clamp(112.0, (bar_rect.width() - 120.0).max(112.0));
            let (pr, presp) = ui.allocate_exact_size(Vec2::new(pill_w, 34.0), Sense::click());
            let pbg = if presp.hovered() || app.device_dropdown_open {
                glass_hover
            } else {
                glass_bg
            };
            ui.painter().rect(
                pr,
                CornerRadius::same(17),
                pbg,
                Stroke::new(1.0_f32, glass_border),
                StrokeKind::Inside,
            );
            ui.painter()
                .circle_filled(Pos2::new(pr.left() + 14.0, pr.center().y), 4.0, dot_color);
            ui.painter().text(
                Pos2::new(pr.left() + 24.0, pr.center().y),
                Align2::LEFT_CENTER,
                &dev_label,
                FontId::proportional(12.5),
                Color32::WHITE,
            );
            draw_icon(
                ui.painter(),
                Rect::from_center_size(Pos2::new(pr.right() - 14.0, pr.center().y), Vec2::splat(13.0)),
                Icon::ChevronDown,
                Color32::from_rgba_unmultiplied(255, 255, 255, 200),
            );
            if presp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if presp.clicked() {
                toggle_dev_menu = true;
            }

            // Right side (right_to_left): Battery on FAR RIGHT, Day/Night to its LEFT!
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 7.0;

                // 1. Apple iOS-style Battery Pill (far right)
                if let Some(dev) = &selected {
                    if let Some(lvl) = dev.battery_level {
                        let (br, bresp) = ui.allocate_exact_size(Vec2::new(56.0, 34.0), Sense::hover());
                        ui.painter().rect(
                            br,
                            CornerRadius::same(10),
                            glass_bg,
                            Stroke::new(1.0_f32, glass_border),
                            StrokeKind::Inside,
                        );
                        draw_ios_battery(ui.painter(), br.center(), lvl, dev.is_charging);
                        let tip = if dev.is_charging {
                            format!(
                                "{} · {}% ({})",
                                app.device_display_name(dev),
                                lvl,
                                t(lang, "充电中", "Charging")
                            )
                        } else {
                            format!("{} · {}%", app.device_display_name(dev), lvl)
                        };
                        bresp.on_hover_text(tip);
                    }
                }

                // 2. Day/Night Theme Toggle (left of Battery)
                let (tr, tresp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                ui.painter().rect(
                    tr,
                    CornerRadius::same(10),
                    if tresp.hovered() { glass_hover } else { glass_bg },
                    Stroke::new(1.0_f32, glass_border),
                    StrokeKind::Inside,
                );
                let theme_icon = if p.is_dark { Icon::Moon } else { Icon::Sun };
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(tr.center(), Vec2::splat(16.5)),
                    theme_icon,
                    Color32::WHITE,
                );
                if tresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if tresp
                    .on_hover_text(t(lang, "切换日/夜主题", "Toggle Light/Dark theme"))
                    .clicked()
                {
                    trigger_theme = Some(tr.center());
                }
            });
        });
    });

    if let Some(pos) = trigger_theme {
        app.trigger_theme_toggle(pos);
    }
    if toggle_dev_menu {
        app.device_dropdown_open = !app.device_dropdown_open;
    }
}

/// Apple iOS-style horizontal battery pill with crisp shadowed percentage text inside (C3).
fn draw_ios_battery(painter: &egui::Painter, center: Pos2, level: u8, charging: bool) {
    let body = Rect::from_center_size(Pos2::new(center.x - 1.5, center.y), Vec2::new(36.0, 17.0));
    let outline = Color32::from_rgba_unmultiplied(255, 255, 255, 220);
    painter.rect_stroke(body, CornerRadius::same(5), Stroke::new(1.4_f32, outline), StrokeKind::Inside);

    let cap = Rect::from_min_size(
        Pos2::new(body.right() + 1.5, center.y - 3.0),
        Vec2::new(2.5, 6.0),
    );
    painter.rect_filled(cap, CornerRadius::same(1), outline);

    let fill_color = if charging {
        Color32::from_rgb(0x4A, 0xDE, 0x80)
    } else if level <= 20 {
        Color32::from_rgb(0xF8, 0x71, 0x71)
    } else if level <= 35 {
        Color32::from_rgb(0xFD, 0xD6, 0x63)
    } else {
        Color32::from_rgb(0x6C, 0xD4, 0x9B)
    };
    let inner_max_w = (body.width() - 4.0).max(1.0);
    let fill_w = (inner_max_w * (level.min(100) as f32 / 100.0)).max(2.0);
    let fill_rect = Rect::from_min_size(
        Pos2::new(body.left() + 2.0, body.top() + 2.0),
        Vec2::new(fill_w, body.height() - 4.0),
    );
    painter.rect_filled(fill_rect, CornerRadius::same(3), fill_color);

    let label = format!("{}", level);
    let text_pos = if charging {
        draw_icon(
            painter,
            Rect::from_center_size(Pos2::new(body.left() + 8.5, body.center().y), Vec2::splat(9.5)),
            Icon::Bolt,
            Color32::WHITE,
        );
        Pos2::new(body.center().x + 4.0, body.center().y)
    } else {
        body.center()
    };

    // Subtle dark drop shadow behind digits for 100% legibility on light yellow/green fill
    painter.text(
        text_pos + Vec2::new(0.0, 0.8),
        Align2::CENTER_CENTER,
        &label,
        FontId::proportional(10.0),
        Color32::from_rgba_unmultiplied(0, 0, 0, 175),
    );
    painter.text(
        text_pos,
        Align2::CENTER_CENTER,
        &label,
        FontId::proportional(10.0),
        Color32::WHITE,
    );
}

fn draw_drop_overlay(app: &ScrcpyDeskApp, ui: &egui::Ui, full: Rect, p: &Palette) {
    let lang = app.config.language;
    let overlay = full.shrink(14.0);
    ui.painter().rect_filled(
        full,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(12, 14, 18, 195),
    );
    ui.painter().rect(
        overlay,
        CornerRadius::same(22),
        p.accent_soft,
        Stroke::new(2.0_f32, p.accent),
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
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(overlay.center().x, overlay.center().y + 16.0),
        Align2::CENTER_CENTER,
        t(lang, ".apk 文件将自动安装到手机", ".apk files will auto-install to device"),
        FontId::proportional(12.5),
        p.success,
    );
}

fn render_device_dropdown(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let mut close = false;
    let mut select_serial: Option<String> = None;
    let mut rename_serial: Option<(String, String)> = None;
    let mut remove_serial: Option<String> = None;
    let mut open_wireless = false;
    let mut do_refresh = false;
    let mw = 248.0_f32;

    let area_resp = egui::Area::new(egui::Id::new("device_switcher_dropdown"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(14.0, 54.0))
        .show(ctx, |ui| {
            fluent_menu_frame(p).show(ui, |ui| {
                ui.set_min_width(mw);
                ui.set_max_width(276.0);

                let devices = app.devices.clone();
                if devices.is_empty() {
                    ui.label(
                        RichText::new(t(lang, "暂无已连接设备", "No connected devices"))
                            .size(12.0)
                            .color(p.text_muted),
                    );
                } else {
                    for dev in &devices {
                        let name = app.device_display_name(dev);
                        let is_sel = app.selected_serial.as_deref() == Some(dev.serial.as_str());
                        let hint = if is_sel { "当前" } else { dev.connection.label() };
                        if fluent_menu_item(ui, p, mw, Some(Icon::Smartphone), &name, hint, false, true)
                            .clicked()
                        {
                            select_serial = Some(dev.serial.clone());
                            close = true;
                        }
                    }
                }

                fluent_menu_separator(ui, p, mw);

                if let Some(dev) = app.selected_device().cloned() {
                    let cur_name = app.device_display_name(&dev);
                    if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::Edit),
                        t(lang, "重命名当前设备", "Rename device"),
                        "",
                        false,
                        true,
                    )
                    .clicked()
                    {
                        rename_serial = Some((dev.serial.clone(), cur_name));
                        close = true;
                    }
                    if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::Unplug),
                        t(lang, "断开当前设备", "Disconnect device"),
                        "",
                        true,
                        true,
                    )
                    .clicked()
                    {
                        remove_serial = Some(dev.serial.clone());
                        close = true;
                    }
                    fluent_menu_separator(ui, p, mw);
                }

                if fluent_menu_item(
                    ui,
                    p,
                    mw,
                    Some(Icon::Plus),
                    t(lang, "添加无线设备 / 扫码连接", "Add wireless / QR pair"),
                    "",
                    false,
                    true,
                )
                .clicked()
                {
                    open_wireless = true;
                    close = true;
                }
                if fluent_menu_item(
                    ui,
                    p,
                    mw,
                    Some(Icon::Refresh),
                    t(lang, "立即刷新设备", "Refresh devices"),
                    "",
                    false,
                    true,
                )
                .clicked()
                {
                    do_refresh = true;
                    close = true;
                }
            });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    } else if ctx.input(|i| i.pointer.primary_clicked() || i.pointer.secondary_clicked()) {
        if let Some(pos) = ctx.pointer_interact_pos() {
            let top_pill = Rect::from_min_max(Pos2::new(10.0, 8.0), Pos2::new(260.0, 52.0));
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
        let clamped = smart_menu_pos(pos, mw + 16.0, 198.0, screen, slide_y);
        let mut close = false;
        let is_pinned = app
            .config
            .pinned_tray_apps
            .iter()
            .any(|a| a.package == app_info.package);
        let has_custom = app.config.app_overrides.contains_key(&app_info.package);

        let area_resp = egui::Area::new(egui::Id::new("app_icon_ctx_menu_v7"))
            .order(Order::Foreground)
            .fixed_pos(clamped)
            .show(ctx, |ui| {
                ui.multiply_opacity(ease.max(0.08));
                fluent_menu_frame(p).show(ui, |ui| {
                    ui.set_min_width(mw);
                    // Clean menu header with app name
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(&app_info.name)
                                .size(11.5)
                                .strong()
                                .color(p.text_muted),
                        );
                    });
                    fluent_menu_separator(ui, p, mw);

                    if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::Monitor),
                        t(lang, "虚拟显示器打开", "Open in Virtual Display"),
                        "",
                        false,
                        true,
                    )
                    .clicked()
                    {
                        app.start_app_session(
                            &serial,
                            LaunchMode::VirtualDisplay,
                            Some((&app_info.package, &app_info.name)),
                            false,
                        );
                        close = true;
                    }
                    if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::Sliders),
                        t(lang, "自定义画面参数", "Customize display params"),
                        if has_custom { "已自定" } else { "" },
                        false,
                        true,
                    )
                    .clicked()
                    {
                        let existing = app
                            .config
                            .app_overrides
                            .get(&app_info.package)
                            .cloned()
                            .unwrap_or_default();
                        app.editing_app_override =
                            Some((app_info.package.clone(), app_info.name.clone(), existing));
                        close = true;
                    }
                    if fluent_menu_item(
                        ui,
                        p,
                        mw,
                        Some(Icon::Upload),
                        t(lang, "创建桌面快捷方式", "Create desktop shortcut"),
                        "",
                        false,
                        true,
                    )
                    .clicked()
                    {
                        app.create_app_desktop_shortcut(&serial, &app_info);
                        close = true;
                    }
                    fluent_menu_separator(ui, p, mw);
                    let pin_label = if is_pinned {
                        t(lang, "移出常用应用", "Unpin from favorites")
                    } else {
                        t(lang, "添加到常用应用", "Pin to favorites")
                    };
                    if fluent_menu_item(ui, p, mw, Some(Icon::Bookmark), pin_label, "", false, true)
                        .clicked()
                    {
                        let added = app
                            .config
                            .toggle_pinned_tray_app(&app_info.package, &app_info.name);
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
    let mut open = true;
    let mut save = false;
    let mut clear = false;

    egui::Window::new(t(lang, "重命名设备", "Rename Device"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(340.0, 150.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(t(lang, "自定义显示名称：", "Custom display name:"))
                    .size(12.5)
                    .color(p.text_secondary),
            );
            ui.add_space(6.0);
            let te = ui.add(
                egui::TextEdit::singleline(&mut app.alias_draft).desired_width(f32::INFINITY),
            );
            if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                save = true;
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if studio_button(ui, p, t(lang, "恢复默认", "Reset"), None, ButtonVariant::Subtle, true)
                    .clicked()
                {
                    clear = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
    } else if !open {
        app.editing_alias_serial = None;
    }
}

fn render_close_choice_dialog(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let mut open = true;
    let mut do_tray = false;
    let mut do_quit = false;

    egui::Window::new(t(lang, "关闭 Scrcpy Desk", "Close Scrcpy Desk"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(350.0, 170.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(t(
                    lang,
                    "关闭窗口时希望如何处理？最小化到托盘后，左键托盘可直接投屏。",
                    "How should closing behave? When minimized to tray, left-click opens mirror directly.",
                ))
                .size(12.5)
                .color(p.text_secondary),
            );
            ui.add_space(10.0);
            ui.checkbox(
                &mut app.close_remember_choice,
                RichText::new(t(lang, "记住我的选择", "Remember my choice"))
                    .size(12.0)
                    .color(p.text_secondary),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if studio_button(
                    ui,
                    p,
                    t(lang, "最小化到托盘", "Minimize to tray"),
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
                    ButtonVariant::Danger,
                    true,
                )
                .clicked()
                {
                    do_quit = true;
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
    } else if !open {
        app.show_close_dialog = false;
    }
}

fn render_toasts(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if app.toasts.is_empty() {
        return;
    }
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
                                if ui.small_button("打开").clicked() {
                                    open_folder_req = Some(dir.clone());
                                }
                            }
                            if let Some(vd) = &toast.launch_vd_app {
                                if ui.small_button("虚拟屏打开").clicked() {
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
