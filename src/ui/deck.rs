use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::adb::{DeviceInfo, DeviceState};
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::config::{FrameGenMode, LaunchMode, VirtualDisplayPreset};
use crate::scrcpy::AndroidAppInfo;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, icon_action_button, segmented_chip, sliding_mode_switch,
    status_pill, studio_button, studio_button_sized, studio_text_edit, studio_toggle,
    ButtonVariant,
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
    let gap = 18.0;
    let hero_w = 372.0_f32.min((total_w * 0.34).max(336.0));
    let deck_w = (total_w - hero_w - gap).max(480.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Left Column: Hero Preview (10s live screenshot / animated VD morph) + Rich 6-cell Info
        ui.allocate_ui_with_layout(
            Vec2::new(hero_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(hero_w);
                render_hero_stage(app, ui, p, &device, hero_w, total_h);
            },
        );

        // Right Column: Virtual Display Strip + Compact Desktop-Icon Chinese App Launcher + Live Phone Notifications
        ui.allocate_ui_with_layout(
            Vec2::new(deck_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(deck_w);
                ui.vertical(|ui| {
                    ui.set_width(deck_w);
                    ui.spacing_mut().item_spacing.y = 12.0;

                    render_vd_strip(app, ui, p, deck_w);

                    // Latest clickable Phone Notification banner (if any)
                    if let Some(latest) = app.live_notifications.first().cloned() {
                        render_notification_banner(app, ui, p, &latest, deck_w);
                    }

                    // Desktop-Icon-Style Chinese App Launcher Grid (fills remaining height cleanly!)
                    let remaining_h = ui.available_height().max(260.0);
                    render_desktop_app_launcher(app, ui, p, &device, deck_w, remaining_h);
                });
            },
        );
    });

    // Per-App Custom Display Parameters Modal (opened via Right-Click -> 自定义画面参数)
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
    let running_mode = app.device_running_mode(&dev.serial);
    let is_recording = app.scrcpy.is_recording(&dev.serial);
    let duration = app.scrcpy.session_duration_secs(&dev.serial);
    let is_editing = app.editing_alias_serial.as_deref() == Some(dev.serial.as_str());

    let mut trigger_launch: Option<(LaunchMode, bool)> = None;
    let mut trigger_stop = false;
    let mut trigger_delete = false;
    let mut trigger_refresh_preview = false;
    let mut trigger_screenshot = false;

    card_frame(p).inner_margin(Margin::same(18)).show(ui, |ui| {
        let inner_w = hero_w - 38.0;
        ui.set_width(inner_w);
        ui.set_min_height((hero_h - 38.0).max(560.0));

        ui.vertical(|ui| {
            ui.set_width(inner_w);

            // Top Device Name + Rename + Delete + Status
            ui.horizontal(|ui| {
                if is_editing {
                    let te = studio_text_edit(ui, p, &mut app.alias_draft, 165.0, "自定义设备备注");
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
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new(&display_name)
                                    .size(18.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            let (er, eresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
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

                            let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(dr.center(), Vec2::splat(13.0)),
                                Icon::Trash,
                                if dresp.hovered() { p.danger } else { p.text_muted },
                            );
                            if dresp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if dresp.on_hover_text("断开并删除此设备").clicked() {
                                trigger_delete = true;
                            }
                        });
                        let conn_sub = format!(
                            "{} · 显示器 {}Hz（不限帧率）",
                            dev.connection.label(),
                            app.monitor_max_fps
                        );
                        ui.label(RichText::new(conn_sub).size(11.5).color(p.text_muted));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if is_recording {
                            status_pill(ui, "录制中", p.danger, p.danger_soft, true);
                        } else if let Some(rm) = running_mode {
                            let lbl = if rm == LaunchMode::VirtualDisplay {
                                "虚拟屏中"
                            } else {
                                "投屏中"
                            };
                            status_pill(ui, lbl, p.success, p.success_soft, true);
                        } else if dev.state == DeviceState::Unauthorized {
                            status_pill(ui, "待授权", p.warning, p.warning_soft, true);
                        } else {
                            status_pill(ui, "已连接", p.success, p.success_soft, true);
                        }
                    });
                }
            });

            ui.add_space(10.0);

            // Live 10-second Screenshot Preview Well (morphs smoothly to Virtual Monitor!)
            let well_w = inner_w;
            let well_h = 248.0;
            let (well_rect, _) = ui.allocate_exact_size(Vec2::new(well_w, well_h), Sense::hover());
            let tex_id = app.preview_textures.get(&dev.serial).map(|t| (t.id(), t.size_vec2()));
            paint_animated_hero_preview(
                ui,
                p,
                well_rect,
                app.config.launch_mode,
                is_running,
                duration,
                dev,
                &app.config.virtual_display,
                tex_id,
            );

            // Interactive floating preview refresh pill at top-right of preview well in Physical mode
            if app.config.launch_mode == LaunchMode::Physical && is_online {
                let btn_rect = Rect::from_min_size(
                    Pos2::new(well_rect.right() - 78.0, well_rect.top() + 8.0),
                    Vec2::new(70.0, 22.0),
                );
                let resp = ui.interact(btn_rect, ui.id().with("preview_refresh_btn"), Sense::click());
                ui.painter().rect(
                    btn_rect,
                    CornerRadius::same(99),
                    if resp.hovered() { p.accent_soft } else { p.surface },
                    Stroke::new(1.0_f32, p.border),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    btn_rect.center(),
                    Align2::CENTER_CENTER,
                    if app.is_fetching_preview { "刷新中…" } else { "刷新预览" },
                    FontId::proportional(10.5),
                    p.accent_text,
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    trigger_refresh_preview = true;
                }
            }

            ui.add_space(12.0);

            // Sliding Mode Switch (实体主屏 <-> 虚拟显示器)
            if sliding_mode_switch(ui, p, &mut app.config.launch_mode, inner_w) {
                app.save_config();
            }

            ui.add_space(10.0);

            // Primary Launch + Quick Record + Quick Screenshot Row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let main_w = inner_w - 78.0;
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
                    let cta_label = if app.config.launch_mode == LaunchMode::VirtualDisplay {
                        "启动虚拟显示器"
                    } else {
                        "启动实体主屏"
                    };
                    let cta_icon = if app.config.launch_mode == LaunchMode::VirtualDisplay {
                        Icon::Monitor
                    } else {
                        Icon::Play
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
            });

            ui.add_space(12.0);
            horizontal_divider(ui, p);
            ui.add_space(10.0);

            // Rich 6-cell Device & Wi-Fi Info Grid (Model, Wi-Fi SSID, IP, Android, Resolution, Battery)
            let cell_gap = 7.0;
            let cell_w = (inner_w - cell_gap * 2.0) / 3.0;
            let model_txt = if dev.model.is_empty() { "未知型号" } else { &dev.model };
            let ssid_txt = dev.wifi_ssid.as_deref().unwrap_or("未获取 / USB");
            let ip_txt = dev.wifi_ip.as_deref().unwrap_or("—");
            let ver_txt = if dev.android_version.is_empty() { "—" } else { &dev.android_version };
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
                info_tile(ui, p, cell_w, "设备型号", model_txt, p.text_primary);
                info_tile(ui, p, cell_w, "Wi-Fi 名称", ssid_txt, p.text_primary);
                info_tile(ui, p, cell_w, "局域网 IP", ip_txt, p.text_primary);
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = cell_gap;
                info_tile(ui, p, cell_w, "系统版本", ver_txt, p.text_primary);
                info_tile(ui, p, cell_w, "设备分辨率", res_txt, p.text_primary);
                info_tile(ui, p, cell_w, "当前电量", &bat_txt, bat_col);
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
    if trigger_refresh_preview {
        app.capture_preview_now(&dev.serial);
    }
    if trigger_screenshot {
        app.take_screenshot(&dev.serial);
    }
}

fn info_tile(ui: &mut Ui, p: &Palette, width: f32, label: &str, value: &str, val_color: Color32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        p.surface_subtle,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.5),
        p.text_muted,
    );
    let truncated: String = if value.chars().count() > 14 {
        format!("{}…", value.chars().take(13).collect::<String>())
    } else {
        value.to_string()
    };
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.top() + 32.0),
        Align2::LEFT_CENTER,
        &truncated,
        FontId::proportional(11.5),
        val_color,
    );
    if value.chars().count() > 14 {
        resp.on_hover_text(value);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_animated_hero_preview(
    ui: &mut Ui,
    p: &Palette,
    well_rect: Rect,
    mode: LaunchMode,
    is_running: bool,
    duration: Option<u64>,
    dev: &DeviceInfo,
    vd: &crate::config::VirtualDisplayOptions,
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

    let target = if mode == LaunchMode::VirtualDisplay { 1.0 } else { 0.0 };
    let t = ui
        .ctx()
        .animate_value_with_time(ui.id().with("hero_morph_t"), target, 0.28);

    let time = ui.input(|i| i.time) as f32;
    let pulse = if is_running {
        0.5 + 0.5 * (time * 3.0).sin()
    } else {
        0.0
    };

    let frame_w = egui::lerp(106.0..=258.0, t);
    let frame_h = egui::lerp(196.0..=148.0, t);
    let frame_y_offset = egui::lerp(4.0..=-10.0, t);
    let frame_center = Pos2::new(well_rect.center().x, well_rect.center().y + frame_y_offset);
    let device_rect = Rect::from_center_size(frame_center, Vec2::new(frame_w, frame_h));

    if is_running {
        let halo_rect = device_rect.expand(4.0 + pulse * 4.0);
        let alpha = (35.0 + pulse * 45.0) as u8;
        let halo_color =
            Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), alpha);
        painter.rect_stroke(
            halo_rect,
            CornerRadius::same(18),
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
    let corner_r = egui::lerp(17.0..=12.0, t) as u8;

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
            Vec2::new(62.0 * t, 6.0),
        );
        painter.rect_filled(base, CornerRadius::same(3), stand_color);
    }

    // Top-left live preview badge in Physical mode
    if t < 0.4 {
        let tag_rect = Rect::from_min_size(
            Pos2::new(well_rect.left() + 8.0, well_rect.top() + 8.0),
            Vec2::new(92.0, 22.0),
        );
        painter.rect(
            tag_rect,
            CornerRadius::same(99),
            p.surface,
            Stroke::new(1.0_f32, p.border),
            StrokeKind::Inside,
        );
        painter.circle_filled(Pos2::new(tag_rect.left() + 11.0, tag_rect.center().y), 3.0, p.success);
        painter.text(
            Pos2::new(tag_rect.left() + 19.0, tag_rect.center().y),
            Align2::LEFT_CENTER,
            "实时截屏 10s",
            FontId::proportional(10.5),
            p.text_secondary,
        );
    }

    let inner = device_rect.shrink(4.5);
    if t < 0.5 {
        let alpha = ((1.0 - t * 2.0).clamp(0.0, 1.0) * 255.0) as u8;
        if let Some((tex_id, _tex_size)) = live_texture {
            // Draw the real live device screenshot inside the sleek rounded screen!
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
            painter.image(
                tex_id,
                inner,
                uv,
                Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            );
        } else {
            let fg = Color32::from_rgba_unmultiplied(226, 232, 240, alpha);
            let muted = Color32::from_rgba_unmultiplied(148, 163, 184, alpha);
            let tile_bg = Color32::from_rgba_unmultiplied(59, 130, 246, (alpha as f32 * 0.25) as u8);

            painter.circle_filled(Pos2::new(inner.center().x, inner.top() + 6.0), 2.6, bezel_color);
            let card = Rect::from_center_size(
                Pos2::new(inner.center().x, inner.center().y - 6.0),
                Vec2::new(inner.width() - 12.0, 54.0),
            );
            painter.rect_filled(card, CornerRadius::same(8), tile_bg);
            painter.text(
                Pos2::new(card.center().x, card.center().y - 8.0),
                Align2::CENTER_CENTER,
                if is_running { "主屏镜像中" } else { "实时预览" },
                FontId::proportional(11.0),
                fg,
            );
            let sub = if !dev.resolution.is_empty() {
                dev.resolution.as_str()
            } else {
                "每10秒更新"
            };
            painter.text(
                Pos2::new(card.center().x, card.center().y + 10.0),
                Align2::CENTER_CENTER,
                sub,
                FontId::monospace(9.5),
                muted,
            );
        }
    } else {
        let alpha = (((t - 0.5) * 2.0).clamp(0.0, 1.0) * 255.0) as u8;
        let fg = Color32::from_rgba_unmultiplied(226, 232, 240, alpha);
        let muted = Color32::from_rgba_unmultiplied(148, 163, 184, alpha);
        let accent_tile = Color32::from_rgba_unmultiplied(59, 130, 246, (alpha as f32 * 0.24) as u8);
        let accent_stroke = Color32::from_rgba_unmultiplied(96, 165, 250, (alpha as f32 * 0.55) as u8);

        let spec_str = vd
            .preset
            .scrcpy_spec(vd.custom_width, vd.custom_height, vd.custom_dpi)
            .unwrap_or_else(|| "Native".to_string());
        painter.text(
            Pos2::new(inner.left() + 6.0, inner.top() + 9.0),
            Align2::LEFT_CENTER,
            format!("Virtual Display · {}", spec_str),
            FontId::monospace(9.5),
            muted,
        );
        painter.text(
            Pos2::new(inner.right() - 6.0, inner.top() + 9.0),
            Align2::RIGHT_CENTER,
            if vd.flex_display { "Flex" } else { "Fixed" },
            FontId::monospace(9.5),
            Color32::from_rgba_unmultiplied(147, 197, 253, alpha),
        );

        let labels = ["独立桌面", "双击App", "本地输入"];
        let tile_w = 64.0;
        let tile_h = 44.0;
        let spacing = 10.0;
        let start_x = inner.center().x - (tile_w * 3.0 + spacing * 2.0) * 0.5;
        for (idx, lbl) in labels.iter().enumerate() {
            let tr = Rect::from_min_size(
                Pos2::new(start_x + idx as f32 * (tile_w + spacing), inner.center().y - 18.0),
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
                Pos2::new(inner.right() - 6.0, inner.bottom() - 8.0),
                Align2::RIGHT_CENTER,
                format!("LIVE {:02}:{:02}", sec / 60, sec % 60),
                FontId::monospace(9.5),
                Color32::from_rgba_unmultiplied(52, 211, 153, alpha),
            );
        }
    }

    if t >= 0.4 {
        painter.text(
            Pos2::new(well_rect.center().x, well_rect.bottom() - 12.0),
            Align2::CENTER_CENTER,
            "双击右侧任意中文 App 图标即可直接以虚拟屏启动",
            FontId::proportional(11.0),
            p.text_muted,
        );
    }
}

fn render_vd_strip(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette, deck_w: f32) {
    let mut dirty = false;

    card_frame(p).inner_margin(Margin::symmetric(16, 13)).show(ui, |ui| {
        let inner_w = deck_w - 34.0;
        ui.set_width(inner_w);
        ui.vertical(|ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 9.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("虚拟显示器预设")
                        .size(14.5)
                        .strong()
                        .color(p.text_primary),
                );
                status_pill(ui, "双击下方 App 图标直达虚拟屏", p.accent_text, p.accent_soft, false);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let fg_on = app.config.mirror.frame_gen_mode != FrameGenMode::Off;
                    let mut fg_bool = fg_on;
                    if studio_toggle(ui, p, &mut fg_bool).changed() {
                        app.config.mirror.frame_gen_mode = if fg_bool {
                            FrameGenMode::MatchDisplay
                        } else {
                            FrameGenMode::Off
                        };
                        dirty = true;
                    }
                    ui.label(RichText::new("帧生成平滑").size(11.5).color(p.text_secondary));
                });
            });

            // 4 Preset Cards
            let presets = [
                VirtualDisplayPreset::Desktop1080p,
                VirtualDisplayPreset::Compact1280,
                VirtualDisplayPreset::Portrait1080,
                VirtualDisplayPreset::NativeMatch,
            ];
            let gap = 8.0;
            let tile_w = ((inner_w - gap * 3.0) / 4.0).max(112.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for preset in presets {
                    let selected = app.config.virtual_display.preset == preset;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tile_w, 46.0), Sense::click());
                    let bg = if selected {
                        p.accent_soft
                    } else if resp.hovered() {
                        p.surface_hover
                    } else {
                        p.surface_subtle
                    };
                    let border = if selected {
                        p.accent_border
                    } else if resp.hovered() {
                        p.border_strong
                    } else {
                        p.border
                    };
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(10),
                        bg,
                        Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 10.0, rect.top() + 15.0),
                        Align2::LEFT_CENTER,
                        preset.title(),
                        FontId::proportional(12.5),
                        if selected { p.accent_text } else { p.text_primary },
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 10.0, rect.top() + 33.0),
                        Align2::LEFT_CENTER,
                        preset.spec_label(),
                        FontId::proportional(10.5),
                        p.text_muted,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        app.config.virtual_display.preset = preset;
                        dirty = true;
                    }
                }
            });

            // Compact inline behavior toggles
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(14.0, 6.0);
                if compact_inline_toggle(ui, p, "窗口拉伸自适应 Flex", &mut app.config.virtual_display.flex_display) {
                    dirty = true;
                }
                if compact_inline_toggle(ui, p, "本地输入法 IME", &mut app.config.virtual_display.ime_local) {
                    dirty = true;
                }
                if compact_inline_toggle(ui, p, "关闭保留回主屏", &mut app.config.virtual_display.keep_content_on_close) {
                    dirty = true;
                }
                if compact_inline_toggle(ui, p, "隐藏系统装饰栏", &mut app.config.virtual_display.no_system_decorations) {
                    dirty = true;
                }
            });
        });
    });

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

/// Compact Windows Desktop-Icon-Style Chinese App Launcher Grid!
/// Double-click launches app directly; Right-click opens context menu (VD / Physical / Desktop .lnk / Custom Params / Pin to Tray).
fn render_desktop_app_launcher(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    deck_w: f32,
    height: f32,
) {
    let is_online = dev.state == DeviceState::Online;

    enum AppAction {
        LaunchVd(AndroidAppInfo),
        LaunchPhysical(AndroidAppInfo),
        CreateShortcut(AndroidAppInfo),
        EditOverride(AndroidAppInfo),
        ToggleTrayPin(AndroidAppInfo),
        CopyPkg(String),
        Reload,
    }
    let mut pending: Option<AppAction> = None;

    card_frame(p).inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
        let inner_w = deck_w - 34.0;
        ui.set_width(inner_w);
        ui.set_min_height((height - 30.0).max(240.0));

        ui.vertical(|ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 10.0;

            // Header + Search + User/All filter + Refresh
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("应用列表")
                        .size(14.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("双击启动 · 右键创建快捷方式 / 定制参数")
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
                        pending = Some(AppAction::Reload);
                    }
                    if segmented_chip(ui, p, "全部", app.app_show_system).clicked() {
                        app.app_show_system = true;
                    }
                    if segmented_chip(ui, p, "用户", !app.app_show_system).clicked() {
                        app.app_show_system = false;
                    }
                    studio_text_edit(ui, p, &mut app.app_search_filter, 148.0, "搜索中文名/包名");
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

            let grid_h = (height - 96.0).max(170.0);
            egui::ScrollArea::vertical()
                .id_salt("desktop_apps_grid_scroll")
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
                        // Compact Desktop-Icon Layout: ~86px wide × 82px tall per icon, 7–9 icons per row!
                        let tile_w = 84.0;
                        let tile_h = 80.0;
                        let gap = 8.0;
                        let cols = (((inner_w - 10.0) + gap) / (tile_w + gap)).floor().max(4.0) as usize;

                        ui.spacing_mut().item_spacing = Vec2::splat(gap);
                        for chunk in filtered.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for app_info in chunk {
                                    let has_custom =
                                        app.config.app_overrides.contains_key(&app_info.package);
                                    let is_pinned = app
                                        .config
                                        .pinned_tray_apps
                                        .iter()
                                        .any(|x| x.package == app_info.package);

                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(tile_w, tile_h),
                                        Sense::click(),
                                    );
                                    let hover_t = ui
                                        .ctx()
                                        .animate_bool_responsive(resp.id.with("hov"), resp.hovered());

                                    let bg = if hover_t > 0.01 {
                                        Color32::from_rgba_unmultiplied(
                                            p.accent_soft.r(),
                                            p.accent_soft.g(),
                                            p.accent_soft.b(),
                                            (hover_t * 240.0) as u8,
                                        )
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let border = if hover_t > 0.01 {
                                        Color32::from_rgba_unmultiplied(
                                            p.accent_border.r(),
                                            p.accent_border.g(),
                                            p.accent_border.b(),
                                            (hover_t * 210.0) as u8,
                                        )
                                    } else {
                                        Color32::TRANSPARENT
                                    };

                                    let press_y = if resp.is_pointer_button_down_on() { 1.5 } else { 0.0 };
                                    let draw_rect = rect.translate(Vec2::new(0.0, press_y));

                                    ui.painter().rect(
                                        draw_rect,
                                        CornerRadius::same(10),
                                        bg,
                                        Stroke::new(1.0_f32, border),
                                        StrokeKind::Inside,
                                    );

                                    // 40×40 Windows-desktop-sized rounded app icon
                                    let (icon_bg, glyph) = app_brand_visual(&app_info.name, &app_info.package);
                                    let ic_rect = Rect::from_center_size(
                                        Pos2::new(draw_rect.center().x, draw_rect.top() + 28.0),
                                        Vec2::splat(40.0),
                                    );
                                    ui.painter().rect_filled(ic_rect, CornerRadius::same(11), icon_bg);
                                    ui.painter().text(
                                        ic_rect.center(),
                                        Align2::CENTER_CENTER,
                                        &glyph,
                                        FontId::proportional(16.5),
                                        Color32::WHITE,
                                    );

                                    // Tiny corner status dots (blue = custom params, emerald = pinned in tray)
                                    if has_custom {
                                        ui.painter().circle_filled(
                                            Pos2::new(ic_rect.right() - 2.0, ic_rect.top() + 2.0),
                                            4.2,
                                            p.accent,
                                        );
                                    }
                                    if is_pinned {
                                        ui.painter().circle_filled(
                                            Pos2::new(ic_rect.left() + 2.0, ic_rect.top() + 2.0),
                                            4.0,
                                            p.success,
                                        );
                                    }

                                    // Compact centered Chinese app label below icon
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

                                    // Double-click launches directly!
                                    if resp.double_clicked() && is_online {
                                        pending = Some(AppAction::LaunchVd(app_info.clone()));
                                    }

                                    // Tooltip with full Chinese name & package name
                                    let tip = format!(
                                        "{}\n{}\n双击以虚拟显示器启动 · 右键更多选项",
                                        app_info.name, app_info.package
                                    );
                                    let resp = resp.on_hover_text(tip);

                                    // Right-click Context Menu!
                                    resp.context_menu(|ui| {
                                        ui.set_min_width(210.0);
                                        ui.label(
                                            RichText::new(&app_info.name)
                                                .size(12.5)
                                                .strong()
                                                .color(p.text_primary),
                                        );
                                        ui.label(
                                            RichText::new(&app_info.package)
                                                .monospace()
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                        ui.separator();

                                        if ui.button("在虚拟显示器中启动（双击）").clicked() {
                                            pending = Some(AppAction::LaunchVd(app_info.clone()));
                                            ui.close_menu();
                                        }
                                        if ui.button("在实体主屏中启动").clicked() {
                                            pending = Some(AppAction::LaunchPhysical(app_info.clone()));
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if ui.button("创建 Windows 桌面快捷方式 (.lnk)").clicked() {
                                            pending = Some(AppAction::CreateShortcut(app_info.clone()));
                                            ui.close_menu();
                                        }
                                        if ui.button("自定义该应用画面参数…").clicked() {
                                            pending = Some(AppAction::EditOverride(app_info.clone()));
                                            ui.close_menu();
                                        }
                                        let pin_txt = if is_pinned {
                                            "从系统托盘右键菜单移除"
                                        } else {
                                            "添加到系统托盘右键菜单"
                                        };
                                        if ui.button(pin_txt).clicked() {
                                            pending = Some(AppAction::ToggleTrayPin(app_info.clone()));
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if ui.button("复制应用包名").clicked() {
                                            pending = Some(AppAction::CopyPkg(app_info.package.clone()));
                                            ui.close_menu();
                                        }
                                    });
                                }
                            });
                        }
                    }
                });
        });
    });

    if let Some(act) = pending {
        match act {
            AppAction::LaunchVd(a) => {
                app.start_app_session(
                    &dev.serial,
                    LaunchMode::VirtualDisplay,
                    Some((&a.package, &a.name)),
                    false,
                );
            }
            AppAction::LaunchPhysical(a) => {
                app.start_app_session(
                    &dev.serial,
                    LaunchMode::Physical,
                    Some((&a.package, &a.name)),
                    false,
                );
            }
            AppAction::CreateShortcut(a) => {
                app.create_app_desktop_shortcut(&dev.serial, &a);
            }
            AppAction::EditOverride(a) => {
                let current = app
                    .config
                    .app_overrides
                    .get(&a.package)
                    .cloned()
                    .unwrap_or_default();
                app.editing_app_override = Some((a.package, a.name, current));
            }
            AppAction::ToggleTrayPin(a) => {
                let added = app.config.toggle_pinned_tray_app(&a.package, &a.name);
                app.save_config();
                let msg = if added {
                    format!("已将「{}」添加到系统托盘右键菜单", a.name)
                } else {
                    format!("已从系统托盘右键菜单移除「{}」", a.name)
                };
                app.push_toast(LogLevel::Success, msg, None);
            }
            AppAction::CopyPkg(pkg) => {
                ui.ctx().copy_text(pkg.clone());
                app.push_toast(LogLevel::Info, format!("已复制包名：{}", pkg), None);
            }
            AppAction::Reload => {
                app.load_device_apps(&dev.serial);
            }
        }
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

                ui.label(RichText::new("虚拟显示器尺寸预设").size(12.5).strong().color(p.text_primary));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for preset in [
                        VirtualDisplayPreset::Desktop1080p,
                        VirtualDisplayPreset::Compact1280,
                        VirtualDisplayPreset::Portrait1080,
                        VirtualDisplayPreset::NativeMatch,
                    ] {
                        if segmented_chip(ui, p, preset.title(), draft.vd_preset == preset).clicked() {
                            draft.vd_preset = preset;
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

/// Curated vibrant brand colors + crisp 1-character glyph for desktop-icon app tiles.
fn app_brand_visual(name: &str, package: &str) -> (Color32, String) {
    let lower = package.to_ascii_lowercase();
    let color = if lower.contains("tencent.mm") {
        Color32::from_rgb(0x07, 0xC1, 0x60)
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
    } else if lower.contains("lark") || lower.contains("feishu") {
        Color32::from_rgb(0x25, 0x63, 0xEB)
    } else if lower.contains("settings") {
        Color32::from_rgb(0x47, 0x55, 0x69)
    } else {
        // Deterministic harmonious palette based on package hash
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
