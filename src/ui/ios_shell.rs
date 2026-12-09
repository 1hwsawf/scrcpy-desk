use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::adb::{DeviceState, KeyAction, MediaAction};
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::config::{LaunchMode, LockClockStyle};
use crate::i18n::t;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::liquid_glass;
use crate::ui::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcDetailKind {
    Flashlight,
    ScreenMirror,
    FocusMode,
}

/// Draws subtle iOS 26 frame edge hardware buttons (Left: Action/VolUp/VolDown, Right: Power)
/// plus the transient Left-Edge Vertical Volume HUD when adjusting device volume.
pub fn render_hardware_bezel_and_volume_hud(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    stage_rect: Rect,
) {
    let is_wide = stage_rect.width() >= 680.0;
    let painter = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        egui::Id::new("ios_hw_bezel_hud"),
    ));

    // Only draw portrait chassis edge bulges on compact phone-proportioned windows
    if !is_wide {
        let now = std::time::Instant::now();
        let edge_col = if p.is_dark {
            Color32::from_rgba_unmultiplied(150, 155, 170, 95)
        } else {
            Color32::from_rgba_unmultiplied(80, 90, 110, 82)
        };
        let active_col = p.accent;

        // Left edge: Action button + Vol Up + Vol Down interactive strips
        let vu_active = app
            .hardware_vol_up_until
            .map(|t| t > now)
            .unwrap_or(false);
        let vd_active = app
            .hardware_vol_down_until
            .map(|t| t > now)
            .unwrap_or(false);
        let pwr_active = app
            .hardware_power_press_until
            .map(|t| t > now)
            .unwrap_or(false);

        let vu_rect = Rect::from_min_size(
            Pos2::new(stage_rect.left() + 1.0, stage_rect.top() + 150.0),
            Vec2::new(4.0, 34.0),
        );
        let vd_rect = Rect::from_min_size(
            Pos2::new(stage_rect.left() + 1.0, stage_rect.top() + 194.0),
            Vec2::new(4.0, 34.0),
        );
        let pwr_rect = Rect::from_min_size(
            Pos2::new(stage_rect.right() - 5.0, stage_rect.top() + 174.0),
            Vec2::new(4.0, 52.0),
        );

        painter.rect_filled(
            vu_rect.translate(Vec2::new(if vu_active { 1.2 } else { 0.0 }, 0.0)),
            CornerRadius::same(2),
            if vu_active { active_col } else { edge_col },
        );
        painter.rect_filled(
            vd_rect.translate(Vec2::new(if vd_active { 1.2 } else { 0.0 }, 0.0)),
            CornerRadius::same(2),
            if vd_active { active_col } else { edge_col },
        );
        painter.rect_filled(
            pwr_rect.translate(Vec2::new(if pwr_active { -1.2 } else { 0.0 }, 0.0)),
            CornerRadius::same(2),
            if pwr_active { active_col } else { edge_col },
        );

        egui::Area::new(egui::Id::new("ios_hw_buttons_hit"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let r_vu = ui.interact(
                    vu_rect.expand2(Vec2::new(8.0, 4.0)),
                    egui::Id::new("hw_vu"),
                    Sense::click(),
                );
                if r_vu.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if r_vu.clicked() {
                    app.hardware_vol_up_until =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(220));
                    let next_v = (app.config.media_volume + 10).min(100);
                    app.apply_device_volume(next_v);
                }

                let r_vd = ui.interact(
                    vd_rect.expand2(Vec2::new(8.0, 4.0)),
                    egui::Id::new("hw_vd"),
                    Sense::click(),
                );
                if r_vd.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if r_vd.clicked() {
                    app.hardware_vol_down_until =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(220));
                    let next_v = app.config.media_volume.saturating_sub(10);
                    app.apply_device_volume(next_v);
                }

                let r_pwr = ui.interact(
                    pwr_rect.expand2(Vec2::new(8.0, 6.0)),
                    egui::Id::new("hw_pwr"),
                    Sense::click(),
                );
                if r_pwr.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if r_pwr.clicked() {
                    app.hardware_power_press_until =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(240));
                    if app.lock_open {
                        app.unlock_lock_screen();
                    } else {
                        app.open_lock_screen();
                    }
                }
            });
    }

    // Left-edge vertical iOS Volume HUD shown briefly on volume adjustments
    if let Some(until) = app.volume_hud_until {
        let now = std::time::Instant::now();
        if until > now {
            let hud_rect = Rect::from_min_size(
                Pos2::new(stage_rect.left() + 14.0, stage_rect.top() + 132.0),
                Vec2::new(26.0, 128.0),
            );
            liquid_glass::draw_glass_rect(
                &painter,
                stage_rect,
                hud_rect,
                13.0,
                Some(&app.lg_cache),
                p.is_dark,
                app.config.clear_icons,
                app.config.reduce_transparency,
                None,
            );
            let frac = (app.volume_hud_level as f32 / 100.0).clamp(0.0, 1.0);
            let fill_h = hud_rect.height() * frac;
            if fill_h > 2.0 {
                let fill_rect = Rect::from_min_max(
                    Pos2::new(hud_rect.left(), hud_rect.bottom() - fill_h),
                    hud_rect.max,
                );
                painter.rect_filled(fill_rect, CornerRadius::same(13), Color32::WHITE);
            }
            let ic_rect = Rect::from_center_size(
                Pos2::new(hud_rect.center().x, hud_rect.bottom() - 16.0),
                Vec2::splat(13.0),
            );
            draw_icon(
                &painter,
                ic_rect,
                if app.volume_hud_level == 0 {
                    Icon::VolumeMute
                } else {
                    Icon::Volume
                },
                if frac > 0.2 {
                    Color32::from_rgb(0x22, 0x22, 0x26)
                } else {
                    Color32::WHITE
                },
            );
        }
    }
}

/// Interactive iOS 26 Top Status Bar + Dynamic Island + Status Battery Pill + Control Center trigger.
pub fn render_ios_status_bar(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    full: Rect,
    p: &Palette,
) {
    let lang = app.config.language;
    let bar_h = 54.0_f32;
    let bar_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), bar_h));
    let painter = ui.painter();

    // Determine active device/session metrics
    let active_sessions = if app.demo_mode {
        app.demo_running.len()
    } else {
        app.scrcpy.active_count()
    };
    let selected_online = app
        .selected_device()
        .filter(|d| d.state == DeviceState::Online)
        .cloned();
    let live_fps_val = selected_online
        .as_ref()
        .and_then(|d| app.live_fps.get(&d.serial).copied())
        .unwrap_or(0);
    let battery_level = selected_online
        .as_ref()
        .and_then(|d| d.battery_level)
        .unwrap_or(if selected_online.is_some() { 88 } else { 0 });
    let is_charging = selected_online
        .as_ref()
        .map(|d| d.connection == crate::adb::ConnectionKind::Usb)
        .unwrap_or(false);
    let is_wifi = selected_online
        .as_ref()
        .map(|d| d.connection == crate::adb::ConnectionKind::Wifi)
        .unwrap_or(false);

    let on_wallpaper = app.active_tab == ActiveTab::Deck && !app.settings_open && !app.app_drawer_open;
    let ink = if on_wallpaper || p.is_dark {
        Color32::WHITE
    } else {
        p.text_primary
    };

    // ─── LEFT: Live Time / Recording Mirroring Capsule + Quick Lock button ─────────────
    let time_str = chrono::Local::now().format("%H:%M").to_string();
    let left_x = full.left() + 18.0;
    let cy = bar_rect.center().y - 1.0;

    if active_sessions > 0 {
        let rec_label = if live_fps_val > 0 {
            format!("{} · {}fps", time_str, live_fps_val)
        } else {
            format!("{} · REC", time_str)
        };
        let rec_rect = Rect::from_center_size(
            Pos2::new(left_x + 44.0, cy),
            Vec2::new(88.0, 22.0),
        );
        painter.rect_filled(rec_rect, CornerRadius::same(11), p.danger);
        painter.text(
            rec_rect.center(),
            Align2::CENTER_CENTER,
            rec_label,
            FontId::proportional(11.5),
            Color32::WHITE,
        );
        let r_rec = ui.interact(rec_rect, egui::Id::new("sb_rec_pill"), Sense::click());
        if r_rec.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if r_rec.clicked() {
            app.toggle_switcher();
        }
    } else {
        let clock_rect = Rect::from_min_size(Pos2::new(left_x, cy - 12.0), Vec2::new(50.0, 24.0));
        painter.text(
            clock_rect.left_center(),
            Align2::LEFT_CENTER,
            &time_str,
            FontId::proportional(14.5),
            ink,
        );
        let r_clk = ui.interact(clock_rect, egui::Id::new("sb_clock_lock"), Sense::click())
            .on_hover_text(t(lang, "打开锁屏封面 (Ctrl+L)", "Open Lock Screen (Ctrl+L)"));
        if r_clk.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if r_clk.clicked() {
            app.open_lock_screen();
        }
    }

    // Small Lock Screen shortcut icon on desktop/wide or beside clock
    let lock_btn_rect = Rect::from_center_size(
        Pos2::new(if active_sessions > 0 { left_x + 102.0 } else { left_x + 56.0 }, cy),
        Vec2::splat(22.0),
    );
    let r_lock_ico = ui
        .interact(lock_btn_rect, egui::Id::new("sb_lock_ico"), Sense::click())
        .on_hover_text(t(lang, "锁屏与通知中心 (Ctrl+L)", "Lock Screen & Cover Sheet (Ctrl+L)"));
    if r_lock_ico.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        painter.circle_filled(
            lock_btn_rect.center(),
            11.0,
            Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 28),
        );
    }
    draw_icon(
        painter,
        Rect::from_center_size(lock_btn_rect.center(), Vec2::splat(13.0)),
        if app.lock_open { Icon::Unlock } else { Icon::Lock },
        ink,
    );
    if r_lock_ico.clicked() {
        if app.lock_open {
            app.unlock_lock_screen();
        } else {
            app.open_lock_screen();
        }
    }

    // ─── CENTER: Dynamic Island (`idle` / `compact` / `split` / `alert` / `expanded`) ──
    let di_cx = full.center().x;
    if app.config.dynamic_island_enabled {
        let latest_toast = app.toasts.last().map(|toast| {
            (
                toast.message.chars().take(18).collect::<String>(),
                toast.level,
            )
        });
        let has_compact_activity =
            active_sessions > 0 || app.is_refreshing || latest_toast.is_some();

        let target_w = if app.di_expanded {
            320.0
        } else if has_compact_activity {
            194.0
        } else {
            118.0
        };
        let target_h = if app.di_expanded { 132.0 } else { 32.0 };
        let di_w = ui.ctx().animate_value_with_time(
            egui::Id::new("di_anim_w"),
            target_w,
            0.18,
        );
        let di_h = ui.ctx().animate_value_with_time(
            egui::Id::new("di_anim_h"),
            target_h,
            0.18,
        );
        let di_top = full.top() + 10.0;
        let di_rect = Rect::from_min_size(
            Pos2::new(di_cx - di_w * 0.5, di_top),
            Vec2::new(di_w, di_h),
        );

        let r_pill = if app.di_expanded { 28 } else { 16 };
        // Ambient shadow under expanded island
        if app.di_expanded {
            painter.rect_filled(
                di_rect.translate(Vec2::new(0.0, 10.0)),
                CornerRadius::same(r_pill),
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            );
        }
        painter.rect_filled(di_rect, CornerRadius::same(r_pill), Color32::BLACK);
        painter.rect_stroke(
            di_rect,
            CornerRadius::same(r_pill),
            Stroke::new(
                0.8_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, if app.di_expanded { 36 } else { 22 }),
            ),
            StrokeKind::Inside,
        );

        if app.di_expanded {
            // Expanded Dynamic Island HUD inside foreground area
            render_expanded_dynamic_island(
                app,
                ui.ctx(),
                p,
                di_rect,
                selected_online.as_ref(),
                active_sessions,
                live_fps_val,
            );
        } else if has_compact_activity {
            // Leading icon + Compact label + trailing live equalizer wave / spinner
            let lead_pos = Pos2::new(di_rect.left() + 16.0, di_rect.center().y);
            let (lead_col, status_txt) = if let Some((msg, lvl)) = &latest_toast {
                let c = match lvl {
                    LogLevel::Success => Color32::from_rgb(0x34, 0xC7, 0x59),
                    LogLevel::Error => Color32::from_rgb(0xFF, 0x3B, 0x30),
                    LogLevel::Warn => Color32::from_rgb(0xFF, 0x9F, 0x0A),
                    LogLevel::Info => Color32::from_rgb(0x0A, 0x84, 0xFF),
                };
                (c, msg.clone())
            } else if active_sessions > 0 {
                (
                    Color32::from_rgb(0x30, 0xD1, 0x58),
                    if live_fps_val > 0 {
                        format!("{} FPS", live_fps_val)
                    } else {
                        t(lang, "投屏中", "Live").to_string()
                    },
                )
            } else {
                (
                    Color32::from_rgb(0x0A, 0x84, 0xFF),
                    t(lang, "扫描设备", "Scanning").to_string(),
                )
            };

            draw_icon(
                painter,
                Rect::from_center_size(lead_pos, Vec2::splat(13.0)),
                if active_sessions > 0 {
                    Icon::Smartphone
                } else {
                    Icon::Sparkles
                },
                lead_col,
            );
            painter.text(
                di_rect.center(),
                Align2::CENTER_CENTER,
                status_txt,
                FontId::proportional(11.5),
                Color32::WHITE,
            );

            // Equalizer wave bars on right end
            let t_sec = ui.ctx().input(|i| i.time) as f32;
            for b in 0..4 {
                let h = 4.0 + ((t_sec * 5.0 + b as f32 * 1.4).sin() * 0.5 + 0.5) * 8.0;
                let bx = di_rect.right() - 24.0 + b as f32 * 4.2;
                painter.rect_filled(
                    Rect::from_center_size(Pos2::new(bx, di_rect.center().y), Vec2::new(2.2, h)),
                    CornerRadius::same(1),
                    lead_col,
                );
            }
            if active_sessions > 0 {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
            }

            // Secondary `#di-split-bubble` when mirroring is running & compact
            if active_sessions > 0 {
                let bubble_rect = Rect::from_center_size(
                    Pos2::new(di_rect.right() + 22.0, di_rect.center().y),
                    Vec2::splat(30.0),
                );
                painter.circle_filled(bubble_rect.center(), 15.0, Color32::BLACK);
                painter.circle_stroke(
                    bubble_rect.center(),
                    15.0,
                    Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
                );
                draw_icon(
                    painter,
                    Rect::from_center_size(bubble_rect.center(), Vec2::splat(13.0)),
                    Icon::Camera,
                    Color32::from_rgb(0xFF, 0x9F, 0x0A),
                );
                let rb = ui
                    .interact(bubble_rect, egui::Id::new("di_split_bubble"), Sense::click())
                    .on_hover_text(t(lang, "快速截图", "Quick Screenshot"));
                if rb.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if rb.clicked() {
                    app.take_screenshot_now();
                }
            }
        } else {
            // Idle optical lens dot inside island
            let lens_center = Pos2::new(di_rect.right() - 22.0, di_rect.center().y);
            painter.circle_filled(lens_center, 5.2, Color32::from_rgb(0x10, 0x18, 0x2B));
            painter.circle_filled(
                lens_center + Vec2::new(-1.2, -1.2),
                1.6,
                Color32::from_rgba_unmultiplied(80, 140, 255, 110),
            );
        }

        if !app.di_expanded {
            let r_di = ui
                .interact(di_rect, egui::Id::new("di_pill_hit"), Sense::click())
                .on_hover_text(t(lang, "点击展开灵动岛", "Click to expand Dynamic Island"));
            if r_di.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r_di.clicked() {
                app.di_expanded = true;
            }
        }
    } else {
        // Subtle minimal camera dot when Dynamic Island is turned off
        painter.circle_filled(
            Pos2::new(di_cx, full.top() + 26.0),
            5.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 170),
        );
    }

    // ─── RIGHT: Signal Bars + Wi-Fi/USB + iOS Battery Pill + Control Center Trigger ──
    let right_margin = full.right() - 16.0;
    let cc_hit_rect = Rect::from_min_max(
        Pos2::new(right_margin - 118.0, full.top() + 8.0),
        Pos2::new(right_margin, full.top() + bar_h - 6.0),
    );
    let r_cc = ui
        .interact(cc_hit_rect, egui::Id::new("sb_open_cc"), Sense::click())
        .on_hover_text(t(lang, "打开控制中心", "Open Control Center"));
    if r_cc.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        painter.rect_filled(
            cc_hit_rect,
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 20),
        );
    }
    if r_cc.clicked() {
        if app.cc_open {
            app.close_control_center();
        } else {
            app.open_control_center();
        }
    }

    // `#sb-battery-shell` pill on far right
    let bat_rect = Rect::from_center_size(Pos2::new(right_margin - 18.0, cy), Vec2::new(26.0, 13.0));
    painter.rect_stroke(
        bat_rect,
        CornerRadius::same(4),
        Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 150)),
        StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(bat_rect.right() + 0.8, cy - 2.2), Vec2::new(2.0, 4.4)),
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 140),
    );
    if battery_level > 0 {
        let pct = (battery_level as f32 / 100.0).clamp(0.05, 1.0);
        let inner = bat_rect.shrink(2.0);
        let fill_w = (inner.width() * pct).max(2.0);
        let fill_col = if is_charging {
            p.success
        } else if battery_level <= 20 {
            p.danger
        } else {
            ink
        };
        painter.rect_filled(
            Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height())),
            CornerRadius::same(2),
            fill_col,
        );
    }

    // Percent label or bolt
    if battery_level > 0 {
        painter.text(
            Pos2::new(bat_rect.left() - 5.0, cy),
            Align2::RIGHT_CENTER,
            format!("{}%", battery_level),
            FontId::proportional(11.0),
            ink,
        );
    }

    // Connection icon (Wi-Fi or USB)
    let conn_pos = Pos2::new(bat_rect.left() - if battery_level > 0 { 38.0 } else { 14.0 }, cy);
    draw_icon(
        painter,
        Rect::from_center_size(conn_pos, Vec2::splat(13.0)),
        if selected_online.is_none() {
            Icon::Unplug
        } else if is_wifi {
            Icon::Wifi
        } else {
            Icon::Usb
        },
        if selected_online.is_some() {
            ink
        } else {
            Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 120)
        },
    );

    // 4-bar cellular / link signal indicator
    let bars_active = if selected_online.is_some() { 4 } else { 1 };
    let bars_base_x = conn_pos.x - 24.0;
    for i in 0..4 {
        let bh = 3.5 + i as f32 * 2.1;
        let bx = bars_base_x + i as f32 * 3.8;
        let col = if i < bars_active {
            ink
        } else {
            Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 70)
        };
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(bx, cy + 4.5 - bh), Vec2::new(2.4, bh)),
            CornerRadius::same(1),
            col,
        );
    }
}

fn render_expanded_dynamic_island(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    di_rect: Rect,
    selected_online: Option<&crate::adb::DeviceInfo>,
    active_sessions: usize,
    live_fps: u32,
) {
    let lang = app.config.language;
    egui::Area::new(egui::Id::new("dynamic_island_expanded_body"))
        .order(Order::Foreground)
        .fixed_pos(di_rect.min)
        .show(ctx, |ui| {
            // Backdrop click outside collapses expanded island
            if ctx.input(|i| i.pointer.any_click()) {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !di_rect.expand(4.0).contains(pos) {
                        app.di_expanded = false;
                    }
                }
            }
            ui.set_min_size(di_rect.size());
            ui.set_max_size(di_rect.size());
            Frame::new()
                .fill(Color32::TRANSPARENT)
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let name = selected_online
                            .map(|d| app.device_display_name(d))
                            .unwrap_or_else(|| t(lang, "未连接设备", "No Device").to_string());
                        let dot_col = if selected_online.is_some() {
                            Color32::from_rgb(0x30, 0xD1, 0x58)
                        } else {
                            Color32::from_rgb(0x8E, 0x8E, 0x93)
                        };
                        ui.painter().circle_filled(
                            ui.cursor().left_top() + Vec2::new(6.0, 9.0),
                            4.5,
                            dot_col,
                        );
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(name)
                                    .size(13.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            let sub = if active_sessions > 0 {
                                if live_fps > 0 {
                                    format!(
                                        "{} · {} FPS",
                                        t(lang, "实时投屏运行中", "Mirroring Active"),
                                        live_fps
                                    )
                                } else {
                                    format!(
                                        "{} ({})",
                                        t(lang, "活动投屏会话", "Active Mirrors"),
                                        active_sessions
                                    )
                                }
                            } else {
                                t(lang, "点击下方按钮即时控制", "Quick Remote Controls").to_string()
                            };
                            ui.label(
                                RichText::new(sub)
                                    .size(11.0)
                                    .color(Color32::from_rgb(0xAE, 0xAE, 0xB2)),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let close_btn = ui.add(
                                egui::Button::new(
                                    RichText::new("×").size(14.0).color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(0x2C, 0x2C, 0x2E))
                                .corner_radius(CornerRadius::same(12))
                                .min_size(Vec2::new(24.0, 24.0)),
                            );
                            if close_btn.clicked() {
                                app.di_expanded = false;
                            }
                        });
                    });

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let online_serial = selected_online.map(|d| d.serial.clone());
                        // Media / Remote action strip
                        for (ic, act, tip) in [
                            (Icon::SkipPrev, MediaAction::Previous, "上一曲 / Prev"),
                            (
                                if app.media_playing {
                                    Icon::Pause
                                } else {
                                    Icon::Play
                                },
                                MediaAction::PlayPause,
                                "播放/暂停",
                            ),
                            (Icon::SkipNext, MediaAction::Next, "下一曲 / Next"),
                        ] {
                            let (br, r) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                            ui.painter().circle_filled(
                                br.center(),
                                17.0,
                                Color32::from_rgb(0x2C, 0x2C, 0x2E),
                            );
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(br.center(), Vec2::splat(15.0)),
                                ic,
                                Color32::WHITE,
                            );
                            if r.on_hover_text(tip).clicked() {
                                if act == MediaAction::PlayPause {
                                    app.media_playing = !app.media_playing;
                                }
                                app.send_media_action(act);
                            }
                        }

                        ui.add_space(6.0);
                        // Screenshot quick trigger
                        let (sr, r_shot) =
                            ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                        ui.painter().circle_filled(
                            sr.center(),
                            17.0,
                            Color32::from_rgb(0x2C, 0x2C, 0x2E),
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(sr.center(), Vec2::splat(15.0)),
                            Icon::Camera,
                            Color32::from_rgb(0xFF, 0x9F, 0x0A),
                        );
                        if r_shot
                            .on_hover_text(t(lang, "截屏", "Screenshot"))
                            .clicked()
                        {
                            app.take_screenshot_now();
                            app.di_expanded = false;
                        }

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if active_sessions > 0 {
                                let stop_btn = ui.add(
                                    egui::Button::new(
                                        RichText::new(t(lang, "结束", "Stop"))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(p.danger)
                                    .corner_radius(CornerRadius::same(16))
                                    .min_size(Vec2::new(66.0, 32.0)),
                                );
                                if stop_btn.clicked() {
                                    app.stop_all_sessions();
                                    app.di_expanded = false;
                                }
                            } else if let Some(serial) = online_serial {
                                let go_btn = ui.add(
                                    egui::Button::new(
                                        RichText::new(t(lang, "投屏", "Mirror"))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(p.accent)
                                    .corner_radius(CornerRadius::same(16))
                                    .min_size(Vec2::new(66.0, 32.0)),
                                );
                                if go_btn.clicked() {
                                    app.start_session(&serial, app.config.launch_mode, false);
                                    app.di_expanded = false;
                                }
                            }
                        });
                    });
                });
        });
}

/// Renders the iOS 26 Control Center overlay (`cc_spring`) + Detail modal (`#cc-detail-modal`).
pub fn render_control_center_overlay(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    stage_rect: Rect,
) {
    let t_anim = app.cc_spring.value;
    if !app.cc_open && t_anim <= 0.01 {
        return;
    }
    let lang = app.config.language;

    egui::Area::new(egui::Id::new("ios26_control_center_overlay"))
        .order(Order::Foreground)
        .fixed_pos(stage_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(stage_rect.size());
            ui.set_max_size(stage_rect.size());

            let alpha_dim = ((if p.is_dark { 175.0 } else { 130.0 }) * t_anim) as u8;
            ui.painter().rect_filled(
                stage_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(10, 12, 20, alpha_dim),
            );

            // Click empty background or press Escape closes Control Center
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                app.close_control_center();
            }

            let card_w = (stage_rect.width() - 32.0).min(368.0);
            let slide_y = (1.0 - t_anim) * -42.0;
            let cc_top = stage_rect.top() + 56.0 + slide_y;
            let cc_left = if stage_rect.width() >= 680.0 {
                stage_rect.right() - card_w - 22.0
            } else {
                stage_rect.center().x - card_w * 0.5
            };
            let cc_rect = Rect::from_min_size(Pos2::new(cc_left, cc_top), Vec2::new(card_w, 468.0));

            let bg_resp = ui.interact(
                stage_rect,
                egui::Id::new("cc_backdrop_dismiss"),
                Sense::click(),
            );
            if bg_resp.clicked() {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !cc_rect.contains(pos) {
                        app.close_control_center();
                    }
                }
            }

            let tile_gap = 12.0_f32;
            let tile_unit = (card_w - tile_gap * 3.0) * 0.25; // 4-col unit
            let block_2x2 = tile_unit * 2.0 + tile_gap;

            // ROW 1: 2x2 Connectivity Block + 2x2 Media Card
            let conn_rect = Rect::from_min_size(cc_rect.min, Vec2::splat(block_2x2));
            let media_rect = Rect::from_min_size(
                Pos2::new(conn_rect.right() + tile_gap, cc_rect.top()),
                Vec2::splat(block_2x2),
            );

            liquid_glass::draw_glass_rect(
                ui.painter(),
                stage_rect,
                conn_rect,
                26.0,
                Some(&app.lg_cache),
                p.is_dark,
                app.config.clear_icons,
                app.config.reduce_transparency,
                None,
            );
            liquid_glass::draw_glass_rect(
                ui.painter(),
                stage_rect,
                media_rect,
                26.0,
                Some(&app.lg_cache),
                p.is_dark,
                app.config.clear_icons,
                app.config.reduce_transparency,
                None,
            );

            // 4 circular connectivity toggles inside `conn_rect`
            let online = app
                .selected_device()
                .filter(|d| d.state == DeviceState::Online)
                .cloned();
            let sub_r = (block_2x2 * 0.19).clamp(18.0, 26.0);
            let qx1 = conn_rect.left() + block_2x2 * 0.28;
            let qx2 = conn_rect.left() + block_2x2 * 0.72;
            let qy1 = conn_rect.top() + block_2x2 * 0.28;
            let qy2 = conn_rect.top() + block_2x2 * 0.72;

            // 1) Refresh / AirDrop scan
            cc_circle_button(
                ui,
                egui::Id::new("cc_conn_scan"),
                Pos2::new(qx1, qy1),
                sub_r,
                app.is_refreshing,
                p.warning,
                Icon::Refresh,
                t(lang, "刷新设备", "Refresh"),
                || app.refresh_devices(),
            );
            // 2) Wi-Fi / Wireless Pairing
            cc_circle_button(
                ui,
                egui::Id::new("cc_conn_wifi"),
                Pos2::new(qx2, qy1),
                sub_r,
                app.active_tab == ActiveTab::Wireless
                    || online
                        .as_ref()
                        .is_some_and(|d| d.connection == crate::adb::ConnectionKind::Wifi),
                p.accent,
                Icon::Wifi,
                t(lang, "无线调试", "Wireless ADB"),
                || {
                    app.switch_tab(ActiveTab::Wireless);
                    app.close_control_center();
                },
            );
            // 3) Auto Wi-Fi on USB
            cc_circle_button(
                ui,
                egui::Id::new("cc_conn_autowifi"),
                Pos2::new(qx1, qy2),
                sub_r,
                app.config.auto_wifi_on_usb,
                p.success,
                Icon::Bolt,
                t(lang, "USB 自动无线", "Auto Wi-Fi"),
                || {
                    app.config.auto_wifi_on_usb = !app.config.auto_wifi_on_usb;
                    app.save_config();
                },
            );
            // 4) Notification bridge
            cc_circle_button(
                ui,
                egui::Id::new("cc_conn_notifs"),
                Pos2::new(qx2, qy2),
                sub_r,
                app.config.notifications_enabled,
                p.ios_indigo(),
                Icon::Bell,
                t(lang, "手机通知同步", "Phone Notifications"),
                || {
                    app.config.notifications_enabled = !app.config.notifications_enabled;
                    app.save_config();
                },
            );

            // Media Player Controls inside `media_rect`
            let media_title = online
                .as_ref()
                .map(|d| app.device_display_name(d))
                .unwrap_or_else(|| t(lang, "媒体控制", "Now Playing").to_string());
            ui.painter().text(
                Pos2::new(media_rect.left() + 14.0, media_rect.top() + 20.0),
                Align2::LEFT_CENTER,
                media_title.chars().take(13).collect::<String>(),
                FontId::proportional(13.5),
                Color32::WHITE,
            );
            ui.painter().text(
                Pos2::new(media_rect.left() + 14.0, media_rect.top() + 39.0),
                Align2::LEFT_CENTER,
                if online.is_some() {
                    t(lang, "Android 音频流", "Android Stream")
                } else {
                    t(lang, "未连接", "Disconnected")
                },
                FontId::proportional(11.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 170),
            );
            let m_cy = media_rect.bottom() - 30.0;
            for (i, (ic, act)) in [
                (Icon::SkipPrev, MediaAction::Previous),
                (
                    if app.media_playing {
                        Icon::Pause
                    } else {
                        Icon::Play
                    },
                    MediaAction::PlayPause,
                ),
                (Icon::SkipNext, MediaAction::Next),
            ]
            .into_iter()
            .enumerate()
            {
                let cx = media_rect.left() + block_2x2 * (0.24 + i as f32 * 0.26);
                let hit = Rect::from_center_size(Pos2::new(cx, m_cy), Vec2::splat(34.0));
                let resp = ui.interact(hit, egui::Id::new(("cc_media", i)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    ui.painter().circle_filled(
                        hit.center(),
                        16.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                    );
                }
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(hit.center(), Vec2::splat(16.0)),
                    ic,
                    Color32::WHITE,
                );
                if resp.clicked() {
                    if act == MediaAction::PlayPause {
                        app.media_playing = !app.media_playing;
                    }
                    app.send_media_action(act);
                }
            }

            // ROW 2-3: Left column (2x 1x1 + Focus 2x1 + ScreenMirror 2x1) + Right 2x (1x2 Sliders)
            let row2_top = conn_rect.bottom() + tile_gap;
            let row3_top = row2_top + tile_unit + tile_gap;

            // Left Top-Left: Lock / Orientation
            let r_lock_tile = Rect::from_min_size(Pos2::new(cc_rect.left(), row2_top), Vec2::splat(tile_unit));
            if cc_square_toggle_tile(
                ui,
                stage_rect,
                app,
                p,
                r_lock_tile,
                egui::Id::new("cc_tile_lock"),
                Icon::Lock,
                t(lang, "锁屏", "Lock"),
                false,
                p.danger,
            ) {
                app.close_control_center();
                app.open_lock_screen();
            }

            // Left Top-Right: Night Shift
            let r_ns_tile = Rect::from_min_size(
                Pos2::new(r_lock_tile.right() + tile_gap, row2_top),
                Vec2::splat(tile_unit),
            );
            let ns_on = app.config.night_shift_enabled;
            if cc_square_toggle_tile(
                ui,
                stage_rect,
                app,
                p,
                r_ns_tile,
                egui::Id::new("cc_tile_ns"),
                Icon::Eye,
                "Night Shift",
                ns_on,
                p.warning,
            ) {
                app.config.night_shift_enabled = !app.config.night_shift_enabled;
                app.save_config();
            }

            // Left Row 3 (2x1): Screen Mirror Pill (tap = toggle or open detail)
            let mirror_pill = Rect::from_min_size(
                Pos2::new(cc_rect.left(), row3_top),
                Vec2::new(block_2x2, tile_unit),
            );
            let active_mir = app.scrcpy.active_count() > 0 || !app.demo_running.is_empty();
            liquid_glass::draw_glass_rect(
                ui.painter(),
                stage_rect,
                mirror_pill,
                22.0,
                Some(&app.lg_cache),
                p.is_dark,
                app.config.clear_icons,
                app.config.reduce_transparency,
                if active_mir {
                    Some(Color32::from_rgba_unmultiplied(10, 132, 255, 190))
                } else {
                    None
                },
            );
            draw_icon(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(mirror_pill.left() + 26.0, mirror_pill.center().y),
                    Vec2::splat(20.0),
                ),
                Icon::Monitor,
                Color32::WHITE,
            );
            ui.painter().text(
                Pos2::new(mirror_pill.left() + 46.0, mirror_pill.center().y),
                Align2::LEFT_CENTER,
                if active_mir {
                    t(lang, "投屏中 · 详情", "Mirroring · Info")
                } else {
                    t(lang, "屏幕镜像", "Screen Mirror")
                },
                FontId::proportional(13.0),
                Color32::WHITE,
            );
            let r_mir = ui.interact(mirror_pill, egui::Id::new("cc_mirror_pill"), Sense::click());
            if r_mir.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r_mir.clicked() {
                app.cc_detail_kind = Some(CcDetailKind::ScreenMirror);
            }

            // Right Side of Row 2-3: 2x Vertical 1x2 Sliders (Brightness & Volume)
            let slider_h = tile_unit * 2.0 + tile_gap;
            let bright_rect = Rect::from_min_size(
                Pos2::new(media_rect.left(), row2_top),
                Vec2::new(tile_unit, slider_h),
            );
            let vol_rect = Rect::from_min_size(
                Pos2::new(bright_rect.right() + tile_gap, row2_top),
                Vec2::new(tile_unit, slider_h),
            );

            let mut bright_val = app.config.screen_brightness;
            if cc_vertical_slider(
                ui,
                stage_rect,
                app,
                p,
                bright_rect,
                egui::Id::new("cc_bright_slider"),
                &mut bright_val,
                20,
                100,
                Icon::Brightness,
            ) {
                app.apply_device_brightness(bright_val);
            }

            let mut vol_val = app.config.media_volume;
            let vol_icon = if vol_val == 0 {
                Icon::VolumeMute
            } else {
                Icon::Volume
            };
            if cc_vertical_slider(
                ui,
                stage_rect,
                app,
                p,
                vol_rect,
                egui::Id::new("cc_vol_slider"),
                &mut vol_val,
                0,
                100,
                vol_icon,
            ) {
                app.apply_device_volume(vol_val);
            }

            // ROW 4 Bottom 4x (1x1): Flashlight, Dark Mode, Focus DND, Desk Settings
            let row4_top = row3_top + tile_unit + tile_gap;
            let flash_rect = Rect::from_min_size(Pos2::new(cc_rect.left(), row4_top), Vec2::splat(tile_unit));
            let dark_rect = Rect::from_min_size(Pos2::new(flash_rect.right() + tile_gap, row4_top), Vec2::splat(tile_unit));
            let focus_rect = Rect::from_min_size(Pos2::new(dark_rect.right() + tile_gap, row4_top), Vec2::splat(tile_unit));
            let gear_rect = Rect::from_min_size(Pos2::new(focus_rect.right() + tile_gap, row4_top), Vec2::splat(tile_unit));

            let flash_on = app.cc_flashlight_on;
            if cc_square_toggle_tile(
                ui,
                stage_rect,
                app,
                p,
                flash_rect,
                egui::Id::new("cc_flash"),
                Icon::Flashlight,
                t(lang, "闪光", "Flash"),
                flash_on,
                Color32::from_rgb(0xFF, 0xCC, 0x00),
            ) {
                app.cc_flashlight_on = !app.cc_flashlight_on;
                app.cc_detail_kind = Some(CcDetailKind::Flashlight);
            }
            if cc_square_toggle_tile(
                ui,
                stage_rect,
                app,
                p,
                dark_rect,
                egui::Id::new("cc_dark"),
                if p.is_dark { Icon::Moon } else { Icon::Sun },
                t(lang, "外观", "Theme"),
                p.is_dark,
                p.ios_indigo(),
            ) {
                app.trigger_theme_toggle(dark_rect.center());
            }
            let focus_on = app.cc_focus_dnd;
            if cc_square_toggle_tile(
                ui,
                stage_rect,
                app,
                p,
                focus_rect,
                egui::Id::new("cc_focus"),
                Icon::Moon,
                t(lang, "专注", "Focus"),
                focus_on,
                p.ios_purple(),
            ) {
                app.cc_detail_kind = Some(CcDetailKind::FocusMode);
            }
            if cc_square_toggle_tile(
                ui,
                stage_rect,
                app,
                p,
                gear_rect,
                egui::Id::new("cc_prefs"),
                Icon::AndroidGear,
                t(lang, "设置", "Prefs"),
                false,
                p.accent,
            ) {
                app.close_control_center();
                app.open_settings();
            }

            // Optional `#cc-detail-modal` nested detail popup
            if let Some(kind) = app.cc_detail_kind {
                render_cc_detail_modal(app, ctx, p, stage_rect, kind);
            }
        });
}

fn cc_circle_button(
    ui: &mut Ui,
    id: egui::Id,
    center: Pos2,
    radius: f32,
    active: bool,
    active_col: Color32,
    icon: Icon,
    tip: &str,
    on_click: impl FnOnce(),
) {
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    let resp = ui.interact(rect, id, Sense::click()).on_hover_text(tip);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if active {
        active_col
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, if resp.hovered() { 48 } else { 32 })
    };
    ui.painter().circle_filled(center, radius, fill);
    draw_icon(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(radius * 0.92)),
        icon,
        Color32::WHITE,
    );
    if resp.clicked() {
        on_click();
    }
}

#[allow(clippy::too_many_arguments)]
fn cc_square_toggle_tile(
    ui: &mut Ui,
    stage_rect: Rect,
    app: &ScrcpyDeskApp,
    p: &Palette,
    rect: Rect,
    id: egui::Id,
    icon: Icon,
    label: &str,
    active: bool,
    active_col: Color32,
) -> bool {
    liquid_glass::draw_glass_rect(
        ui.painter(),
        stage_rect,
        rect,
        22.0,
        Some(&app.lg_cache),
        p.is_dark,
        app.config.clear_icons,
        app.config.reduce_transparency,
        if active {
            Some(Color32::from_rgba_unmultiplied(
                active_col.r(),
                active_col.g(),
                active_col.b(),
                215,
            ))
        } else {
            None
        },
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(rect.center() - Vec2::new(0.0, 7.0), Vec2::splat(20.0)),
        icon,
        Color32::WHITE,
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.5),
        Color32::WHITE,
    );
    let resp = ui.interact(rect, id, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn cc_vertical_slider(
    ui: &mut Ui,
    stage_rect: Rect,
    app: &ScrcpyDeskApp,
    p: &Palette,
    rect: Rect,
    id: egui::Id,
    value: &mut u8,
    min_v: u8,
    max_v: u8,
    icon: Icon,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let mut changed = false;
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() || resp.drag_started() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = 1.0 - ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
            let next = (min_v as f32 + frac * (max_v - min_v) as f32)
                .round()
                .clamp(min_v as f32, max_v as f32) as u8;
            if next != *value {
                *value = next;
                changed = true;
            }
        }
    }

    liquid_glass::draw_glass_rect(
        ui.painter(),
        stage_rect,
        rect,
        24.0,
        Some(&app.lg_cache),
        p.is_dark,
        app.config.clear_icons,
        app.config.reduce_transparency,
        None,
    );

    let frac = ((*value as f32 - min_v as f32) / (max_v - min_v).max(1) as f32).clamp(0.0, 1.0);
    let fill_h = rect.height() * frac;
    if fill_h > 2.0 {
        let clip = ui.painter().with_clip_rect(rect);
        let fill_rect =
            Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - fill_h), rect.max);
        clip.rect_filled(fill_rect, CornerRadius::same(24), Color32::WHITE);
    }

    // Dual-contrast split icon near bottom of slider track (matches `ios.html`)
    let icon_col = if frac > 0.28 {
        Color32::from_rgb(0x20, 0x20, 0x24)
    } else {
        Color32::WHITE
    };
    draw_icon(
        ui.painter(),
        Rect::from_center_size(Pos2::new(rect.center().x, rect.bottom() - 22.0), Vec2::splat(20.0)),
        icon,
        icon_col,
    );
    changed
}

fn render_cc_detail_modal(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    stage_rect: Rect,
    kind: CcDetailKind,
) {
    let lang = app.config.language;
    let card_w = (stage_rect.width() - 48.0).min(290.0);
    let card_rect = Rect::from_center_size(stage_rect.center(), Vec2::new(card_w, 232.0));
    egui::Area::new(egui::Id::new("ios_cc_detail_modal"))
        .order(Order::Tooltip)
        .fixed_pos(card_rect.min)
        .show(ctx, |ui| {
            let dismiss = ui.interact(stage_rect, egui::Id::new("cc_detail_bg"), Sense::click());
            if dismiss.clicked() {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !card_rect.contains(pos) {
                        app.cc_detail_kind = None;
                    }
                }
            }
            liquid_glass::draw_glass_rect(
                ui.painter(),
                stage_rect,
                card_rect,
                26.0,
                Some(&app.lg_cache),
                p.is_dark,
                app.config.clear_icons,
                app.config.reduce_transparency,
                Some(if p.is_dark {
                    Color32::from_rgba_unmultiplied(32, 34, 42, 240)
                } else {
                    Color32::from_rgba_unmultiplied(248, 248, 252, 242)
                }),
            );
            ui.set_clip_rect(card_rect);
            ui.set_min_size(card_rect.size());
            ui.set_max_size(card_rect.size());
            Frame::new()
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    match kind {
                        CcDetailKind::Flashlight => {
                            ui.label(
                                RichText::new(t(lang, "屏幕唤醒 / 亮屏补光", "Wake & Screen Glow"))
                                    .size(16.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(t(
                                    lang,
                                    "调整本地环境亮度或向安卓手机发送点亮指令。",
                                    "Adjust panel brightness or wake connected Android screen.",
                                ))
                                .size(12.5)
                                .color(p.text_secondary),
                            );
                            ui.add_space(12.0);
                            let mut br = app.config.screen_brightness as u32;
                            let br_txt = format!("{}%", br);
                            if crate::ui::widgets::studio_slider_stepped(
                                ui,
                                p,
                                t(lang, "亮度", "Brightness"),
                                &mut br,
                                20..=100,
                                5,
                                &br_txt,
                            )
                            .changed()
                            {
                                app.apply_device_brightness(br as u8);
                            }
                            ui.add_space(8.0);
                            if let Some(dev) = app
                                .selected_device()
                                .filter(|d| d.state == DeviceState::Online)
                                .cloned()
                            {
                                if crate::ui::widgets::studio_button(
                                    ui,
                                    p,
                                    t(lang, "唤醒手机屏幕", "Wake Phone"),
                                    Some(Icon::Sun),
                                    crate::ui::widgets::ButtonVariant::Primary,
                                    true,
                                )
                                .clicked()
                                {
                                    app.send_key_action(&dev.serial, KeyAction::WakeUp, "唤醒屏幕");
                                }
                            }
                        }
                        CcDetailKind::ScreenMirror => {
                            ui.label(
                                RichText::new(t(lang, "快捷投屏模式", "Quick Launch Mode"))
                                    .size(16.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.add_space(10.0);
                            for (mode, lbl) in [
                                (LaunchMode::VirtualDisplay, t(lang, "虚拟屏模式", "Virtual Display")),
                                (LaunchMode::Physical, t(lang, "实体主屏镜像", "Physical Mirror")),
                                (LaunchMode::Camera, t(lang, "桌面摄像头流", "Camera Stream")),
                            ] {
                                let active = app.config.launch_mode == mode;
                                if crate::ui::widgets::studio_button(
                                    ui,
                                    p,
                                    lbl,
                                    Some(Icon::Monitor),
                                    if active {
                                        crate::ui::widgets::ButtonVariant::Primary
                                    } else {
                                        crate::ui::widgets::ButtonVariant::Secondary
                                    },
                                    true,
                                )
                                .clicked()
                                {
                                    app.config.launch_mode = mode;
                                    app.save_config();
                                    if let Some(dev) = app
                                        .selected_device()
                                        .filter(|d| d.state == DeviceState::Online)
                                        .cloned()
                                    {
                                        app.start_session(&dev.serial, mode, false);
                                    }
                                    app.cc_detail_kind = None;
                                    app.close_control_center();
                                }
                                ui.add_space(4.0);
                            }
                        }
                        CcDetailKind::FocusMode => {
                            ui.label(
                                RichText::new(t(lang, "专注勿扰模式", "Focus & Do Not Disturb"))
                                    .size(16.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(t(
                                    lang,
                                    "开启后暂停桌面右下角手机通知弹窗，保证沉浸工作不被打扰。",
                                    "Silences incoming Android notification toasts on desktop.",
                                ))
                                .size(12.5)
                                .color(p.text_secondary),
                            );
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t(lang, "启用专注", "Enable Focus")).size(13.5));
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    if crate::ui::widgets::ios_toggle(ui, p, &mut app.cc_focus_dnd)
                                        .changed()
                                    {
                                        app.config.notifications_enabled = !app.cc_focus_dnd;
                                        app.save_config();
                                    }
                                });
                            });
                            ui.add_space(12.0);
                            if crate::ui::widgets::studio_button(
                                ui,
                                p,
                                t(lang, "完成", "Done"),
                                None,
                                crate::ui::widgets::ButtonVariant::Primary,
                                true,
                            )
                            .clicked()
                            {
                                app.cc_detail_kind = None;
                            }
                        }
                    }
                });
        });
}

/// Renders the iOS 26 Lock Screen / Cover Sheet overlay (`lock_spring`).
/// Starts unlocked by default (`lock_open = false`) and opens on demand (`Ctrl+L`, Clock, Control Center Lock).
pub fn render_lock_screen_overlay(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    stage_rect: Rect,
) {
    let t_anim = app.lock_spring.value;
    if !app.lock_open && t_anim <= 0.01 {
        return;
    }
    let lang = app.config.language;
    let slide_y = -(1.0 - t_anim) * (stage_rect.height() * 0.85);
    let cover = stage_rect.translate(Vec2::new(0.0, slide_y));

    egui::Area::new(egui::Id::new("ios26_lock_screen_overlay"))
        .order(Order::Foreground)
        .fixed_pos(cover.min)
        .show(ctx, |ui| {
            ui.set_min_size(cover.size());
            ui.set_max_size(cover.size());
            liquid_glass::paint_wallpaper(ui.painter(), cover, &app.lg_cache, 0.10);
            liquid_glass::paint_display_effects(
                ui.painter(),
                cover,
                app.config.night_shift_enabled,
                app.config.true_tone_enabled,
                app.config.screen_brightness,
            );

            if ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Space)) {
                app.unlock_lock_screen();
            }

            let top_y = cover.top() + 34.0;
            draw_icon(
                ui.painter(),
                Rect::from_center_size(Pos2::new(cover.center().x, top_y), Vec2::splat(16.0)),
                Icon::Lock,
                Color32::WHITE,
            );

            let now = chrono::Local::now();
            let date_text = if lang.is_en() {
                now.format("%A, %B %-d").to_string()
            } else {
                format!("{}月{}日", now.format("%-m"), now.format("%-d"))
            };
            ui.painter().text(
                Pos2::new(cover.center().x, top_y + 26.0),
                Align2::CENTER_CENTER,
                date_text,
                FontId::proportional(16.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 232),
            );

            // Large iOS 26 Clock reflecting `LockClockStyle` (`Rounded`, `Thin`, `Serif`)
            let clock_size = match app.config.lock_clock_style {
                LockClockStyle::Rounded => 72.0,
                LockClockStyle::Thin => 76.0,
                LockClockStyle::Serif => 68.0,
            };
            let clock_col = match app.config.lock_clock_style {
                LockClockStyle::Rounded => Color32::from_rgba_unmultiplied(255, 255, 255, 238),
                LockClockStyle::Thin => Color32::from_rgba_unmultiplied(235, 245, 255, 212),
                LockClockStyle::Serif => Color32::from_rgba_unmultiplied(255, 248, 232, 238),
            };
            ui.painter().text(
                Pos2::new(cover.center().x, top_y + 82.0),
                Align2::CENTER_CENTER,
                now.format("%H:%M").to_string(),
                FontId::proportional(clock_size),
                clock_col,
            );

            // 4 Monochrome Frosted Widgets under Lock Clock
            let online = app
                .selected_device()
                .filter(|d| d.state == DeviceState::Online);
            let bat_pct = online.and_then(|d| d.battery_level).unwrap_or(88);
            let link_lbl = match online.map(|d| d.connection) {
                Some(crate::adb::ConnectionKind::Usb) => "USB".to_string(),
                Some(crate::adb::ConnectionKind::Wifi) => "Wi-Fi".to_string(),
                None => t(lang, "离线", "Off").to_string(),
            };
            let mirror_cnt = if app.demo_mode {
                app.demo_running.len()
            } else {
                app.scrcpy.active_count()
            };
            let widget_y = top_y + 150.0;
            let spacing = 62.0_f32;
            let start_wx = cover.center().x - spacing * 1.5;
            for (idx, (ic, val_s)) in [
                (Icon::Bolt, format!("{}%", bat_pct)),
                (Icon::Wifi, link_lbl),
                (Icon::Monitor, format!("{}", mirror_cnt)),
                (Icon::Sparkles, format!("{}Hz", app.monitor_max_fps)),
            ]
            .into_iter()
            .enumerate()
            {
                let c = Pos2::new(start_wx + idx as f32 * spacing, widget_y);
                let w_rect = Rect::from_center_size(c, Vec2::splat(52.0));
                liquid_glass::draw_glass_rect(
                    ui.painter(),
                    cover,
                    w_rect,
                    26.0,
                    Some(&app.lg_cache),
                    true,
                    true,
                    app.config.reduce_transparency,
                    Some(Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                );
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(c - Vec2::new(0.0, 7.0), Vec2::splat(16.0)),
                    ic,
                    Color32::WHITE,
                );
                ui.painter().text(
                    Pos2::new(c.x, c.y + 12.0),
                    Align2::CENTER_CENTER,
                    val_s,
                    FontId::proportional(10.5),
                    Color32::WHITE,
                );
            }

            // Stacked Notification Cards (`is-stacked` depth feel)
            let notif_w = (cover.width() - 36.0).min(368.0);
            let mut ny = widget_y + 46.0;
            if app.live_notifications.is_empty() {
                let empty_rect = Rect::from_min_size(
                    Pos2::new(cover.center().x - notif_w * 0.5, ny),
                    Vec2::new(notif_w, 60.0),
                );
                liquid_glass::draw_glass_rect(
                    ui.painter(),
                    cover,
                    empty_rect,
                    20.0,
                    Some(&app.lg_cache),
                    p.is_dark,
                    app.config.clear_icons,
                    app.config.reduce_transparency,
                    None,
                );
                ui.painter().text(
                    empty_rect.center(),
                    Align2::CENTER_CENTER,
                    t(lang, "暂无未读手机通知 · 点击下方解锁进入工作台", "No Notifications · Tap below to unlock"),
                    FontId::proportional(12.5),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                );
            } else {
                let count = app.live_notifications.len().min(3);
                for idx in 0..count {
                    let scale = match idx {
                        0 => 1.0,
                        1 => 0.95,
                        _ => 0.90,
                    };
                    let cw = notif_w * scale;
                    let card = Rect::from_min_size(
                        Pos2::new(cover.center().x - cw * 0.5, ny),
                        Vec2::new(cw, 62.0),
                    );
                    liquid_glass::draw_glass_rect(
                        ui.painter(),
                        cover,
                        card,
                        20.0,
                        Some(&app.lg_cache),
                        p.is_dark,
                        app.config.clear_icons,
                        app.config.reduce_transparency,
                        None,
                    );
                    let item = &app.live_notifications[idx];
                    ui.painter().text(
                        Pos2::new(card.left() + 14.0, card.top() + 20.0),
                        Align2::LEFT_CENTER,
                        format!("{} · {}", item.app_name, item.title)
                            .chars()
                            .take(30)
                            .collect::<String>(),
                        FontId::proportional(12.5),
                        Color32::WHITE,
                    );
                    ui.painter().text(
                        Pos2::new(card.left() + 14.0, card.top() + 41.0),
                        Align2::LEFT_CENTER,
                        item.text.chars().take(36).collect::<String>(),
                        FontId::proportional(11.5),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 195),
                    );
                    ny += 68.0;
                }

                // Clear notifications pill
                let clr_rect = Rect::from_center_size(
                    Pos2::new(cover.center().x, ny + 14.0),
                    Vec2::new(92.0, 26.0),
                );
                liquid_glass::draw_glass_rect(
                    ui.painter(),
                    cover,
                    clr_rect,
                    13.0,
                    Some(&app.lg_cache),
                    true,
                    true,
                    app.config.reduce_transparency,
                    None,
                );
                ui.painter().text(
                    clr_rect.center(),
                    Align2::CENTER_CENTER,
                    t(lang, "清除通知", "Clear All"),
                    FontId::proportional(11.5),
                    Color32::WHITE,
                );
                if ui
                    .interact(clr_rect, egui::Id::new("lock_clear_notifs"), Sense::click())
                    .clicked()
                {
                    app.live_notifications.clear();
                }
            }

            // Bottom Lock Screen Action Buttons (Left: Flashlight / Settings, Center: Unlock Home Bar, Right: Camera Stream)
            let bot_y = cover.bottom() - 46.0;
            let fl_rect =
                Rect::from_center_size(Pos2::new(cover.left() + 46.0, bot_y), Vec2::splat(44.0));
            let cam_rect =
                Rect::from_center_size(Pos2::new(cover.right() - 46.0, bot_y), Vec2::splat(44.0));
            let unlock_pill =
                Rect::from_center_size(Pos2::new(cover.center().x, bot_y), Vec2::new(156.0, 36.0));

            liquid_glass::draw_glass_rect(
                ui.painter(),
                cover,
                fl_rect,
                22.0,
                Some(&app.lg_cache),
                true,
                true,
                app.config.reduce_transparency,
                None,
            );
            draw_icon(
                ui.painter(),
                Rect::from_center_size(fl_rect.center(), Vec2::splat(18.0)),
                Icon::Flashlight,
                Color32::WHITE,
            );
            if ui
                .interact(fl_rect, egui::Id::new("lock_btn_flash"), Sense::click())
                .on_hover_text(t(lang, "切换深浅外观", "Toggle Light/Dark Theme"))
                .clicked()
            {
                app.trigger_theme_toggle(fl_rect.center());
            }

            liquid_glass::draw_glass_rect(
                ui.painter(),
                cover,
                cam_rect,
                22.0,
                Some(&app.lg_cache),
                true,
                true,
                app.config.reduce_transparency,
                None,
            );
            draw_icon(
                ui.painter(),
                Rect::from_center_size(cam_rect.center(), Vec2::splat(18.0)),
                Icon::Camera,
                Color32::WHITE,
            );
            if ui
                .interact(cam_rect, egui::Id::new("lock_btn_cam"), Sense::click())
                .on_hover_text(t(lang, "解锁并启动摄像头投屏", "Unlock & Camera Stream"))
                .clicked()
            {
                app.unlock_lock_screen();
                if let Some(dev) = app
                    .selected_device()
                    .filter(|d| d.state == DeviceState::Online)
                    .cloned()
                {
                    app.start_session(&dev.serial, LaunchMode::Camera, false);
                }
            }

            liquid_glass::draw_glass_rect(
                ui.painter(),
                cover,
                unlock_pill,
                18.0,
                Some(&app.lg_cache),
                true,
                true,
                app.config.reduce_transparency,
                Some(Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
            );
            ui.painter().text(
                unlock_pill.center(),
                Align2::CENTER_CENTER,
                t(lang, "点击或上滑解锁", "Tap to Unlock"),
                FontId::proportional(13.0),
                Color32::WHITE,
            );
            let r_unlock = ui.interact(
                unlock_pill,
                egui::Id::new("lock_btn_unlock"),
                Sense::click_and_drag(),
            );
            if r_unlock.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r_unlock.clicked() || (r_unlock.dragged() && r_unlock.drag_delta().y < -6.0) {
                app.unlock_lock_screen();
            }

            // Bottom Home Bar strip
            let home_bar = Rect::from_center_size(
                Pos2::new(cover.center().x, cover.bottom() - 10.0),
                Vec2::new(124.0, 4.5),
            );
            ui.painter()
                .rect_filled(home_bar, CornerRadius::same(3), Color32::WHITE);
        });
}

/// Global iOS 26 Spotlight Search Overlay (`Ctrl+K`) indexing installed Android apps + quick actions.
pub fn render_spotlight_overlay(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    stage_rect: Rect,
) {
    let t_anim = app.spotlight_spring.value;
    if !app.spotlight_open && t_anim <= 0.01 {
        return;
    }
    let lang = app.config.language;
    let card_w = (stage_rect.width() - 36.0).min(420.0);
    let card_top = stage_rect.top() + 72.0 + (1.0 - t_anim) * 18.0;

    egui::Area::new(egui::Id::new("ios26_spotlight_overlay"))
        .order(Order::Tooltip)
        .fixed_pos(stage_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(stage_rect.size());
            ui.set_max_size(stage_rect.size());

            ui.painter().rect_filled(
                stage_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, (140.0 * t_anim) as u8),
            );

            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                app.close_spotlight();
            }

            let box_rect = Rect::from_min_size(
                Pos2::new(stage_rect.center().x - card_w * 0.5, card_top),
                Vec2::new(card_w, 386.0_f32.min(stage_rect.height() - 110.0)),
            );

            let dismiss =
                ui.interact(stage_rect, egui::Id::new("spotlight_backdrop"), Sense::click());
            if dismiss.clicked() {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !box_rect.contains(pos) {
                        app.close_spotlight();
                    }
                }
            }

            liquid_glass::draw_glass_rect(
                ui.painter(),
                stage_rect,
                box_rect,
                24.0,
                Some(&app.lg_cache),
                p.is_dark,
                app.config.clear_icons,
                app.config.reduce_transparency,
                Some(if p.is_dark {
                    Color32::from_rgba_unmultiplied(28, 30, 38, 238)
                } else {
                    Color32::from_rgba_unmultiplied(250, 250, 254, 240)
                }),
            );

            ui.scope_builder(egui::UiBuilder::new().max_rect(box_rect.shrink(14.0)), |ui| {
                ui.horizontal(|ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut app.spotlight_query)
                            .desired_width(box_rect.width() - 96.0)
                            .margin(Margin::symmetric(12, 8))
                            .hint_text(
                                RichText::new(t(
                                    lang,
                                    "Spotlight 搜索应用、设置与操作...",
                                    "Spotlight: Search apps, settings & actions...",
                                ))
                                .color(p.text_muted),
                            ),
                    );
                    if app.spotlight_focus_req {
                        edit.request_focus();
                        app.spotlight_focus_req = false;
                    }
                    if crate::ui::widgets::studio_button(
                        ui,
                        p,
                        t(lang, "取消", "Cancel"),
                        None,
                        crate::ui::widgets::ButtonVariant::Subtle,
                        true,
                    )
                    .clicked()
                    {
                        app.close_spotlight();
                    }
                });

                ui.add_space(10.0);
                let q = app.spotlight_query.trim().to_ascii_lowercase();
                let serial = app
                    .selected_device()
                    .filter(|d| d.state == DeviceState::Online)
                    .map(|d| d.serial.clone());
                let apps_list = serial
                    .as_ref()
                    .and_then(|s| app.device_apps.get(s))
                    .cloned()
                    .unwrap_or_default();

                egui::ScrollArea::vertical()
                    .max_height((box_rect.height() - 78.0).max(120.0))
                    .show(ui, |ui| {
                        // Built-in instant actions
                        let actions: [(&str, &str, Icon, usize); 7] = [
                            ("打开文件管理器 / Files", "files", Icon::Folder, 1),
                            ("无线调试与扫码配对 / Wireless QR", "wireless", Icon::Wifi, 2),
                            ("控制中心 / Control Center", "cc", Icon::Sliders, 3),
                            ("深浅外观与壁纸 / Wallpaper & Appearance", "prefs_gen", Icon::Sparkles, 4),
                            ("立即截屏 / Take Screenshot", "shot", Icon::Camera, 5),
                            ("锁屏封面 / Lock Screen", "lock", Icon::Lock, 6),
                            ("快捷键一览 / Keyboard Shortcuts", "keys", Icon::Keyboard, 7),
                        ];
                        for (title, kw, ic, cmd_id) in actions {
                            if !q.is_empty()
                                && !title.to_ascii_lowercase().contains(&q)
                                && !kw.contains(&q)
                            {
                                continue;
                            }
                            let (row_r, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 38.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                ui.painter().rect_filled(
                                    row_r,
                                    CornerRadius::same(12),
                                    p.accent_soft,
                                );
                            }
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(row_r.left() + 20.0, row_r.center().y),
                                    Vec2::splat(16.0),
                                ),
                                ic,
                                p.accent,
                            );
                            ui.painter().text(
                                Pos2::new(row_r.left() + 40.0, row_r.center().y),
                                Align2::LEFT_CENTER,
                                title,
                                FontId::proportional(13.5),
                                p.text_primary,
                            );
                            if resp.clicked() {
                                app.close_spotlight();
                                match cmd_id {
                                    1 => app.switch_tab(ActiveTab::Files),
                                    2 => app.switch_tab(ActiveTab::Wireless),
                                    3 => app.open_control_center(),
                                    4 => app.open_settings_subpage(0, true),
                                    5 => app.take_screenshot_now(),
                                    6 => app.open_lock_screen(),
                                    _ => app.show_shortcuts_modal = true,
                                }
                            }
                        }

                        // Matching Android Apps
                        if let Some(dev_serial) = serial {
                            let mut shown = 0usize;
                            for info in apps_list {
                                if !q.is_empty()
                                    && !info.name.to_ascii_lowercase().contains(&q)
                                    && !info.package.to_ascii_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                if shown >= 12 {
                                    break;
                                }
                                shown += 1;
                                let (row_r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 40.0),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    ui.painter().rect_filled(
                                        row_r,
                                        CornerRadius::same(12),
                                        p.accent_soft,
                                    );
                                }
                                draw_icon(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        Pos2::new(row_r.left() + 20.0, row_r.center().y),
                                        Vec2::splat(16.0),
                                    ),
                                    Icon::Package,
                                    p.success,
                                );
                                ui.painter().text(
                                    Pos2::new(row_r.left() + 40.0, row_r.center().y),
                                    Align2::LEFT_CENTER,
                                    format!("{}  ({})", info.name, info.package),
                                    FontId::proportional(13.0),
                                    p.text_primary,
                                );
                                if resp.clicked() {
                                    app.close_spotlight();
                                    app.start_app_session(
                                        &dev_serial,
                                        LaunchMode::VirtualDisplay,
                                        Some((&info.package, &info.name)),
                                        false,
                                    );
                                }
                            }
                        }
                    });
            });
        });
}

/// Interactive iOS 26 Multitasking App Switcher Deck (`#app-switcher-overlay`) managing running sessions.
pub fn render_app_switcher_overlay(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    stage_rect: Rect,
) {
    let t_anim = app.switcher_spring.value;
    if !app.switcher_open && t_anim <= 0.01 {
        return;
    }
    let lang = app.config.language;

    egui::Area::new(egui::Id::new("ios26_app_switcher_overlay"))
        .order(Order::Tooltip)
        .fixed_pos(stage_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(stage_rect.size());
            ui.set_max_size(stage_rect.size());
            ui.painter().rect_filled(
                stage_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(12, 14, 22, (195.0 * t_anim) as u8),
            );

            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                app.switcher_open = false;
                app.switcher_spring.set_target(0.0);
            }

            ui.scope_builder(egui::UiBuilder::new().max_rect(stage_rect.shrink(18.0)), |ui| {
                ui.add_space(46.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(lang, "多任务后台", "App Switcher"))
                            .size(20.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if crate::ui::widgets::studio_button(
                            ui,
                            p,
                            t(lang, "完成", "Done"),
                            None,
                            crate::ui::widgets::ButtonVariant::Primary,
                            true,
                        )
                        .clicked()
                        {
                            app.switcher_open = false;
                            app.switcher_spring.set_target(0.0);
                        }
                        if app.scrcpy.active_count() > 0 {
                            ui.add_space(6.0);
                            if crate::ui::widgets::studio_button(
                                ui,
                                p,
                                t(lang, "全部关闭", "Close All"),
                                Some(Icon::Stop),
                                crate::ui::widgets::ButtonVariant::Danger,
                                true,
                            )
                            .clicked()
                            {
                                app.stop_all_sessions();
                            }
                        }
                    });
                });
                ui.add_space(16.0);

                let snapshots = app.scrcpy.session_snapshots();
                if snapshots.is_empty() && app.demo_running.is_empty() {
                    ui.add_space(90.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(t(
                                lang,
                                "当前没有正在运行的投屏窗口\n启动虚拟屏、实体镜像或摄像头后将在此显示",
                                "No active mirroring cards\nLaunch Virtual Display, Physical Mirror, or Camera to see them here.",
                            ))
                            .size(13.5)
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 190)),
                        );
                    });
                } else {
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for sess in snapshots {
                                let (card_r, _) =
                                    ui.allocate_exact_size(Vec2::new(190.0, 310.0), Sense::hover());
                                liquid_glass::draw_glass_rect(
                                    ui.painter(),
                                    stage_rect,
                                    card_r,
                                    24.0,
                                    Some(&app.lg_cache),
                                    p.is_dark,
                                    app.config.clear_icons,
                                    app.config.reduce_transparency,
                                    None,
                                );
                                ui.painter().text(
                                    Pos2::new(card_r.left() + 14.0, card_r.top() + 20.0),
                                    Align2::LEFT_CENTER,
                                    sess.label.chars().take(16).collect::<String>(),
                                    FontId::proportional(14.0),
                                    Color32::WHITE,
                                );
                                ui.painter().text(
                                    Pos2::new(card_r.left() + 14.0, card_r.top() + 40.0),
                                    Align2::LEFT_CENTER,
                                    match sess.mode {
                                        LaunchMode::Physical => t(lang, "实体镜像", "Mirror"),
                                        LaunchMode::VirtualDisplay => t(lang, "虚拟屏", "Virtual"),
                                        LaunchMode::Camera => t(lang, "摄像头", "Camera"),
                                    },
                                    FontId::proportional(11.5),
                                    Color32::from_rgb(0x30, 0xD1, 0x58),
                                );
                                draw_icon(
                                    ui.painter(),
                                    Rect::from_center_size(card_r.center(), Vec2::splat(48.0)),
                                    match sess.mode {
                                        LaunchMode::Camera => Icon::Camera,
                                        LaunchMode::VirtualDisplay => Icon::Layers,
                                        LaunchMode::Physical => Icon::Smartphone,
                                    },
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                                );

                                let stop_r = Rect::from_center_size(
                                    Pos2::new(card_r.right() - 18.0, card_r.top() + 18.0),
                                    Vec2::splat(24.0),
                                );
                                ui.painter().circle_filled(stop_r.center(), 12.0, p.danger);
                                draw_icon(
                                    ui.painter(),
                                    Rect::from_center_size(stop_r.center(), Vec2::splat(11.0)),
                                    Icon::Close,
                                    Color32::WHITE,
                                );
                                if ui
                                    .interact(
                                        stop_r,
                                        egui::Id::new(("sw_stop", &sess.key)),
                                        Sense::click(),
                                    )
                                    .clicked()
                                {
                                    app.stop_session_by_key(&sess.key);
                                }
                                ui.add_space(12.0);
                            }
                        });
                    });
                }
            });
        });
}

/// Native iOS 26 Alert Sheet (`274px` wide, `16px` radius, stacked full-width hairline buttons).
/// Returns `Some(button_index)` when clicked or `None` if still open.
pub fn render_ios_alert(
    ctx: &egui::Context,
    p: &Palette,
    id: &str,
    title: &str,
    message: &str,
    buttons: &[(&str, bool, bool)], // (label, is_destructive, is_bold)
) -> Option<usize> {
    let mut clicked_idx = None;
    let screen = ctx.screen_rect();
    let card_w = 274.0_f32.min((screen.width() - 32.0).max(220.0));

    egui::Area::new(egui::Id::new(id))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.set_max_size(screen.size());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 140 } else { 95 }),
            );

            let btn_h = 44.0_f32;
            let header_h = if message.is_empty() { 70.0 } else { 104.0 };
            let total_h = header_h + (buttons.len() as f32) * btn_h;
            let card_rect = Rect::from_center_size(screen.center(), Vec2::new(card_w, total_h));

            ui.painter().rect_filled(
                card_rect.translate(Vec2::new(0.0, 12.0)),
                CornerRadius::same(16),
                Color32::from_rgba_unmultiplied(0, 0, 0, 48),
            );
            ui.painter()
                .rect_filled(card_rect, CornerRadius::same(16), p.menu_bg());
            ui.painter().rect_stroke(
                card_rect,
                CornerRadius::same(16),
                Stroke::new(0.8_f32, p.border),
                StrokeKind::Inside,
            );

            ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new(title).size(16.5).strong().color(p.text_primary));
                    if !message.is_empty() {
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(message).size(12.5).color(p.text_secondary),
                            )
                            .wrap(),
                        );
                    }
                    ui.add_space(12.0);
                });

                let mut btn_top = card_rect.top() + header_h;
                for (idx, &(lbl, is_destr, is_bold)) in buttons.iter().enumerate() {
                    let row_rect =
                        Rect::from_min_size(Pos2::new(card_rect.left(), btn_top), Vec2::new(card_w, btn_h));
                    ui.painter().line_segment(
                        [row_rect.left_top(), row_rect.right_top()],
                        Stroke::new(0.6_f32, p.border),
                    );
                    let resp = ui.interact(row_rect, egui::Id::new((id, idx)), Sense::click());
                    if resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        ui.painter().rect_filled(row_rect, CornerRadius::ZERO, p.surface_hover);
                    }
                    let col = if is_destr { p.danger } else { p.accent };
                    ui.painter().text(
                        row_rect.center(),
                        Align2::CENTER_CENTER,
                        lbl,
                        FontId::proportional(if is_bold { 16.0 } else { 15.5 }),
                        col,
                    );
                    if resp.clicked() {
                        clicked_idx = Some(idx);
                    }
                    btn_top += btn_h;
                }
            });
        });

    clicked_idx
}

/// Interactive Keyboard Shortcuts Cheat Sheet Modal (`Ctrl+/`).
pub fn render_shortcuts_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if !app.show_shortcuts_modal {
        return;
    }
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let card_w = 340.0_f32.min(screen.width() - 32.0);
    let card_rect = Rect::from_center_size(screen.center(), Vec2::new(card_w, 344.0));

    egui::Area::new(egui::Id::new("ios26_shortcuts_modal"))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.set_max_size(screen.size());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 115),
            );
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                app.show_shortcuts_modal = false;
            }
            if ui
                .interact(screen, egui::Id::new("sc_bg"), Sense::click())
                .clicked()
            {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !card_rect.contains(pos) {
                        app.show_shortcuts_modal = false;
                    }
                }
            }
            ui.painter()
                .rect_filled(card_rect, CornerRadius::same(22), p.surface);
            ui.painter().rect_stroke(
                card_rect,
                CornerRadius::same(22),
                Stroke::new(0.8_f32, p.border),
                StrokeKind::Inside,
            );

            ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect.shrink(18.0)), |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(lang, "键盘快捷键一览", "Keyboard Shortcuts"))
                            .size(16.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if crate::ui::widgets::studio_button(
                            ui,
                            p,
                            t(lang, "关闭", "Close"),
                            None,
                            crate::ui::widgets::ButtonVariant::Subtle,
                            true,
                        )
                        .clicked()
                        {
                            app.show_shortcuts_modal = false;
                        }
                    });
                });
                ui.add_space(10.0);
                for (keys, desc) in [
                    ("Ctrl + K", t(lang, "全局 Spotlight 搜索", "Global Spotlight Search")),
                    ("Ctrl + L", t(lang, "锁屏 / 解锁封面", "Lock / Unlock Cover Sheet")),
                    ("Ctrl + 1 / 2 / 3", t(lang, "切换 主控台 / 文件 / 无线", "Switch Deck / Files / Wireless")),
                    ("Ctrl + F", t(lang, "聚焦文件或应用搜索框", "Focus Search Field")),
                    ("Ctrl + ,", t(lang, "打开设置中心", "Open Settings")),
                    ("Ctrl + /", t(lang, "显示本快捷键说明", "Show Shortcuts Help")),
                    ("F2 / Del / Enter", t(lang, "文件管理 重命名 / 删除 / 进入", "Files: Rename / Delete / Open")),
                ] {
                    ui.horizontal(|ui| {
                        Frame::new()
                            .fill(p.surface_subtle)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(RichText::new(keys).size(11.5).strong().color(p.accent_text));
                            });
                        ui.label(RichText::new(desc).size(12.5).color(p.text_secondary));
                    });
                    ui.add_space(4.0);
                }
            });
        });
}
