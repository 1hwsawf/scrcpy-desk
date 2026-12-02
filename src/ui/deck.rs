use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::adb::{DeviceInfo, DeviceState};
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::config::LaunchMode;
use crate::scrcpy::AndroidAppInfo;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, fluent_menu_frame, fluent_menu_item, fluent_menu_separator, horizontal_divider,
    icon_action_button, segmented_chip, setting_toggle_row, sliding_mode_switch, status_pill,
    studio_button, studio_button_sized, studio_text_edit, studio_toggle, ButtonVariant,
};

pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    if app.adb_error.is_some() || app.scrcpy_error.is_some() {
        Frame::new()
            .fill(p.warning_soft)
            .stroke(Stroke::new(1.0_f32, p.warning))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(14, 9))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    draw_icon(ui.painter(), r, Icon::Warning, p.warning);
                    ui.label(
                        RichText::new("未检测到完整的 scrcpy / adb 组件，请保持便携包同级 scrcpy 文件夹完整，或点击右上角日志图标指定路径。")
                            .size(12.5)
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_button(ui, p, "检查环境", None, ButtonVariant::Secondary, true).clicked() {
                            app.switch_tab(ActiveTab::Logs);
                        }
                    });
                });
            });
        ui.add_space(10.0);
    }

    if let Some(busy) = &app.busy_label {
        Frame::new()
            .fill(p.accent_soft)
            .stroke(Stroke::new(1.0_f32, p.accent_border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(busy).size(12.5).strong().color(p.accent_text));
                });
            });
        ui.add_space(10.0);
    }

    let Some(device) = app.selected_device().cloned() else {
        render_empty_state(app, ui, p);
        return;
    };

    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let gap = 16.0;
    let hero_w = (total_w * 0.30).clamp(288.0, 332.0);
    let deck_w = (total_w - hero_w - gap).max(420.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Left Column: Balanced Clean Device Panel (Zero preview badges or refresh buttons!)
        ui.allocate_ui_with_layout(
            Vec2::new(hero_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(hero_w);
                render_hero_stage(app, ui, p, &device, hero_w, total_h);
            },
        );

        // Right Column: Camera Studio (when Camera mode selected) OR Editable VD Presets + App Grid
        ui.allocate_ui_with_layout(
            Vec2::new(deck_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(deck_w);
                if app.config.launch_mode == LaunchMode::Camera {
                    render_camera_studio(app, ui, p, &device, deck_w, total_h);
                } else {
                    ui.vertical(|ui| {
                        ui.set_width(deck_w);
                        ui.spacing_mut().item_spacing.y = 14.0;

                        render_vd_strip(app, ui, p, &device, deck_w);

                        if let Some(latest) = app.live_notifications.first().cloned() {
                            render_notification_banner(app, ui, p, &latest, deck_w);
                        }

                        let remaining_h = ui.available_height().max(260.0);
                        render_desktop_app_launcher(app, ui, p, &device, deck_w, remaining_h);
                    });
                }
            },
        );
    });

    // Theme-Adapted Custom Fluent App Context Menu
    if app.app_context_menu.is_some() {
        render_app_fluent_context_menu(app, ui.ctx(), p);
    }

    // Editable Virtual Display Preset Modal
    if app.editing_vd_preset.is_some() {
        render_edit_vd_preset_modal(app, ui.ctx(), p);
    }

    // Per-App Custom Display Parameters Modal
    if app.editing_app_override.is_some() {
        render_per_app_override_modal(app, ui.ctx(), p);
    }
}

fn render_hero_stage(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    hero_w: f32,
    hero_h: f32,
) {
    let display_name = app.device_display_name(dev);
    let is_online = dev.state == DeviceState::Online;
    let is_running = app.is_device_mirroring(&dev.serial);
    let is_recording = app.scrcpy.is_recording(&dev.serial);
    let duration = app.scrcpy.session_duration_secs(&dev.serial);
    let is_editing = app.editing_alias_serial.as_deref() == Some(dev.serial.as_str());

    let mut trigger_launch: Option<(LaunchMode, bool)> = None;
    let mut trigger_stop = false;
    let mut trigger_delete = false;
    let mut trigger_screenshot = false;

    card_frame(p).inner_margin(Margin::same(16)).show(ui, |ui| {
        let inner_w = hero_w - 34.0;
        let inner_h = (hero_h - 34.0).max(560.0);
        ui.set_width(inner_w);
        ui.set_min_height(inner_h);

        ui.vertical(|ui| {
            ui.set_width(inner_w);

            // Top Device Header (Clean single-line title + status dot + subtle edit/delete icons)
            ui.horizontal(|ui| {
                if is_editing {
                    let te = studio_text_edit(ui, p, &mut app.alias_draft, inner_w - 72.0, "设备备注名");
                    if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save_alias(app, &dev.serial);
                    }
                    if studio_button(ui, p, "保存", None, ButtonVariant::Primary, true).clicked() {
                        save_alias(app, &dev.serial);
                    }
                } else {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let dot_col = if is_recording {
                                p.danger
                            } else if is_running {
                                p.accent
                            } else if is_online {
                                p.success
                            } else {
                                p.warning
                            };
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.8, dot_col);

                            let short: String = if display_name.chars().count() > 11 {
                                format!("{}…", display_name.chars().take(10).collect::<String>())
                            } else {
                                display_name.clone()
                            };
                            ui.label(
                                RichText::new(short)
                                    .size(16.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                        });
                        let conn_sub = format!(
                            "{} · {}Hz 不限帧率 · 防多窗重音",
                            dev.connection.label(),
                            app.monitor_max_fps
                        );
                        ui.label(RichText::new(conn_sub).size(11.0).color(p.text_muted));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        ui.painter().rect(
                            dr,
                            CornerRadius::same(7),
                            if dresp.hovered() { p.danger_soft } else { p.surface_subtle },
                            Stroke::new(1.0_f32, p.border),
                            StrokeKind::Inside,
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(dr.center(), Vec2::splat(13.0)),
                            Icon::Trash,
                            if dresp.hovered() { p.danger } else { p.text_muted },
                        );
                        if dresp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if dresp.on_hover_text("断开并移除设备").clicked() {
                            trigger_delete = true;
                        }

                        let (er, eresp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        ui.painter().rect(
                            er,
                            CornerRadius::same(7),
                            if eresp.hovered() { p.accent_soft } else { p.surface_subtle },
                            Stroke::new(1.0_f32, p.border),
                            StrokeKind::Inside,
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(er.center(), Vec2::splat(13.0)),
                            Icon::Edit,
                            if eresp.hovered() { p.accent } else { p.text_muted },
                        );
                        if eresp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if eresp.on_hover_text("修改设备备注名").clicked() {
                            app.editing_alias_serial = Some(dev.serial.clone());
                            app.alias_draft = display_name.clone();
                        }
                    });
                }
            });

            ui.add_space(10.0);
            horizontal_divider(ui, p);
            ui.add_space(10.0);

            // Pure, Uncluttered Live Phone / VD / Camera Preview Stage
            // (NO 10s badge, NO refresh button, NO bottom caption — silent 10s update + black-screen guard!)
            let bottom_block_h = 210.0;
            let well_h = (inner_h - 68.0 - bottom_block_h).clamp(240.0, 340.0);
            let (well_rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, well_h), Sense::hover());
            let tex_id = app.preview_textures.get(&dev.serial).map(|t| (t.id(), t.size_vec2()));
            paint_clean_hero_preview(
                ui,
                p,
                well_rect,
                app.config.launch_mode,
                is_running,
                duration,
                dev,
                &app.config.virtual_display,
                &app.config.camera,
                tex_id,
            );

            ui.add_space(12.0);

            // Aligned 2×3 Device Spec Grid (`1.0 : 1.24 : 1.0` ratio so LAN IP displays completely!)
            let cell_gap = 6.0;
            let unit = (inner_w - cell_gap * 2.0) / 3.24;
            let w1 = unit;
            let w2 = unit * 1.24;
            let w3 = inner_w - cell_gap * 2.0 - w1 - w2;

            let model_txt = if dev.model.is_empty() { "未知型号" } else { &dev.model };
            let ver_txt = if dev.android_version.is_empty() { "—" } else { &dev.android_version };
            let ssid_txt = dev.wifi_ssid.as_deref().unwrap_or("USB / 未获取");
            let ip_txt = dev.wifi_ip.as_deref().unwrap_or("—");
            let res_txt = if dev.resolution.is_empty() { "—" } else { &dev.resolution };
            let (bat_txt, bat_col) = match dev.battery_level {
                Some(lvl) => (
                    if dev.is_charging {
                        format!("{}% 充电", lvl)
                    } else {
                        format!("{}%", lvl)
                    },
                    if lvl <= 20 { p.danger } else { p.success },
                ),
                None => ("—".to_string(), p.text_muted),
            };

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = cell_gap;
                info_tile(ui, p, w1, "设备型号", model_txt, p.text_primary);
                info_tile(ui, p, w2, "系统版本", ver_txt, p.text_primary);
                info_tile(ui, p, w3, "当前电量", &bat_txt, bat_col);
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = cell_gap;
                info_tile(ui, p, w1, "Wi-Fi", ssid_txt, p.text_primary);
                info_tile(ui, p, w2, "局域网 IP", ip_txt, p.text_primary);
                info_tile(ui, p, w3, "屏幕分辨率", res_txt, p.text_primary);
            });

            ui.add_space(12.0);

            // 3-Way Sliding Mode Switch (`实体主屏 | 虚拟屏 | 摄像头`)
            if sliding_mode_switch(ui, p, &mut app.config.launch_mode, inner_w) {
                app.save_config();
            }

            ui.add_space(10.0);

            // Primary Launch + Quick Record + Quick Screenshot Row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let show_extra_btns = app.config.launch_mode != LaunchMode::Camera;
                let main_w = if show_extra_btns { inner_w - 78.0 } else { inner_w };

                if is_running {
                    let stop_lbl = if let Some(sec) = duration {
                        format!("停止会话 ({:02}:{:02})", sec / 60, sec % 60)
                    } else {
                        "停止当前会话".to_string()
                    };
                    if studio_button_sized(
                        ui,
                        p,
                        &stop_lbl,
                        Some(Icon::Stop),
                        ButtonVariant::Danger,
                        true,
                        Some(main_w),
                        42.0,
                    )
                    .clicked()
                    {
                        trigger_stop = true;
                    }
                } else {
                    let (cta_label, cta_icon) = match app.config.launch_mode {
                        LaunchMode::Physical => ("启动实体主屏", Icon::Play),
                        LaunchMode::VirtualDisplay => ("启动虚拟显示器", Icon::Monitor),
                        LaunchMode::Camera => ("启动摄像头画面", Icon::Camera),
                    };
                    if studio_button_sized(
                        ui,
                        p,
                        cta_label,
                        Some(cta_icon),
                        ButtonVariant::Primary,
                        is_online,
                        Some(main_w),
                        42.0,
                    )
                    .clicked()
                    {
                        trigger_launch = Some((app.config.launch_mode, false));
                    }
                }

                if show_extra_btns {
                    if icon_action_button(
                        ui,
                        p,
                        Icon::Record,
                        "投屏并同步录屏",
                        false,
                        false,
                        is_online && !is_running,
                    )
                    .clicked()
                    {
                        trigger_launch = Some((app.config.launch_mode, true));
                    }
                    if icon_action_button(ui, p, Icon::Camera, "快速截屏保存", false, false, is_online)
                        .clicked()
                    {
                        trigger_screenshot = true;
                    }
                }
            });
        });
    });

    if let Some((mode, rec)) = trigger_launch {
        app.start_session(&dev.serial, mode, rec);
    }
    if trigger_stop {
        app.stop_mirror(&dev.serial);
    }
    if trigger_delete {
        app.remove_or_disconnect_device(&dev.serial);
    }
    if trigger_screenshot {
        app.take_screenshot(&dev.serial);
    }
}

fn info_tile(ui: &mut Ui, p: &Palette, width: f32, label: &str, value: &str, val_color: Color32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        p.surface_subtle,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.top() + 13.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.0),
        p.text_muted,
    );
    let max_chars = if width >= 108.0 { 15 } else { 11 };
    let truncated: String = if value.chars().count() > max_chars {
        format!("{}…", value.chars().take(max_chars - 1).collect::<String>())
    } else {
        value.to_string()
    };
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        &truncated,
        FontId::proportional(11.0),
        val_color,
    );
    if value.chars().count() > max_chars {
        resp.on_hover_text(value);
    }
}

/// Pure, uncluttered Device Preview Stage (NO 10s badge, NO refresh button, NO bottom caption).
#[allow(clippy::too_many_arguments)]
fn paint_clean_hero_preview(
    ui: &mut Ui,
    p: &Palette,
    well_rect: Rect,
    mode: LaunchMode,
    is_running: bool,
    duration: Option<u64>,
    dev: &DeviceInfo,
    vd: &crate::config::VirtualDisplayOptions,
    cam: &crate::config::CameraOptions,
    live_texture: Option<(egui::TextureId, Vec2)>,
) {
    let painter = ui.painter();

    painter.rect(
        well_rect,
        CornerRadius::same(14),
        p.surface_subtle,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    if mode == LaunchMode::Camera {
        let center = Pos2::new(well_rect.center().x, well_rect.center().y - 18.0);
        painter.circle(
            center,
            64.0,
            Color32::from_rgb(0x0F, 0x17, 0x2A),
            Stroke::new(5.0_f32, Color32::from_rgb(0x1E, 0x29, 0x3B)),
        );
        painter.circle_filled(center, 46.0, Color32::from_rgb(0x1E, 0x3A, 0x8A));
        painter.circle_filled(center, 22.0, Color32::from_rgb(0x0B, 0x11, 0x20));
        painter.circle_filled(
            Pos2::new(center.x - 8.0, center.y - 8.0),
            6.5,
            Color32::from_rgba_unmultiplied(147, 197, 253, 190),
        );

        let line1 = format!("{} · {}", cam.facing_label(), cam.size_label());
        let line2 = format!(
            "{} · {} Mbps · {}",
            if cam.fps > 0 {
                format!("{} FPS", cam.fps)
            } else {
                "默认帧率".to_string()
            },
            cam.bit_rate_mbps,
            if cam.enable_mic { "麦克风开" } else { "静音" }
        );
        painter.text(
            Pos2::new(well_rect.center().x, center.y + 84.0),
            Align2::CENTER_CENTER,
            line1,
            FontId::proportional(12.5),
            p.text_primary,
        );
        painter.text(
            Pos2::new(well_rect.center().x, center.y + 104.0),
            Align2::CENTER_CENTER,
            line2,
            FontId::proportional(11.0),
            p.text_muted,
        );
        return;
    }

    let target = if mode == LaunchMode::VirtualDisplay { 1.0 } else { 0.0 };
    let t = ui
        .ctx()
        .animate_value_with_time(ui.id().with("hero_morph_v4"), target, 0.26);

    let time = ui.input(|i| i.time) as f32;
    let pulse = if is_running {
        0.5 + 0.5 * (time * 3.0).sin()
    } else {
        0.0
    };

    let max_phone_h = (well_rect.height() - 32.0).clamp(188.0, 258.0);
    let phone_w = max_phone_h * 0.50;
    let frame_w = egui::lerp(phone_w..=236.0_f32.min(well_rect.width() - 28.0), t);
    let frame_h = egui::lerp(max_phone_h..=142.0, t);
    let frame_center = Pos2::new(well_rect.center().x, well_rect.center().y - t * 6.0);
    let device_rect = Rect::from_center_size(frame_center, Vec2::new(frame_w, frame_h));

    if is_running {
        let halo_rect = device_rect.expand(4.0 + pulse * 4.0);
        let alpha = (35.0 + pulse * 45.0) as u8;
        let halo_color =
            Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), alpha);
        painter.rect_stroke(
            halo_rect,
            CornerRadius::same(20),
            Stroke::new(2.0_f32, halo_color),
            StrokeKind::Outside,
        );
    }

    let bezel_color = if p.is_dark {
        Color32::from_rgb(0x33, 0x41, 0x55)
    } else {
        Color32::from_rgb(0x1E, 0x29, 0x3B)
    };
    let screen_bg = Color32::from_rgb(0x0F, 0x17, 0x2A);
    let corner_r = egui::lerp(20.0..=12.0, t) as u8;

    painter.rect(
        device_rect,
        CornerRadius::same(corner_r),
        screen_bg,
        Stroke::new(3.5_f32, bezel_color),
        StrokeKind::Inside,
    );

    if t > 0.15 {
        let stand_alpha = (((t - 0.15) / 0.85).clamp(0.0, 1.0) * 255.0) as u8;
        let stand_color = if p.is_dark {
            Color32::from_rgba_unmultiplied(71, 85, 105, stand_alpha)
        } else {
            Color32::from_rgba_unmultiplied(148, 163, 184, stand_alpha)
        };
        let neck = Rect::from_center_size(
            Pos2::new(frame_center.x, device_rect.bottom() + 7.0),
            Vec2::new(14.0, 12.0),
        );
        painter.rect_filled(neck, CornerRadius::same(2), stand_color);
        let base = Rect::from_center_size(
            Pos2::new(frame_center.x, device_rect.bottom() + 14.0),
            Vec2::new(60.0 * t, 6.0),
        );
        painter.rect_filled(base, CornerRadius::same(3), stand_color);
    }

    let inner = device_rect.shrink(4.5);
    if t < 0.5 {
        let alpha = ((1.0 - t * 2.0).clamp(0.0, 1.0) * 255.0) as u8;
        if let Some((tex_id, _)) = live_texture {
            painter.image(
                tex_id,
                inner,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            );
        } else {
            // Clean minimalist lockscreen wallpaper placeholder until first screenshot arrives
            let grad_top = Color32::from_rgba_unmultiplied(29, 78, 216, alpha);
            painter.rect_filled(inner, CornerRadius::same(14), grad_top);
            let notch = Rect::from_center_size(
                Pos2::new(inner.center().x, inner.top() + 10.0),
                Vec2::new(30.0, 4.0),
            );
            painter.rect_filled(
                notch,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(255, 255, 255, (alpha as f32 * 0.35) as u8),
            );
            let now_str = chrono::Local::now().format("%H:%M").to_string();
            painter.text(
                Pos2::new(inner.center().x, inner.top() + 44.0),
                Align2::CENTER_CENTER,
                now_str,
                FontId::proportional(21.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            );
            let sub = if !dev.resolution.is_empty() {
                dev.resolution.as_str()
            } else {
                "就绪"
            };
            painter.text(
                Pos2::new(inner.center().x, inner.top() + 66.0),
                Align2::CENTER_CENTER,
                sub,
                FontId::monospace(9.5),
                Color32::from_rgba_unmultiplied(226, 232, 240, (alpha as f32 * 0.8) as u8),
            );
        }
    } else {
        let alpha = (((t - 0.5) * 2.0).clamp(0.0, 1.0) * 255.0) as u8;
        let fg = Color32::from_rgba_unmultiplied(226, 232, 240, alpha);
        let muted = Color32::from_rgba_unmultiplied(148, 163, 184, alpha);
        let accent_tile = Color32::from_rgba_unmultiplied(59, 130, 246, (alpha as f32 * 0.24) as u8);
        let accent_stroke = Color32::from_rgba_unmultiplied(96, 165, 250, (alpha as f32 * 0.55) as u8);

        let spec_str = vd
            .active_preset()
            .scrcpy_spec()
            .unwrap_or_else(|| "Native".to_string());
        painter.text(
            Pos2::new(inner.left() + 8.0, inner.top() + 10.0),
            Align2::LEFT_CENTER,
            format!("Virtual · {}", spec_str),
            FontId::monospace(9.5),
            muted,
        );
        let labels = ["独立桌面", "双击App", "本地输入"];
        let tile_w = 60.0;
        let tile_h = 42.0;
        let spacing = 8.0;
        let start_x = inner.center().x - (tile_w * 3.0 + spacing * 2.0) * 0.5;
        for (idx, lbl) in labels.iter().enumerate() {
            let tr = Rect::from_min_size(
                Pos2::new(start_x + idx as f32 * (tile_w + spacing), inner.center().y - 16.0),
                Vec2::new(tile_w, tile_h),
            );
            painter.rect(
                tr,
                CornerRadius::same(9),
                accent_tile,
                Stroke::new(1.0_f32, accent_stroke),
                StrokeKind::Inside,
            );
            painter.text(tr.center(), Align2::CENTER_CENTER, *lbl, FontId::proportional(10.5), fg);
        }
        if let Some(sec) = duration {
            painter.text(
                Pos2::new(inner.right() - 8.0, inner.bottom() - 8.0),
                Align2::RIGHT_CENTER,
                format!("LIVE {:02}:{:02}", sec / 60, sec % 60),
                FontId::monospace(9.5),
                Color32::from_rgba_unmultiplied(52, 211, 153, alpha),
            );
        }
    }
}

/// Camera Display Mode Configuration Panel (Android 12+ `--video-source=camera` + `--audio-source=mic`).
fn render_camera_studio(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    deck_w: f32,
    height: f32,
) {
    let mut dirty = false;
    let live_fps = app.live_fps.get(&dev.serial).copied();

    card_frame(p).inner_margin(Margin::same(20)).show(ui, |ui| {
        let inner_w = deck_w - 42.0;
        ui.set_width(inner_w);
        ui.set_min_height((height - 42.0).max(540.0));

        ui.vertical(|ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 16.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("摄像头画面与收音配置")
                        .size(15.5)
                        .strong()
                        .color(p.text_primary),
                );
                status_pill(ui, "Android 12+", p.accent_text, p.accent_soft, false);
                if app.config.virtual_display.show_live_fps {
                    if let Some(fps) = live_fps {
                        status_pill(ui, &format!("LIVE · {} FPS", fps), p.success, p.success_soft, true);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("--video-source=camera")
                            .monospace()
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });
            });

            horizontal_divider(ui, p);

            // Facing selector
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 7.0;
                ui.label(RichText::new("摄像头方向（--camera-facing）").size(12.5).strong().color(p.text_secondary));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                    for &(val, lbl) in &[
                        ("back", "后置摄像头 (Back)"),
                        ("front", "前置摄像头 (Front)"),
                        ("external", "外置摄像头 (External)"),
                    ] {
                        if segmented_chip(ui, p, lbl, app.config.camera.facing == val).clicked() {
                            app.config.camera.facing = val.to_string();
                            dirty = true;
                        }
                    }
                });
            });

            // Resolution selector (`--camera-size`)
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 7.0;
                ui.label(RichText::new("摄像头分辨率（--camera-size）").size(12.5).strong().color(p.text_secondary));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                    for &(val, lbl) in &[
                        ("", "默认最高"),
                        ("1280x720", "1280×720"),
                        ("1920x1080", "1920×1080"),
                        ("2560x1440", "2560×1440"),
                        ("3840x2160", "3840×2160 (4K)"),
                    ] {
                        if segmented_chip(ui, p, lbl, app.config.camera.size == val).clicked() {
                            app.config.camera.size = val.to_string();
                            dirty = true;
                        }
                    }
                });
            });

            // Bitrate & FPS side-by-side
            ui.horizontal_top(|ui| {
                let half_w = (inner_w - 20.0) * 0.5;
                ui.allocate_ui_with_layout(
                    Vec2::new(half_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;
                        ui.label(RichText::new("视频码率（--video-bit-rate）").size(12.5).strong().color(p.text_secondary));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(7.0);
                            for &(mbps, lbl) in &[(4, "4M"), (8, "8M"), (12, "12M"), (16, "16M"), (24, "24M")] {
                                if segmented_chip(ui, p, lbl, app.config.camera.bit_rate_mbps == mbps).clicked() {
                                    app.config.camera.bit_rate_mbps = mbps;
                                    dirty = true;
                                }
                            }
                        });
                    },
                );
                ui.add_space(20.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(half_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;
                        ui.label(RichText::new("摄像头帧率（--camera-fps）").size(12.5).strong().color(p.text_secondary));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(7.0);
                            for &(fps, lbl) in &[(0, "默认"), (30, "30 FPS"), (60, "60 FPS"), (120, "120 FPS")] {
                                if segmented_chip(ui, p, lbl, app.config.camera.fps == fps).clicked() {
                                    app.config.camera.fps = fps;
                                    dirty = true;
                                }
                            }
                        });
                    },
                );
            });

            // Microphone Capture Toggle Card
            Frame::new()
                .fill(p.surface_subtle)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(16, 13))
                .show(ui, |ui| {
                    ui.set_width(inner_w - 34.0);
                    if setting_toggle_row(
                        ui,
                        p,
                        "采集手机麦克风声音（--audio-source=mic）",
                        "开启后同步将手机麦克风人声传输到电脑，关闭则追加 --no-audio 静音",
                        &mut app.config.camera.enable_mic,
                    ) {
                        dirty = true;
                    }
                });

            // Live FPS toggle also mirrored cleanly here
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if studio_toggle(ui, p, &mut app.config.virtual_display.show_live_fps).changed() {
                    dirty = true;
                }
                ui.label(RichText::new("显示实时帧率（--print-fps）").size(12.5).color(p.text_secondary));
            });
        });
    });

    if dirty {
        app.save_config();
    }
}

/// Top Right Card: Editable & Persistent Virtual Display Presets + Single-Row Toggles (Default Hidden Decorations + Live FPS).
fn render_vd_strip(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    deck_w: f32,
) {
    let mut dirty = false;
    let mut open_edit_idx: Option<usize> = None;
    let live_fps = app.live_fps.get(&dev.serial).copied();

    card_frame(p).inner_margin(Margin::symmetric(18, 14)).show(ui, |ui| {
        let inner_w = deck_w - 38.0;
        ui.set_width(inner_w);
        ui.vertical(|ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 10.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("虚拟显示器预设")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("点击右上角图标可修改并保存分辨率与 DPI")
                        .size(11.5)
                        .color(p.text_muted),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.config.virtual_display.show_live_fps {
                        if let Some(fps) = live_fps {
                            status_pill(
                                ui,
                                &format!("LIVE · {} FPS", fps),
                                p.success,
                                p.success_soft,
                                true,
                            );
                        } else {
                            status_pill(ui, "实时帧率已开启", p.accent_text, p.accent_soft, false);
                        }
                    }
                });
            });

            // 4 Editable Preset Cards
            let presets = app.config.virtual_display.presets.clone();
            let count = presets.len().max(1);
            let gap = 9.0;
            let tile_w = ((inner_w - gap * (count as f32 - 1.0)) / count as f32).max(115.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (idx, preset) in presets.iter().enumerate() {
                    let selected = app.config.virtual_display.selected_preset == idx;
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(tile_w, 52.0), Sense::hover());

                    // Register background card FIRST, then corner edit button SECOND so edit_resp
                    // sits ON TOP in egui's hit-test stack and NEVER gets swallowed by card_resp!
                    let card_resp = ui.interact(
                        rect,
                        ui.id().with(("vd_preset_card", idx)),
                        Sense::click(),
                    );
                    let edit_rect = Rect::from_min_size(
                        Pos2::new(rect.right() - 28.0, rect.top() + 6.0),
                        Vec2::splat(22.0),
                    );
                    let edit_resp = ui.interact(
                        edit_rect,
                        ui.id().with(("vd_preset_edit", idx)),
                        Sense::click(),
                    );

                    let bg = if selected {
                        p.accent_soft
                    } else if card_resp.hovered() {
                        p.surface_hover
                    } else {
                        p.surface_subtle
                    };
                    let border = if selected {
                        p.accent_border
                    } else if card_resp.hovered() {
                        p.border_strong
                    } else {
                        p.border
                    };

                    ui.painter().rect(
                        rect,
                        CornerRadius::same(11),
                        bg,
                        Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 11.0, rect.top() + 17.0),
                        Align2::LEFT_CENTER,
                        &preset.name,
                        FontId::proportional(12.5),
                        if selected { p.accent_text } else { p.text_primary },
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 11.0, rect.top() + 36.0),
                        Align2::LEFT_CENTER,
                        preset.spec_label(),
                        FontId::monospace(10.5),
                        p.text_muted,
                    );

                    // Corner edit pencil button (drawn on top with clear hover highlight)
                    ui.painter().rect(
                        edit_rect,
                        CornerRadius::same(6),
                        if edit_resp.hovered() { p.accent_soft } else { p.surface },
                        Stroke::new(1.0_f32, if selected || edit_resp.hovered() { p.accent_border } else { p.border }),
                        StrokeKind::Inside,
                    );
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(edit_rect.center(), Vec2::splat(11.5)),
                        Icon::Edit,
                        if selected || edit_resp.hovered() { p.accent_text } else { p.text_muted },
                    );

                    if edit_resp.hovered() || card_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if edit_resp.on_hover_text("修改并保存该预设分辨率/DPI").clicked()
                        || card_resp.double_clicked()
                    {
                        open_edit_idx = Some(idx);
                    } else if card_resp.clicked() {
                        app.config.virtual_display.selected_preset = idx;
                        dirty = true;
                    }
                }
            });

            horizontal_divider(ui, p);

            // Clean Single-Row Toggles: Flex | IME | Keep Content | Hide System Decorations (Default ON) | Live FPS!
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(14.0, 6.0);
                if compact_inline_toggle(ui, p, "窗口拉伸 Flex", &mut app.config.virtual_display.flex_display) {
                    dirty = true;
                }
                if compact_inline_toggle(ui, p, "本地输入法", &mut app.config.virtual_display.ime_local) {
                    dirty = true;
                }
                if compact_inline_toggle(ui, p, "关闭保留回主屏", &mut app.config.virtual_display.keep_content_on_close) {
                    dirty = true;
                }
                if compact_inline_toggle(ui, p, "隐藏系统装饰栏", &mut app.config.virtual_display.no_system_decorations) {
                    dirty = true;
                }
                if compact_inline_toggle(ui, p, "显示实时帧率", &mut app.config.virtual_display.show_live_fps) {
                    dirty = true;
                }
            });
        });
    });

    if let Some(idx) = open_edit_idx {
        if let Some(pr) = app.config.virtual_display.presets.get(idx) {
            app.editing_vd_preset = Some((
                idx,
                pr.name.clone(),
                pr.width.to_string(),
                pr.height.to_string(),
                pr.dpi.to_string(),
            ));
        }
    }

    if dirty {
        app.save_config();
    }
}

fn compact_inline_toggle(ui: &mut Ui, p: &Palette, label: &str, val: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if studio_toggle(ui, p, val).changed() {
            changed = true;
        }
        ui.label(RichText::new(label).size(12.0).color(p.text_secondary));
    });
    changed
}

fn render_notification_banner(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    notif: &crate::app::NotificationCard,
    deck_w: f32,
) {
    let mut trigger_open_vd = false;
    let mut trigger_dismiss = false;

    Frame::new()
        .fill(p.accent_soft)
        .stroke(Stroke::new(1.0_f32, p.accent_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_width(deck_w - 30.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                draw_icon(ui.painter(), r, Icon::Bell, p.accent);
                let text = format!(
                    "手机通知 · {} · {}：{}",
                    notif.app_name, notif.title, notif.text
                );
                let short: String = if text.chars().count() > 54 {
                    format!("{}…", text.chars().take(53).collect::<String>())
                } else {
                    text
                };
                ui.label(RichText::new(short).size(12.0).strong().color(p.accent_text));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (xr, xresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(xr.center(), Vec2::splat(12.0)),
                        Icon::Close,
                        p.text_muted,
                    );
                    if xresp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if xresp.clicked() {
                        trigger_dismiss = true;
                    }
                    if studio_button(ui, p, "虚拟屏打开", Some(Icon::Monitor), ButtonVariant::Primary, true).clicked() {
                        trigger_open_vd = true;
                    }
                });
            });
        });

    if trigger_open_vd {
        app.start_app_session(
            &notif.serial,
            LaunchMode::VirtualDisplay,
            Some((&notif.package, &notif.app_name)),
            false,
        );
    }
    if trigger_dismiss {
        app.live_notifications.clear();
    }
}

/// Desktop-Style App Launcher Grid with Real Extracted & Cached Icons + Theme-Adapted Fluent Context Menu!
fn render_desktop_app_launcher(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    deck_w: f32,
    height: f32,
) {
    let is_online = dev.state == DeviceState::Online;
    let mut launch_vd: Option<AndroidAppInfo> = None;
    let mut open_ctx: Option<(Pos2, AndroidAppInfo)> = None;
    let mut trigger_reload = false;

    card_frame(p).inner_margin(Margin::symmetric(18, 15)).show(ui, |ui| {
        let inner_w = deck_w - 38.0;
        ui.set_width(inner_w);
        ui.set_min_height((height - 32.0).max(260.0));

        ui.vertical(|ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 10.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("应用列表")
                        .size(14.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("自动提取手机真实图标并本地缓存 · 双击启动")
                        .size(11.5)
                        .color(p.text_muted),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if icon_action_button(
                        ui,
                        p,
                        Icon::Refresh,
                        "重新读取手机中文应用列表",
                        false,
                        false,
                        is_online && !app.loading_apps,
                    )
                    .clicked()
                    {
                        trigger_reload = true;
                    }
                    if segmented_chip(ui, p, "常用 App", app.managing_favorites)
                        .on_hover_text("管理 / 添加 / 替换小屏与托盘常用 App")
                        .clicked()
                    {
                        app.managing_favorites = true;
                        app.replacing_favorite_slot = None;
                    }
                    if segmented_chip(ui, p, "全部", app.app_show_system).clicked() {
                        app.app_show_system = true;
                    }
                    if segmented_chip(ui, p, "用户", !app.app_show_system).clicked() {
                        app.app_show_system = false;
                    }
                    studio_text_edit(ui, p, &mut app.app_search_filter, 146.0, "搜索中文名 / 包名…");
                });
            });

            let filter = app.app_search_filter.trim().to_ascii_lowercase();
            let apps = app
                .device_apps
                .get(&dev.serial)
                .cloned()
                .unwrap_or_default();

            let filtered: Vec<AndroidAppInfo> = apps
                .into_iter()
                .filter(|a| app.app_show_system || !a.is_system)
                .filter(|a| {
                    filter.is_empty()
                        || a.name.to_ascii_lowercase().contains(&filter)
                        || a.package.to_ascii_lowercase().contains(&filter)
                })
                .collect();

            let grid_h = (height - 98.0).max(180.0);
            egui::ScrollArea::vertical()
                .id_salt("desktop_apps_grid_v4")
                .max_height(grid_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if app.loading_apps {
                        ui.add_space(24.0);
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("正在读取手机应用中文名称…").size(12.5).color(p.text_secondary));
                        });
                    } else if filtered.is_empty() {
                        ui.add_space(24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("暂未读取到应用列表，点击右上角刷新按钮立即加载")
                                    .size(12.5)
                                    .color(p.text_muted),
                            );
                        });
                    } else {
                        // Balanced 7-column desktop icon grid matching approved v4 mockup
                        let cols = ((inner_w / 108.0).floor() as usize).clamp(5, 8);
                        let gap = 8.0;
                        let tile_w = ((inner_w - 10.0 - gap * (cols as f32 - 1.0)) / cols as f32).max(84.0);
                        let tile_h = 84.0;

                        ui.spacing_mut().item_spacing = Vec2::splat(gap);
                        for chunk in filtered.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for app_info in chunk {
                                    // Trigger lazy background icon extraction + disk caching for visible apps!
                                    if is_online {
                                        app.request_app_icon(&dev.serial, &app_info.package);
                                    }

                                    let has_custom =
                                        app.config.app_overrides.contains_key(&app_info.package);
                                    let is_pinned = app
                                        .config
                                        .pinned_tray_apps
                                        .iter()
                                        .any(|x| x.package == app_info.package);
                                    let is_ctx_target = app
                                        .app_context_menu
                                        .as_ref()
                                        .is_some_and(|(_, _, a)| a.package == app_info.package);

                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(tile_w, tile_h),
                                        Sense::click(),
                                    );
                                    let hover_t = ui
                                        .ctx()
                                        .animate_bool_responsive(resp.id.with("hov"), resp.hovered() || is_ctx_target);

                                    let bg = if hover_t > 0.01 {
                                        Color32::from_rgba_unmultiplied(
                                            p.accent_soft.r(),
                                            p.accent_soft.g(),
                                            p.accent_soft.b(),
                                            (hover_t * 245.0) as u8,
                                        )
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let border = if hover_t > 0.01 {
                                        Color32::from_rgba_unmultiplied(
                                            p.accent_border.r(),
                                            p.accent_border.g(),
                                            p.accent_border.b(),
                                            (hover_t * 220.0) as u8,
                                        )
                                    } else {
                                        Color32::TRANSPARENT
                                    };

                                    let press_y = if resp.is_pointer_button_down_on() { 1.4 } else { 0.0 };
                                    let draw_rect = rect.translate(Vec2::new(0.0, press_y));

                                    ui.painter().rect(
                                        draw_rect,
                                        CornerRadius::same(11),
                                        bg,
                                        Stroke::new(1.0_f32, border),
                                        StrokeKind::Inside,
                                    );

                                    // 44×44 squircle icon: Real cached Android APK icon if extracted, brand fallback otherwise
                                    let ic_rect = Rect::from_center_size(
                                        Pos2::new(draw_rect.center().x, draw_rect.top() + 30.0),
                                        Vec2::splat(44.0),
                                    );
                                    if let Some(tex) = app.app_icons.get(&app_info.package) {
                                        ui.painter().image(
                                            tex.id(),
                                            ic_rect,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        let (icon_bg, glyph) = app_brand_visual(&app_info.name, &app_info.package);
                                        ui.painter().rect_filled(ic_rect, CornerRadius::same(12), icon_bg);
                                        ui.painter().text(
                                            ic_rect.center(),
                                            Align2::CENTER_CENTER,
                                            &glyph,
                                            FontId::proportional(17.0),
                                            Color32::WHITE,
                                        );
                                    }

                                    if has_custom {
                                        ui.painter().circle_filled(
                                            Pos2::new(ic_rect.right() - 2.0, ic_rect.top() + 2.0),
                                            4.0,
                                            p.accent,
                                        );
                                    }
                                    if is_pinned {
                                        ui.painter().circle_filled(
                                            Pos2::new(ic_rect.left() + 2.0, ic_rect.top() + 2.0),
                                            3.8,
                                            p.success,
                                        );
                                    }

                                    let short_name: String = if app_info.name.chars().count() > 6 {
                                        format!("{}…", app_info.name.chars().take(5).collect::<String>())
                                    } else {
                                        app_info.name.clone()
                                    };
                                    ui.painter().text(
                                        Pos2::new(draw_rect.center().x, draw_rect.bottom() - 14.0),
                                        Align2::CENTER_CENTER,
                                        &short_name,
                                        FontId::proportional(11.5),
                                        p.text_primary,
                                    );

                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if resp.double_clicked() && is_online {
                                        launch_vd = Some(app_info.clone());
                                    }
                                    if resp.secondary_clicked() {
                                        let pos = ui
                                            .ctx()
                                            .pointer_interact_pos()
                                            .unwrap_or(draw_rect.right_bottom());
                                        open_ctx = Some((pos, app_info.clone()));
                                    }

                                    let tip = format!("{}\n{}", app_info.name, app_info.package);
                                    resp.on_hover_text(tip);
                                }
                            });
                        }
                    }
                });
        });
    });

    if let Some(a) = launch_vd {
        app.start_app_session(&dev.serial, LaunchMode::VirtualDisplay, Some((&a.package, &a.name)), false);
    }
    if let Some((pos, a)) = open_ctx {
        app.close_all_context_menus();
        app.app_context_menu = Some((pos, dev.serial.clone(), a));
    }
    if trigger_reload {
        app.load_device_apps(&dev.serial);
    }
}

/// Redesigned, Light/Dark Theme-Adapted Fluent Context Menu for App Icons!
fn render_app_fluent_context_menu(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some((pos, serial, app_info)) = app.app_context_menu.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    let menu_w = 236.0;
    let menu_h = 286.0;
    let clamped = Pos2::new(
        pos.x.min(screen.right() - menu_w - 22.0).max(8.0),
        pos.y.min(screen.bottom() - menu_h - 14.0).max(8.0),
    );

    let is_pinned = app
        .config
        .pinned_tray_apps
        .iter()
        .any(|x| x.package == app_info.package);
    let has_custom = app.config.app_overrides.contains_key(&app_info.package);
    let cached_tex = app.app_icons.get(&app_info.package).cloned();

    enum MenuAct {
        LaunchVd,
        LaunchPhys,
        Shortcut,
        EditParams,
        TogglePin,
        ManageFavs,
        CopyPkg,
        Close,
    }
    let mut act: Option<MenuAct> = None;

    let area_resp = egui::Area::new(egui::Id::new("app_fluent_ctx_menu_v5"))
        .order(Order::Foreground)
        .fixed_pos(clamped)
        .show(ctx, |ui| {
            fluent_menu_frame(p).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;

                    // Rich Header with Real Icon + Chinese Name + Package
                    Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 9.0;
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                            if let Some(tex) = &cached_tex {
                                ui.painter().image(
                                    tex.id(),
                                    ir,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                let (bg, glyph) = app_brand_visual(&app_info.name, &app_info.package);
                                ui.painter().rect_filled(ir, CornerRadius::same(7), bg);
                                ui.painter().text(ir.center(), Align2::CENTER_CENTER, &glyph, FontId::proportional(13.0), Color32::WHITE);
                            }
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(RichText::new(&app_info.name).size(12.5).strong().color(p.text_primary));
                                let short_pkg: String = if app_info.package.len() > 26 {
                                    format!("{}…", &app_info.package[..25])
                                } else {
                                    app_info.package.clone()
                                };
                                ui.label(RichText::new(short_pkg).monospace().size(10.0).color(p.text_muted));
                            });
                        });
                    });

                    fluent_menu_separator(ui, p, menu_w);

                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Monitor), "虚拟显示器中启动", "双击", true, false).clicked() {
                        act = Some(MenuAct::LaunchVd);
                    }
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Smartphone), "实体主屏中启动", "", false, false).clicked() {
                        act = Some(MenuAct::LaunchPhys);
                    }

                    fluent_menu_separator(ui, p, menu_w);

                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Plus), "创建桌面快捷方式", ".lnk", false, false).clicked() {
                        act = Some(MenuAct::Shortcut);
                    }
                    let param_hint = if has_custom { "已自定义" } else { "" };
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Sliders), "自定义画面参数…", param_hint, false, false).clicked() {
                        act = Some(MenuAct::EditParams);
                    }
                    let (pin_lbl, pin_hint) = if is_pinned {
                        ("从常用 App 移除", "已添加")
                    } else {
                        ("添加到常用 App", "小屏/托盘")
                    };
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Bookmark), pin_lbl, pin_hint, false, false).clicked() {
                        act = Some(MenuAct::TogglePin);
                    }
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Edit), "管理 / 替换常用 App…", "", false, false).clicked() {
                        act = Some(MenuAct::ManageFavs);
                    }

                    fluent_menu_separator(ui, p, menu_w);

                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Copy), "复制应用包名", "", false, false).clicked() {
                        act = Some(MenuAct::CopyPkg);
                    }
                });
            });
        })
        .response;

    if act.is_none()
        && ctx.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || (i.pointer.any_click()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pt| !area_resp.rect.contains(pt)))
        })
    {
        act = Some(MenuAct::Close);
    }

    if let Some(a) = act {
        app.app_context_menu = None;
        match a {
            MenuAct::LaunchVd => {
                app.start_app_session(&serial, LaunchMode::VirtualDisplay, Some((&app_info.package, &app_info.name)), false);
            }
            MenuAct::LaunchPhys => {
                app.start_app_session(&serial, LaunchMode::Physical, Some((&app_info.package, &app_info.name)), false);
            }
            MenuAct::Shortcut => {
                app.create_app_desktop_shortcut(&serial, &app_info);
            }
            MenuAct::EditParams => {
                let current = app
                    .config
                    .app_overrides
                    .get(&app_info.package)
                    .cloned()
                    .unwrap_or_default();
                app.editing_app_override = Some((app_info.package, app_info.name, current));
            }
            MenuAct::TogglePin => {
                let added = app.config.toggle_pinned_tray_app(&app_info.package, &app_info.name);
                app.save_config();
                let msg = if added {
                    format!("已将「{}」添加到常用 App", app_info.name)
                } else {
                    format!("已从常用 App 移除「{}」", app_info.name)
                };
                app.push_toast(LogLevel::Success, msg, None);
            }
            MenuAct::ManageFavs => {
                app.managing_favorites = true;
                app.replacing_favorite_slot = None;
            }
            MenuAct::CopyPkg => {
                ctx.copy_text(app_info.package.clone());
                app.push_toast(LogLevel::Info, format!("已复制包名：{}", app_info.package), None);
            }
            MenuAct::Close => {}
        }
    }
}

/// Modal to edit & permanently save a Virtual Display preset's Name, Width, Height, and DPI.
fn render_edit_vd_preset_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some((idx, mut name, mut w_str, mut h_str, mut dpi_str)) = app.editing_vd_preset.clone() else {
        return;
    };

    let mut open = true;
    let mut save_clicked = false;
    let mut reset_defaults = false;

    egui::Window::new("编辑虚拟显示器预设")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(380.0, 260.0))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                ui.label(RichText::new("修改后将自动持久化保存到 config.json（宽高填 0 表示原生比例自适应）").size(11.5).color(p.text_muted));

                ui.horizontal(|ui| {
                    ui.label(RichText::new("预设名称").size(12.5).color(p.text_secondary));
                    studio_text_edit(ui, p, &mut name, 240.0, "例如：桌面宽屏");
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("宽度 (px)").size(12.5).color(p.text_secondary));
                    studio_text_edit(ui, p, &mut w_str, 100.0, "1920");
                    ui.label(RichText::new("高度 (px)").size(12.5).color(p.text_secondary));
                    studio_text_edit(ui, p, &mut h_str, 100.0, "1080");
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("像素密度 (DPI)").size(12.5).color(p.text_secondary));
                    studio_text_edit(ui, p, &mut dpi_str, 110.0, "240");
                });

                horizontal_divider(ui, p);
                ui.horizontal(|ui| {
                    if studio_button(ui, p, "恢复全部默认预设", None, ButtonVariant::Subtle, true).clicked() {
                        reset_defaults = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_button(ui, p, "保存预设", Some(Icon::Check), ButtonVariant::Primary, true).clicked() {
                            save_clicked = true;
                        }
                    });
                });
            });
        });

    if reset_defaults {
        app.config.virtual_display.presets = crate::config::default_vd_presets();
        app.config.virtual_display.selected_preset = 0;
        app.save_config();
        app.editing_vd_preset = None;
        app.push_toast(LogLevel::Info, "已恢复默认虚拟显示器预设", None);
    } else if save_clicked {
        let w = w_str.trim().parse::<u32>().unwrap_or(1920);
        let h = h_str.trim().parse::<u32>().unwrap_or(1080);
        let dpi = dpi_str.trim().parse::<u32>().unwrap_or(240);
        if let Some(slot) = app.config.virtual_display.presets.get_mut(idx) {
            if !name.trim().is_empty() {
                slot.name = name.trim().to_string();
            }
            slot.width = if w == 0 { 0 } else { w.clamp(360, 4096) };
            slot.height = if h == 0 { 0 } else { h.clamp(360, 4096) };
            slot.dpi = if dpi == 0 { 0 } else { dpi.clamp(80, 640) };
        }
        app.save_config();
        app.editing_vd_preset = None;
        app.push_toast(LogLevel::Success, "已保存虚拟显示器预设参数", None);
    } else if !open {
        app.editing_vd_preset = None;
    } else {
        app.editing_vd_preset = Some((idx, name, w_str, h_str, dpi_str));
    }
}

fn render_per_app_override_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some((pkg, app_name, mut draft)) = app.editing_app_override.clone() else {
        return;
    };

    let mut open = true;
    let mut save_clicked = false;
    let mut clear_clicked = false;

    egui::Window::new(format!("自定义画面参数 — {}", app_name))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(450.0, 360.0))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                ui.label(RichText::new(&pkg).monospace().size(11.5).color(p.text_muted));

                ui.label(RichText::new("虚拟显示器快速尺寸").size(12.5).strong().color(p.text_primary));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for preset in app.config.virtual_display.presets.clone() {
                        let is_sel = draft.width == preset.width && draft.height == preset.height && draft.dpi == preset.dpi;
                        if segmented_chip(ui, p, &preset.name, is_sel).clicked() {
                            draft.width = preset.width;
                            draft.height = preset.height;
                            draft.dpi = preset.dpi;
                        }
                    }
                });

                ui.label(RichText::new("专属视频码率").size(12.5).strong().color(p.text_primary));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for &(mbps, lbl) in &[(4, "4M"), (8, "8M"), (12, "12M"), (16, "16M"), (24, "24M"), (32, "32M")] {
                        if segmented_chip(ui, p, lbl, draft.video_bit_rate_mbps == mbps).clicked() {
                            draft.video_bit_rate_mbps = mbps;
                        }
                    }
                });

                ui.label(RichText::new("专属帧率上限（0 为不限制）").size(12.5).strong().color(p.text_primary));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for &(fps, lbl) in &[(0, "不限制"), (60, "60"), (90, "90"), (120, "120"), (144, "144")] {
                        if segmented_chip(ui, p, lbl, draft.max_fps == fps).clicked() {
                            draft.max_fps = fps;
                        }
                    }
                });

                horizontal_divider(ui, p);

                ui.horizontal(|ui| {
                    studio_toggle(ui, p, &mut draft.flex_display);
                    ui.label(RichText::new("窗口拖拽自适应拉伸 (--flex-display)").size(12.5));
                });
                ui.horizontal(|ui| {
                    studio_toggle(ui, p, &mut draft.enable_audio);
                    ui.label(RichText::new("转发该应用音频").size(12.5));
                });
                ui.horizontal(|ui| {
                    studio_toggle(ui, p, &mut draft.always_on_top);
                    ui.label(RichText::new("窗口始终置顶").size(12.5));
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if studio_button(ui, p, "恢复跟随全局", None, ButtonVariant::Subtle, true).clicked() {
                        clear_clicked = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_button(ui, p, "保存专属参数", Some(Icon::Check), ButtonVariant::Primary, true).clicked() {
                            save_clicked = true;
                        }
                    });
                });
            });
        });

    if save_clicked {
        app.config.app_overrides.insert(pkg, draft);
        app.save_config();
        app.editing_app_override = None;
        app.push_toast(LogLevel::Success, format!("已保存「{}」专属画面参数", app_name), None);
    } else if clear_clicked {
        app.config.app_overrides.remove(&pkg);
        app.save_config();
        app.editing_app_override = None;
        app.push_toast(LogLevel::Info, format!("「{}」已恢复跟随全局参数", app_name), None);
    } else if !open {
        app.editing_app_override = None;
    } else {
        app.editing_app_override = Some((pkg, app_name, draft));
    }
}

/// Modal to manage, add, remove, and replace Favorite Apps (`常用 App` shown in Mini Mode & System Tray).
/// Defaults to ONLY 微信 & 红果免费短剧; every slot can be freely replaced or removed.
pub fn render_manage_favorites_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let mut open = app.managing_favorites;
    let mut close_clicked = false;
    let mut remove_idx: Option<usize> = None;
    let mut pick_app: Option<(String, String)> = None;
    let mut reset_default_favs = false;

    let screen = ctx.screen_rect();
    let win_w = 430.0_f32.min((screen.width() - 28.0).max(340.0));
    let win_h = 440.0_f32.min((screen.height() - 28.0).max(185.0));

    egui::Window::new("管理常用 App（小屏与托盘快捷入口）")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(win_w, win_h))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 9.0;

                ui.horizontal(|ui| {
                    let hint = if let Some(slot) = app.replacing_favorite_slot {
                        format!("正在替换第 {} 个槽位：请在下方列表点击目标应用", slot + 1)
                    } else {
                        "默认仅包含微信与红果免费短剧，可自由添加、移除或替换任意槽位".to_string()
                    };
                    ui.label(
                        RichText::new(hint)
                            .size(11.5)
                            .color(if app.replacing_favorite_slot.is_some() {
                                p.accent_text
                            } else {
                                p.text_muted
                            }),
                    );
                });

                // Current Pinned Favorite Slots
                let pinned = app.config.pinned_tray_apps.clone();
                if pinned.is_empty() {
                    ui.label(RichText::new("当前没有常用 App，可在下方列表点击添加").size(12.0).color(p.text_muted));
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("manage_favs_slots")
                        .max_height(132.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            for (idx, pin) in pinned.iter().enumerate() {
                                let is_replacing = app.replacing_favorite_slot == Some(idx);
                                Frame::new()
                                    .fill(if is_replacing { p.accent_soft } else { p.surface_subtle })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_replacing { p.accent_border } else { p.border },
                                    ))
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width((win_w - 42.0).max(260.0));
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                                            if let Some(tex) = app.app_icons.get(&pin.package) {
                                                ui.painter().image(
                                                    tex.id(),
                                                    ir,
                                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                    Color32::WHITE,
                                                );
                                            } else {
                                                let (bg, glyph) = app_brand_visual(&pin.name, &pin.package);
                                                ui.painter().rect_filled(ir, CornerRadius::same(6), bg);
                                                ui.painter().text(
                                                    ir.center(),
                                                    Align2::CENTER_CENTER,
                                                    &glyph,
                                                    FontId::proportional(11.0),
                                                    Color32::WHITE,
                                                );
                                            }
                                            ui.label(
                                                RichText::new(&pin.name)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(p.text_primary),
                                            );

                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if icon_action_button(ui, p, Icon::Trash, "移除该常用 App", false, true, true)
                                                    .clicked()
                                                {
                                                    remove_idx = Some(idx);
                                                }
                                                let rep_lbl = if is_replacing { "取消替换" } else { "替换" };
                                                if segmented_chip(ui, p, rep_lbl, is_replacing).clicked() {
                                                    app.replacing_favorite_slot = if is_replacing { None } else { Some(idx) };
                                                }
                                            });
                                        });
                                    });
                            }
                        });
                }

                horizontal_divider(ui, p);

                // Searchable installed apps picker
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if app.replacing_favorite_slot.is_some() {
                            "选择替换的新应用"
                        } else {
                            "从手机已装应用添加"
                        })
                        .size(12.0)
                        .strong()
                        .color(p.text_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        studio_text_edit(ui, p, &mut app.fav_search_filter, 170.0, "搜索应用名 / 包名…");
                    });
                });

                let serial = app.selected_serial.clone().unwrap_or_default();
                let all_apps = app.device_apps.get(&serial).cloned().unwrap_or_default();
                let filter = app.fav_search_filter.trim().to_ascii_lowercase();
                let candidates: Vec<AndroidAppInfo> = all_apps
                    .into_iter()
                    .filter(|a| !a.is_system)
                    .filter(|a| {
                        filter.is_empty()
                            || a.name.to_ascii_lowercase().contains(&filter)
                            || a.package.to_ascii_lowercase().contains(&filter)
                    })
                    .collect();

                egui::ScrollArea::vertical()
                    .id_salt("manage_favs_picker")
                    .max_height((win_h - 275.0).max(60.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        if candidates.is_empty() {
                            ui.label(
                                RichText::new("连接设备并加载应用列表后，即可在此自由挑选任意应用")
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
                        } else {
                            for candidate in &candidates {
                                let already_pinned = app
                                    .config
                                    .pinned_tray_apps
                                    .iter()
                                    .any(|x| x.package == candidate.package);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&candidate.name)
                                            .size(12.5)
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(&candidate.package)
                                            .monospace()
                                            .size(10.0)
                                            .color(p.text_muted),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let btn_lbl = if app.replacing_favorite_slot.is_some() {
                                            "选此替换"
                                        } else if already_pinned {
                                            "已添加"
                                        } else {
                                            "添加"
                                        };
                                        let enabled = app.replacing_favorite_slot.is_some() || !already_pinned;
                                        if studio_button_sized(
                                            ui,
                                            p,
                                            btn_lbl,
                                            None,
                                            if enabled { ButtonVariant::Secondary } else { ButtonVariant::Subtle },
                                            enabled,
                                            Some(76.0),
                                            26.0,
                                        )
                                        .clicked()
                                        {
                                            pick_app = Some((candidate.package.clone(), candidate.name.clone()));
                                        }
                                    });
                                });
                            }
                        }
                    });

                horizontal_divider(ui, p);
                ui.horizontal(|ui| {
                    if studio_button(ui, p, "恢复默认（微信 / 红果）", None, ButtonVariant::Subtle, true).clicked() {
                        reset_default_favs = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_button(ui, p, "完成", Some(Icon::Check), ButtonVariant::Primary, true).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        });

    if reset_default_favs {
        app.config.pinned_tray_apps = crate::config::AppConfig::default().pinned_tray_apps;
        app.replacing_favorite_slot = None;
        app.save_config();
        app.push_toast(LogLevel::Info, "已恢复默认常用 App（微信、红果免费短剧）", None);
    }
    if let Some(idx) = remove_idx {
        if idx < app.config.pinned_tray_apps.len() {
            let removed = app.config.pinned_tray_apps.remove(idx);
            app.replacing_favorite_slot = None;
            app.save_config();
            app.push_toast(LogLevel::Info, format!("已移除常用 App「{}」", removed.name), None);
        }
    }
    if let Some((pkg, name)) = pick_app {
        if let Some(slot_idx) = app.replacing_favorite_slot.take() {
            app.config.replace_pinned_tray_app(slot_idx, &pkg, &name);
            app.save_config();
            app.push_toast(LogLevel::Success, format!("已将第 {} 位替换为「{}」", slot_idx + 1, name), None);
        } else {
            app.config.toggle_pinned_tray_app(&pkg, &name);
            app.save_config();
            app.push_toast(LogLevel::Success, format!("已添加常用 App「{}」", name), None);
        }
    }
    if !open || close_clicked {
        app.managing_favorites = false;
        app.replacing_favorite_slot = None;
    }
}

/// Curated vibrant brand colors + crisp 1-character glyph fallback when an app icon hasn't cached yet.
pub fn app_brand_visual(name: &str, package: &str) -> (Color32, String) {
    let lower = package.to_ascii_lowercase();
    let color = if lower.contains("tencent.mm") {
        Color32::from_rgb(0x07, 0xC1, 0x60)
    } else if lower.contains("phoenix.read") {
        Color32::from_rgb(0xE0, 0x52, 0x5E)
    } else if lower.contains("bili") {
        Color32::from_rgb(0xFB, 0x72, 0x99)
    } else if lower.contains("aweme") || lower.contains("tiktok") {
        Color32::from_rgb(0x18, 0x1A, 0x24)
    } else if lower.contains("xhs") {
        Color32::from_rgb(0xFF, 0x24, 0x42)
    } else if lower.contains("alipay") {
        Color32::from_rgb(0x16, 0x77, 0xFF)
    } else if lower.contains("taobao.idlefish") {
        Color32::from_rgb(0xF5, 0x9E, 0x0B)
    } else if lower.contains("taobao") {
        Color32::from_rgb(0xFF, 0x50, 0x00)
    } else if lower.contains("cloudmusic") {
        Color32::from_rgb(0xD4, 0x3C, 0x33)
    } else if lower.contains("mobileqq") {
        Color32::from_rgb(0x12, 0xB7, 0xF5)
    } else if lower.contains("zhihu") {
        Color32::from_rgb(0x00, 0x66, 0xFF)
    } else if lower.contains("coolapk") {
        Color32::from_rgb(0x11, 0xAB, 0x60)
    } else if lower.contains("minimap") {
        Color32::from_rgb(0x0E, 0xA5, 0xE9)
    } else if lower.contains("meituan") {
        Color32::from_rgb(0xEA, 0xB3, 0x08)
    } else if lower.contains("jingdong") {
        Color32::from_rgb(0xEA, 0x58, 0x0C)
    } else if lower.contains("rimet") {
        Color32::from_rgb(0x02, 0x84, 0xC7)
    } else if lower.contains("smarthome") {
        Color32::from_rgb(0x4F, 0x46, 0xE5)
    } else if lower.contains("lark") || lower.contains("feishu") {
        Color32::from_rgb(0x25, 0x63, 0xEB)
    } else if lower.contains("settings") {
        Color32::from_rgb(0x47, 0x55, 0x69)
    } else {
        let palette = [
            Color32::from_rgb(0x25, 0x63, 0xEB),
            Color32::from_rgb(0x0F, 0x76, 0x6E),
            Color32::from_rgb(0x02, 0x84, 0xC7),
            Color32::from_rgb(0x16, 0xA3, 0x4A),
            Color32::from_rgb(0xD9, 0x77, 0x06),
            Color32::from_rgb(0xDC, 0x26, 0x26),
            Color32::from_rgb(0x4F, 0x46, 0xE5),
            Color32::from_rgb(0x0D, 0x94, 0x88),
        ];
        let hash: usize = package.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
        palette[hash % palette.len()]
    };

    let glyph: String = name
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "A".to_string());

    (color, glyph)
}

fn save_alias(app: &mut ScrcpyDeskApp, serial: &str) {
    let draft = app.alias_draft.trim().to_string();
    if draft.is_empty() {
        app.config.device_aliases.remove(serial);
    } else {
        app.config.device_aliases.insert(serial.to_string(), draft);
    }
    app.editing_alias_serial = None;
    app.save_config();
}

fn render_empty_state(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    ui.add_space(34.0);
    let max_w = 560.0_f32.min(ui.available_width());
    let side_pad = ((ui.available_width() - max_w) * 0.5).max(0.0);

    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.allocate_ui_with_layout(
            Vec2::new(max_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                card_frame(p).inner_margin(Margin::same(30)).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(58.0), Sense::hover());
                        ui.painter().rect_filled(ic_rect, CornerRadius::same(16), p.accent_soft);
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(ic_rect.center(), Vec2::splat(28.0)),
                            Icon::Smartphone,
                            p.accent,
                        );
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new("暂未检测到已连接的 Android 设备")
                                .size(18.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("未连接设备时每 5 秒自动扫描；连接成功后自动切换为每 5 分钟刷新一次")
                                .size(12.5)
                                .color(p.text_secondary),
                        );
                    });

                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        let inner_w = ui.available_width();
                        ui.add_space(((inner_w - 246.0) * 0.5).max(0.0));
                        if studio_button(ui, p, "添加无线设备", Some(Icon::Wifi), ButtonVariant::Primary, true).clicked() {
                            app.switch_tab(ActiveTab::Wireless);
                        }
                        if studio_button(ui, p, "立即扫描", Some(Icon::Refresh), ButtonVariant::Secondary, !app.is_refreshing).clicked() {
                            app.refresh_devices();
                        }
                    });
                });
            },
        );
    });
}
