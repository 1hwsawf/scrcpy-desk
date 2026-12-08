use std::f32::consts::TAU;

use chrono::{Datelike, Local, Timelike};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::adb::{ConnectionKind, DeviceState};
use crate::app::ScrcpyDeskApp;
use crate::i18n::t;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::liquid_glass::{draw_glass_surface, GlassStyle};
use crate::ui::theme::Palette;
use crate::ui::wireless::paint_qr_code;

/// Renders the pure-Rust iOS 26 Liquid Glass Lock Screen with:
/// - Real-time giant clock + date + animated lock status
/// - Device switcher & inline "+ 添加设备" (QR / IP / Pairing Code / USB refresh) right on the Lock Screen
/// - Strict connection-gated unlock: only unlocks when >= 1 online device is connected!
pub fn render_lockscreen(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lock_anim = app.lock_anim.clamp(0.0, 1.0);
    if !app.is_locked && lock_anim >= 0.998 {
        return;
    }

    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let is_dark = p.is_dark;
    let reduce_tx = app.config.reduce_transparency;

    let has_online = app.has_online_device();
    let selected_online = app
        .selected_device()
        .filter(|d| d.state == DeviceState::Online)
        .or_else(|| app.devices.iter().find(|d| d.state == DeviceState::Online))
        .cloned();

    // Spring-damped upward slide out when unlocking (0.0 = fully visible, 1.0 = slid above screen)
    let drag_lift = if app.is_locked {
        (-app.lock_drag_y).clamp(0.0, 180.0)
    } else {
        0.0
    };
    let slide_y = -lock_anim * (screen.height() * 0.92) - drag_lift;
    let opacity = ((1.0 - lock_anim * 1.15) * (1.0 - drag_lift / 320.0)).clamp(0.0, 1.0);

    // Damped horizontal shake offset when user tries to unlock with 0 connected devices
    let shake_x = app
        .lock_shake_at
        .map(|st| {
            let e = st.elapsed().as_secs_f32();
            if e < 0.42 {
                (e * 38.0).sin() * 11.0 * (1.0 - e / 0.42)
            } else {
                0.0
            }
        })
        .unwrap_or(0.0);

    let mut trigger_unlock = false;
    let mut select_serial_req: Option<String> = None;
    let mut refresh_req = false;
    let mut toggle_add_panel = false;
    let mut connect_target: Option<(String, String)> = None;
    let mut pair_target: Option<(String, String)> = None;
    let mut regen_qr_req = false;
    let mut toggle_theme_req = false;

    egui::Area::new(egui::Id::new("ios26_lockscreen_layer"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(screen.left(), screen.top() + slide_y))
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(opacity);
            ui.set_min_size(screen.size());
            ui.set_max_size(screen.size());

            // Subtle frosted veil on Lock Screen to guarantee crisp white typography contrast
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(screen.left(), screen.top() + slide_y), screen.size()),
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(6, 10, 22, if is_dark { 58 } else { 26 }),
            );

            let top_pad = 12.0;
            let side_pad = 16.0;
            let content_w = (screen.width() - side_pad * 2.0).max(260.0);

            // 1. Unified iOS 26 Status Bar + Dynamic Island
            let sb_rect = Rect::from_min_size(
                Pos2::new(screen.left() + side_pad, screen.top() + slide_y + top_pad),
                Vec2::new(content_w, 30.0),
            );
            render_lock_status_bar(
                ui,
                sb_rect,
                selected_online.as_ref().map(|d| app.device_display_name(d)),
                selected_online.as_ref().and_then(|d| d.battery_level),
                has_online,
                is_dark,
                lang,
                &mut toggle_theme_req,
            );

            // 2. Hero Clock + Animated Lock Padlock
            let now = Local::now();
            let time_str = format!("{:02}:{:02}", now.hour(), now.minute());
            let weekday_zh = match now.weekday() {
                chrono::Weekday::Mon => "星期一",
                chrono::Weekday::Tue => "星期二",
                chrono::Weekday::Wed => "星期三",
                chrono::Weekday::Thu => "星期四",
                chrono::Weekday::Fri => "星期五",
                chrono::Weekday::Sat => "星期六",
                chrono::Weekday::Sun => "星期日",
            };
            let date_str = if lang.is_en() {
                now.format("%A, %B %e").to_string()
            } else {
                format!("{}月{}日 {}", now.month(), now.day(), weekday_zh)
            };

            let clock_top = sb_rect.bottom() + 14.0;
            let center_x = screen.center().x + shake_x;

            // Padlock badge
            let lock_ic_rect = Rect::from_center_size(
                Pos2::new(center_x, clock_top + 10.0),
                Vec2::splat(20.0),
            );
            let lock_col = if has_online {
                Color32::from_rgb(0x6E, 0xF2, 0x9C)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 220)
            };
            draw_icon(
                ui.painter(),
                lock_ic_rect,
                if has_online { Icon::Unlock } else { Icon::Lock },
                lock_col,
            );

            // Date line
            ui.painter().text(
                Pos2::new(center_x, clock_top + 32.0),
                Align2::CENTER_CENTER,
                &date_str,
                FontId::proportional(13.5),
                Color32::from_rgba_unmultiplied(255, 255, 255, 224),
            );

            // Giant iOS 26 Clock with subtle liquid depth shadow
            let clock_pos = Pos2::new(center_x, clock_top + 76.0);
            ui.painter().text(
                clock_pos + Vec2::new(0.0, 2.0),
                Align2::CENTER_CENTER,
                &time_str,
                FontId::proportional(60.0),
                Color32::from_rgba_unmultiplied(0, 0, 0, 52),
            );
            ui.painter().text(
                clock_pos,
                Align2::CENTER_CENTER,
                &time_str,
                FontId::proportional(60.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 245),
            );

            // 3. Center Frosted Liquid Glass Device Switcher & Add Device Hub
            let bottom_bar_h = 84.0;
            let hub_top = clock_top + 122.0;
            let hub_bottom = (screen.bottom() + slide_y - bottom_bar_h).max(hub_top + 160.0);
            let hub_rect = Rect::from_min_max(
                Pos2::new(screen.left() + side_pad, hub_top),
                Pos2::new(screen.right() - side_pad, hub_bottom),
            );

            draw_glass_surface(
                ui.painter(),
                screen,
                hub_rect,
                24.0,
                &app.liquid_glass,
                is_dark,
                reduce_tx,
                GlassStyle::CardStrong,
            );

            let hub_inner = hub_rect.shrink2(Vec2::new(14.0, 12.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hub_inner), |ui| {
                ui.set_clip_rect(hub_inner);

                // Hub Header: Title + Refresh + "+ 添加设备"
                ui.horizontal(|ui| {
                    let online_cnt = app
                        .devices
                        .iter()
                        .filter(|d| d.state == DeviceState::Online)
                        .count();
                    let header_title = if app.lock_add_device_open {
                        t(lang, "添加 / 配对设备", "Add / Pair Device").to_string()
                    } else if lang.is_en() {
                        format!("Devices ({online_cnt} online)")
                    } else {
                        format!("设备连接 ({online_cnt} 台在线)")
                    };
                    ui.label(
                        RichText::new(header_title)
                            .size(13.5)
                            .strong()
                            .color(Color32::WHITE),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // "+ 添加设备" / "返回列表" toggle button
                        let add_lbl = if app.lock_add_device_open {
                            t(lang, "设备列表", "Devices")
                        } else {
                            t(lang, "+ 添加设备", "+ Add")
                        };
                        let add_bg = if app.lock_add_device_open {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 42)
                        } else {
                            Color32::from_rgba_unmultiplied(10, 132, 255, 215)
                        };
                        if glass_chip_btn(ui, add_lbl, None, add_bg, Color32::WHITE) {
                            toggle_add_panel = true;
                        }
                        ui.add_space(6.0);
                        // Refresh button
                        let ref_lbl = if app.is_refreshing {
                            t(lang, "扫描中", "Scan…")
                        } else {
                            t(lang, "刷新", "Refresh")
                        };
                        if glass_chip_btn(
                            ui,
                            ref_lbl,
                            Some(Icon::Refresh),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                            Color32::WHITE,
                        ) {
                            refresh_req = true;
                        }
                    });
                });

                ui.add_space(8.0);
                // Hairline divider
                let sep_r = ui.available_rect_before_wrap();
                ui.painter().line_segment(
                    [
                        Pos2::new(sep_r.left(), sep_r.top()),
                        Pos2::new(sep_r.right(), sep_r.top()),
                    ],
                    Stroke::new(0.6_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                );
                ui.add_space(8.0);

                if app.lock_add_device_open {
                    render_lock_add_device_panel(
                        app,
                        ui,
                        lang,
                        &mut connect_target,
                        &mut pair_target,
                        &mut regen_qr_req,
                    );
                } else {
                    render_lock_device_list(
                        app,
                        ui,
                        lang,
                        &mut select_serial_req,
                        &mut toggle_add_panel,
                        &mut refresh_req,
                    );
                }
            });

            // 4. Bottom Connection-Gated Unlock Pill + Swipe-Up Zone + Home Indicator
            let unlock_zone = Rect::from_min_max(
                Pos2::new(screen.left() + side_pad, hub_bottom + 12.0),
                Pos2::new(screen.right() - side_pad, screen.bottom() + slide_y - 8.0),
            );
            let pill_rect = Rect::from_min_size(
                Pos2::new(unlock_zone.left() + shake_x, unlock_zone.top()),
                Vec2::new(unlock_zone.width(), 46.0),
            );

            let unlock_resp = ui.interact(
                unlock_zone,
                egui::Id::new("ios26_lock_unlock_gesture"),
                Sense::click_and_drag(),
            );

            if unlock_resp.hovered() {
                ctx.set_cursor_icon(if has_online {
                    egui::CursorIcon::PointingHand
                } else {
                    egui::CursorIcon::NotAllowed
                });
            }

            if unlock_resp.dragged() {
                let dy = unlock_resp.drag_delta().y;
                if has_online {
                    app.lock_drag_y = (app.lock_drag_y + dy).clamp(-180.0, 0.0);
                } else if dy < -6.0 {
                    // Attempting to swipe up without any online device triggers shake!
                    if app
                        .lock_shake_at
                        .is_none_or(|st| st.elapsed().as_millis() > 450)
                    {
                        trigger_unlock = true;
                    }
                }
            }
            if unlock_resp.drag_stopped() {
                if has_online && app.lock_drag_y < -48.0 {
                    trigger_unlock = true;
                }
                app.lock_drag_y = 0.0;
            }
            if unlock_resp.clicked() {
                trigger_unlock = true;
            }

            // Draw Unlock Pill
            draw_glass_surface(
                ui.painter(),
                screen,
                pill_rect,
                23.0,
                &app.liquid_glass,
                is_dark,
                reduce_tx,
                if has_online {
                    GlassStyle::ActivePill
                } else {
                    GlassStyle::Pill
                },
            );

            if has_online {
                // Subtle pulsing green/blue halo rim when ready to unlock
                let pulse = ((ctx.input(|i| i.time) as f32 * 2.4).sin() * 0.5 + 0.5) * 0.45 + 0.55;
                ui.painter().rect_stroke(
                    pill_rect,
                    CornerRadius::same(23),
                    Stroke::new(
                        1.1_f32,
                        Color32::from_rgba_unmultiplied(
                            110,
                            242,
                            156,
                            (pulse * 175.0).round() as u8,
                        ),
                    ),
                    StrokeKind::Inside,
                );
                let dev_name = selected_online
                    .as_ref()
                    .map(|d| app.device_display_name(d))
                    .unwrap_or_else(|| "Android".to_string());
                let unlock_txt = if lang.is_en() {
                    format!("Click or swipe up to unlock · {dev_name}")
                } else {
                    format!("点击或上滑解锁 · {dev_name}")
                };
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(pill_rect.left() + 24.0, pill_rect.center().y),
                        Vec2::splat(16.0),
                    ),
                    Icon::Unlock,
                    Color32::from_rgb(0x6E, 0xF2, 0x9C),
                );
                ui.painter().text(
                    Pos2::new(pill_rect.center().x + 6.0, pill_rect.center().y),
                    Align2::CENTER_CENTER,
                    unlock_txt,
                    FontId::proportional(13.0),
                    Color32::WHITE,
                );
            } else {
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(pill_rect.left() + 24.0, pill_rect.center().y),
                        Vec2::splat(15.0),
                    ),
                    Icon::Lock,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 165),
                );
                ui.painter().text(
                    Pos2::new(pill_rect.center().x + 8.0, pill_rect.center().y),
                    Align2::CENTER_CENTER,
                    t(lang, "请先连接或添加设备后解锁", "Connect a device to unlock"),
                    FontId::proportional(12.5),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 185),
                );
            }

            // Home Indicator bar safely positioned inside bottom margin
            let hi_rect = Rect::from_center_size(
                Pos2::new(screen.center().x, screen.bottom() + slide_y - 12.0),
                Vec2::new(124.0, 4.5),
            );
            ui.painter().rect_filled(
                hi_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(255, 255, 255, if has_online { 215 } else { 110 }),
            );
        });

    // Apply deferred actions cleanly outside closure
    if toggle_theme_req {
        let next = if app.config.theme == crate::config::ThemeMode::Dark {
            crate::config::ThemeMode::Light
        } else {
            crate::config::ThemeMode::Dark
        };
        app.config.theme = next;
        let _ = app.config.save();
    }
    if refresh_req {
        app.refresh_devices();
    }
    if toggle_add_panel {
        app.lock_add_device_open = !app.lock_add_device_open;
        if app.lock_add_device_open && app.lock_add_tab == 0 && app.qr_pairing.is_none() {
            app.start_qr_pairing();
        } else if !app.lock_add_device_open {
            app.stop_qr_pairing();
        }
    }
    if regen_qr_req {
        app.start_qr_pairing();
    }
    if let Some((ip, port)) = connect_target {
        let addr = format!("{ip}:{port}");
        app.connect_wireless_address(&addr, &ip);
    }
    if let Some((addr, code)) = pair_target {
        app.pair_wireless_device(&addr, &code);
    }
    if let Some(serial) = select_serial_req {
        app.select_device_for_session(serial);
    }
    if trigger_unlock {
        app.try_unlock();
    }
}

#[allow(clippy::too_many_arguments)]
fn render_lock_status_bar(
    ui: &mut Ui,
    rect: Rect,
    device_label: Option<String>,
    battery_level: Option<u8>,
    has_online: bool,
    is_dark: bool,
    lang: crate::i18n::Language,
    toggle_theme_req: &mut bool,
) {
    let painter = ui.painter();
    let now = Local::now();
    painter.text(
        Pos2::new(rect.left() + 4.0, rect.center().y),
        Align2::LEFT_CENTER,
        format!("{:02}:{:02}", now.hour(), now.minute()),
        FontId::proportional(13.0),
        Color32::WHITE,
    );

    // Center Dynamic Island pill
    let island_w = 148.0_f32.min(rect.width() - 130.0).max(110.0);
    let island_rect = Rect::from_center_size(rect.center(), Vec2::new(island_w, 26.0));
    painter.rect_filled(island_rect, CornerRadius::same(13), Color32::from_rgb(10, 10, 14));
    painter.rect_stroke(
        island_rect,
        CornerRadius::same(13),
        Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)),
        StrokeKind::Inside,
    );

    let dot_col = if has_online {
        Color32::from_rgb(0x30, 0xD1, 0x58)
    } else {
        Color32::from_rgb(0xFF, 0x9F, 0x0A)
    };
    painter.circle_filled(
        Pos2::new(island_rect.left() + 13.0, island_rect.center().y),
        3.5,
        dot_col,
    );
    let pill_text = if let Some(lbl) = device_label {
        truncate_chars(&lbl, 11)
    } else {
        t(lang, "等待设备", "No Device").to_string()
    };
    painter.text(
        Pos2::new(island_rect.left() + 23.0, island_rect.center().y),
        Align2::LEFT_CENTER,
        pill_text,
        FontId::proportional(11.0),
        Color32::from_rgba_unmultiplied(255, 255, 255, 235),
    );

    // Right: battery_level pill + theme toggle
    let theme_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 13.0, rect.center().y),
        Vec2::splat(24.0),
    );
    let tresp = ui.interact(
        theme_rect,
        egui::Id::new("lock_sb_theme_toggle"),
        Sense::click(),
    );
    if tresp.hovered() {
        painter.circle_filled(
            theme_rect.center(),
            12.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 32),
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    draw_icon(
        painter,
        Rect::from_center_size(theme_rect.center(), Vec2::splat(13.5)),
        if is_dark { Icon::Sun } else { Icon::Moon },
        Color32::WHITE,
    );
    if tresp.clicked() {
        *toggle_theme_req = true;
    }

    if let Some(pct) = battery_level {
        let bat_rect = Rect::from_center_size(
            Pos2::new(theme_rect.left() - 22.0, rect.center().y),
            Vec2::new(30.0, 14.0),
        );
        draw_ios_battery_pill(painter, bat_rect, pct);
    }
}

pub fn draw_ios_battery_pill(painter: &egui::Painter, rect: Rect, pct: u8) {
    painter.rect(
        rect,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(255, 255, 255, 34),
        Stroke::new(0.85_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
        StrokeKind::Inside,
    );
    // Battery cap nub
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.right() + 1.0, rect.center().y - 2.5),
            Vec2::new(2.0, 5.0),
        ),
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(255, 255, 255, 150),
    );
    let fill_col = if pct <= 20 {
        Color32::from_rgb(0xFF, 0x45, 0x3A)
    } else if pct >= 80 {
        Color32::from_rgb(0x30, 0xD1, 0x58)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 210)
    };
    let inner = rect.shrink(1.5);
    let fw = (inner.width() * (pct.min(100) as f32 / 100.0)).max(2.0);
    painter.rect_filled(
        Rect::from_min_size(inner.min, Vec2::new(fw, inner.height())),
        CornerRadius::same(2),
        fill_col,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!("{pct}"),
        FontId::proportional(9.0),
        if pct >= 80 || pct <= 20 {
            Color32::WHITE
        } else {
            Color32::from_rgb(16, 18, 26)
        },
    );
}

fn render_lock_device_list(
    app: &ScrcpyDeskApp,
    ui: &mut Ui,
    lang: crate::i18n::Language,
    select_serial_req: &mut Option<String>,
    toggle_add_panel: &mut bool,
    refresh_req: &mut bool,
) {
    if app.devices.is_empty() {
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            let ic_box = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover()).0;
            ui.painter().circle_filled(
                ic_box.center(),
                22.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 26),
            );
            draw_icon(
                ui.painter(),
                Rect::from_center_size(ic_box.center(), Vec2::splat(22.0)),
                Icon::Smartphone,
                Color32::from_rgba_unmultiplied(255, 255, 255, 220),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new(t(lang, "暂未检测到已连接设备", "No Connected Devices Found"))
                    .size(14.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(t(
                    lang,
                    "连接 USB 数据线并允许调试，或点击下方添加无线设备",
                    "Plug in via USB with debugging enabled, or pair over Wi-Fi below",
                ))
                .size(11.5)
                .color(Color32::from_rgba_unmultiplied(255, 255, 255, 178)),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 216.0).max(0.0) * 0.5);
                if glass_chip_btn(
                    ui,
                    t(lang, "扫码 / Wi-Fi 添加", "Add Wireless"),
                    Some(Icon::QrCode),
                    Color32::from_rgba_unmultiplied(10, 132, 255, 225),
                    Color32::WHITE,
                ) {
                    *toggle_add_panel = true;
                }
                ui.add_space(8.0);
                if glass_chip_btn(
                    ui,
                    t(lang, "重新扫描", "Rescan"),
                    Some(Icon::Refresh),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                    Color32::WHITE,
                ) {
                    *refresh_req = true;
                }
            });
        });
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("lock_devices_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for dev in &app.devices {
                let is_sel = app.selected_serial.as_deref() == Some(dev.serial.as_str());
                let is_online = dev.state == DeviceState::Online;
                let row_w = ui.available_width();
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(row_w, 56.0), Sense::click());

                if resp.hovered() && is_online {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                let bg = if is_sel && is_online {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 52)
                } else if resp.hovered() {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 36)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                };
                let rim = if is_sel && is_online {
                    Color32::from_rgba_unmultiplied(110, 242, 156, 190)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 42)
                };

                ui.painter().rect(
                    rect,
                    CornerRadius::same(16),
                    bg,
                    Stroke::new(if is_sel { 1.2 } else { 0.7_f32 }, rim),
                    StrokeKind::Inside,
                );

                // Left connection badge
                let badge_c = Pos2::new(rect.left() + 26.0, rect.center().y);
                let badge_bg = match dev.state {
                    DeviceState::Online => Color32::from_rgba_unmultiplied(48, 209, 88, 52),
                    DeviceState::Unauthorized => Color32::from_rgba_unmultiplied(255, 159, 10, 56),
                    _ => Color32::from_rgba_unmultiplied(142, 142, 147, 46),
                };
                let badge_fg = match dev.state {
                    DeviceState::Online => Color32::from_rgb(0x6E, 0xF2, 0x9C),
                    DeviceState::Unauthorized => Color32::from_rgb(0xFF, 0xC0, 0x43),
                    _ => Color32::from_rgba_unmultiplied(255, 255, 255, 150),
                };
                ui.painter().circle_filled(badge_c, 16.0, badge_bg);
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(badge_c, Vec2::splat(16.0)),
                    if dev.connection == ConnectionKind::Wifi {
                        Icon::Wifi
                    } else {
                        Icon::Usb
                    },
                    badge_fg,
                );

                // Device Name + Subtitle
                let name = app.device_display_name(dev);
                let conn_str = if dev.connection == ConnectionKind::Wifi {
                    "Wi-Fi"
                } else {
                    "USB"
                };
                let bat_str = dev
                    .battery_level
                    .map(|b| format!(" · {b}%"))
                    .unwrap_or_default();
                let state_str = match dev.state {
                    DeviceState::Online => t(lang, "已连接", "Online"),
                    DeviceState::Unauthorized => t(lang, "请在手机点允许", "Unauthorized"),
                    DeviceState::Offline => t(lang, "离线", "Offline"),
                    DeviceState::Other => t(lang, "不可用", "Unavailable"),
                };
                let sub = format!("{conn_str}{bat_str} · {state_str}");

                ui.painter().text(
                    Pos2::new(rect.left() + 50.0, rect.center().y - 9.0),
                    Align2::LEFT_CENTER,
                    truncate_chars(&name, 18),
                    FontId::proportional(13.5),
                    Color32::WHITE,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 50.0, rect.center().y + 10.0),
                    Align2::LEFT_CENTER,
                    sub,
                    FontId::proportional(11.0),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 178),
                );

                // Right selection status chip
                if is_sel && is_online {
                    let chip = Rect::from_center_size(
                        Pos2::new(rect.right() - 36.0, rect.center().y),
                        Vec2::new(54.0, 22.0),
                    );
                    ui.painter().rect_filled(
                        chip,
                        CornerRadius::same(11),
                        Color32::from_rgba_unmultiplied(48, 209, 88, 200),
                    );
                    ui.painter().text(
                        chip.center(),
                        Align2::CENTER_CENTER,
                        t(lang, "当前", "Active"),
                        FontId::proportional(10.5),
                        Color32::WHITE,
                    );
                } else if is_online {
                    let chip = Rect::from_center_size(
                        Pos2::new(rect.right() - 34.0, rect.center().y),
                        Vec2::new(48.0, 22.0),
                    );
                    ui.painter().rect_filled(
                        chip,
                        CornerRadius::same(11),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                    );
                    ui.painter().text(
                        chip.center(),
                        Align2::CENTER_CENTER,
                        t(lang, "切换", "Use"),
                        FontId::proportional(10.5),
                        Color32::WHITE,
                    );
                }

                if resp.clicked() && is_online {
                    *select_serial_req = Some(dev.serial.clone());
                }
            }
        });
}

fn render_lock_add_device_panel(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    lang: crate::i18n::Language,
    connect_target: &mut Option<(String, String)>,
    pair_target: &mut Option<(String, String)>,
    regen_qr_req: &mut bool,
) {
    // Segmented glass tabs: 扫码配对 | IP 直连 | 配对码
    let seg_w = ui.available_width();
    let (seg_rect, _) = ui.allocate_exact_size(Vec2::new(seg_w, 30.0), Sense::hover());
    ui.painter().rect_filled(
        seg_rect,
        CornerRadius::same(10),
        Color32::from_rgba_unmultiplied(0, 0, 0, 56),
    );
    let tabs = [
        (0u8, t(lang, "扫码配对", "QR Pair")),
        (1u8, t(lang, "IP 直连", "IP Connect")),
        (2u8, t(lang, "配对码", "Pair Code")),
    ];
    let tab_w = (seg_rect.width() - 4.0) / 3.0;
    for (idx, lbl) in tabs {
        let tr = Rect::from_min_size(
            Pos2::new(seg_rect.left() + 2.0 + tab_w * idx as f32, seg_rect.top() + 2.0),
            Vec2::new(tab_w, seg_rect.height() - 4.0),
        );
        let active = app.lock_add_tab == idx;
        let r = ui.interact(
            tr,
            egui::Id::new(("lock_add_tab", idx)),
            Sense::click(),
        );
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if active {
            ui.painter().rect_filled(
                tr,
                CornerRadius::same(8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 58),
            );
        }
        ui.painter().text(
            tr.center(),
            Align2::CENTER_CENTER,
            lbl,
            FontId::proportional(11.5),
            if active {
                Color32::WHITE
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 175)
            },
        );
        if r.clicked() {
            app.lock_add_tab = idx;
            if idx == 0 && app.qr_pairing.is_none() {
                *regen_qr_req = true;
            }
        }
    }

    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("lock_add_device_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match app.lock_add_tab {
                0 => {
                    if app.qr_pairing.is_none() {
                        *regen_qr_req = true;
                    }
                    ui.vertical_centered(|ui| {
                        if let Some(session) = app.qr_pairing.clone() {
                            let (qr_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(146.0), Sense::hover());
                            paint_qr_code(ui.painter(), qr_rect, &session.payload);
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(&session.status)
                                    .size(11.5)
                                    .color(if session.is_paired {
                                        Color32::from_rgb(0x6E, 0xF2, 0x9C)
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 235)
                                    }),
                            );
                            ui.label(
                                RichText::new(t(
                                    lang,
                                    "手机：开发者选项 → 无线调试 → 使用二维码配对",
                                    "Phone: Developer options → Wireless debugging → QR",
                                ))
                                .size(10.5)
                                .color(Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
                            );
                            ui.add_space(6.0);
                            if glass_chip_btn(
                                ui,
                                t(lang, "刷新二维码", "Regenerate QR"),
                                Some(Icon::Refresh),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                                Color32::WHITE,
                            ) {
                                *regen_qr_req = true;
                            }
                        }
                    });
                }
                1 => {
                    ui.label(
                        RichText::new(t(lang, "输入手机局域网 IP 与端口", "Phone LAN IP & Port"))
                            .size(12.0)
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 215)),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let ip_w = (ui.available_width() - 88.0).max(110.0);
                        glass_text_input(ui, &mut app.wifi_ip_input, ip_w, "192.168.x.x");
                        glass_text_input(ui, &mut app.wifi_port_input, 78.0, "5555");
                    });
                    ui.add_space(8.0);
                    if glass_chip_btn(
                        ui,
                        t(lang, "立即连接设备", "Connect Now"),
                        Some(Icon::Wifi),
                        Color32::from_rgba_unmultiplied(10, 132, 255, 225),
                        Color32::WHITE,
                    ) {
                        let ip = app.wifi_ip_input.trim().to_string();
                        let port = app.wifi_port_input.trim().to_string();
                        if !ip.is_empty() {
                            *connect_target = Some((ip, if port.is_empty() { "5555".into() } else { port }));
                        }
                    }

                    if !app.config.wireless_history.is_empty() {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(t(lang, "历史无线设备", "Recent Wireless"))
                                .size(11.0)
                                .color(Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
                        );
                        ui.add_space(4.0);
                        let history = app.config.wireless_history.clone();
                        for entry in history.iter().take(4) {
                            let lbl = format!("{} ({})", entry.label, entry.address);
                            if glass_chip_btn(
                                ui,
                                &truncate_chars(&lbl, 30),
                                Some(Icon::Wifi),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                                Color32::WHITE,
                            ) {
                                let (ip, port) = entry
                                    .address
                                    .split_once(':')
                                    .map(|(a, b)| (a.to_string(), b.to_string()))
                                    .unwrap_or_else(|| (entry.address.clone(), "5555".to_string()));
                                *connect_target = Some((ip, port));
                            }
                            ui.add_space(4.0);
                        }
                    }
                }
                _ => {
                    ui.label(
                        RichText::new(t(
                            lang,
                            "Android 11+ 使用配对码配对",
                            "Android 11+ Pairing Code",
                        ))
                        .size(12.0)
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 215)),
                    );
                    ui.add_space(4.0);
                    let full_w = ui.available_width();
                    glass_text_input(ui, &mut app.pair_addr_input, full_w, "192.168.x.x:37123");
                    ui.add_space(6.0);
                    glass_text_input(ui, &mut app.pair_code_input, full_w, "6 位配对码");
                    ui.add_space(8.0);
                    if glass_chip_btn(
                        ui,
                        t(lang, "提交配对码", "Pair Device"),
                        Some(Icon::Check),
                        Color32::from_rgba_unmultiplied(48, 209, 88, 220),
                        Color32::WHITE,
                    ) {
                        let addr = app.pair_addr_input.trim().to_string();
                        let code = app.pair_code_input.trim().to_string();
                        if !addr.is_empty() && !code.is_empty() {
                            *pair_target = Some((addr, code));
                        }
                    }
                }
            }
        });
}

fn glass_text_input(ui: &mut Ui, val: &mut String, width: f32, hint: &str) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 72))
        .stroke(Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 52)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width((width - 18.0).max(40.0));
            ui.add(
                egui::TextEdit::singleline(val)
                    .hint_text(
                        RichText::new(hint).color(Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
                    )
                    .text_color(Color32::WHITE)
                    .frame(false),
            );
        });
}

pub fn glass_chip_btn(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    bg: Color32,
    fg: Color32,
) -> bool {
    let text_w = label.chars().count() as f32 * 8.2 + 18.0 + if icon.is_some() { 16.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(text_w.max(54.0), 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if resp.hovered() {
        Color32::from_rgba_unmultiplied(
            bg.r().saturating_add(16),
            bg.g().saturating_add(16),
            bg.b().saturating_add(16),
            bg.a().saturating_add(24),
        )
    } else {
        bg
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(13),
        fill,
        Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 64)),
        StrokeKind::Inside,
    );
    if let Some(ic) = icon {
        draw_icon(
            ui.painter(),
            Rect::from_center_size(Pos2::new(rect.left() + 14.0, rect.center().y), Vec2::splat(12.5)),
            ic,
            fg,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 25.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.5),
            fg,
        );
    } else {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.5),
            fg,
        );
    }
    resp.clicked()
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

#[allow(dead_code)]
fn _unused_tau() -> f32 {
    TAU
}
