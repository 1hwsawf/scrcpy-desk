use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::adb::{ConnectionKind, DeviceInfo, DeviceState, KeyAction};
use crate::app::{ActiveTab, ScrcpyDeskApp};
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, icon_action_button, page_header, status_pill, studio_button,
    ButtonVariant,
};

pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let online_count = app.online_device_count();
    let mirror_count = app.active_mirror_count();

    let subtitle = if app.devices.is_empty() {
        "通过 USB 或局域网 Wi-Fi 连接 Android 设备，支持拖拽 APK 安装与文件推送".to_string()
    } else if mirror_count > 0 {
        format!(
            "已发现 {} 台设备（{} 台在线）· {} 台正在投屏中 · 支持拖拽 APK / 文件到窗口",
            app.devices.len(),
            online_count,
            mirror_count
        )
    } else {
        format!(
            "已发现 {} 台设备（{} 台在线）· 点击投屏即可低延迟镜像控制",
            app.devices.len(),
            online_count
        )
    };

    let mut trigger_refresh = false;
    let mut trigger_wireless = false;
    let mut trigger_start_all = false;
    let mut trigger_stop_all = false;

    page_header(ui, p, "设备管理", &subtitle, |ui| {
        if studio_button(ui, p, "无线连接", Some(Icon::Wifi), ButtonVariant::Primary, true).clicked() {
            trigger_wireless = true;
        }
        if mirror_count > 1 {
            if studio_button(ui, p, "全部停止", Some(Icon::Stop), ButtonVariant::Danger, true).clicked() {
                trigger_stop_all = true;
            }
        } else if online_count > 1 {
            if studio_button(ui, p, "全部投屏", Some(Icon::Play), ButtonVariant::Secondary, true).clicked() {
                trigger_start_all = true;
            }
        }
        let refresh_label = if app.is_refreshing { "扫描中…" } else { "刷新" };
        if studio_button(ui, p, refresh_label, Some(Icon::Refresh), ButtonVariant::Secondary, !app.is_refreshing).clicked() {
            trigger_refresh = true;
        }
    });

    if trigger_refresh {
        app.refresh_devices();
    }
    if trigger_wireless {
        app.active_tab = ActiveTab::Wireless;
    }
    if trigger_start_all {
        app.start_all_online();
    }
    if trigger_stop_all {
        app.scrcpy.stop_all();
        app.demo_mirroring_serials.clear();
    }

    // Missing binary warning banner
    if app.adb_error.is_some() || app.scrcpy_error.is_some() {
        Frame::new()
            .fill(p.warning_soft)
            .stroke(Stroke::new(1.0_f32, p.warning))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    draw_icon(ui.painter(), r, Icon::Warning, p.warning);
                    ui.label(
                        RichText::new("未检测到完整的 scrcpy / adb 运行组件，请确保便携包内的 scrcpy 文件夹完整，或前往「日志与设置」手动指定路径。")
                            .size(12.5)
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_button(ui, p, "前往设置", None, ButtonVariant::Secondary, true).clicked() {
                            app.active_tab = ActiveTab::Logs;
                        }
                    });
                });
            });
        ui.add_space(12.0);
    }

    // Active background operation strip
    if let Some(busy) = &app.busy_label {
        Frame::new()
            .fill(p.accent_soft)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(busy).size(12.5).strong().color(p.accent_text));
                });
            });
        ui.add_space(10.0);
    }

    let has_online_selected = app
        .selected_device()
        .is_some_and(|d| d.state == DeviceState::Online);
    let dock_reserved = if has_online_selected { 112.0 } else { 0.0 };
    let list_height = (ui.available_height() - dock_reserved).max(200.0);

    if app.devices.is_empty() {
        render_empty_state(app, ui, p);
        return;
    }

    // Collect actions deferred from the list iteration
    enum CardAction {
        Select(String),
        StartMirror(String, bool),
        StopMirror(String),
        Screenshot(String),
        InstallApk(String),
        PushFile(String),
        SwitchWifi(String, String),
        DisconnectWifi(String),
        StartEditAlias(String, String),
        SaveAlias(String),
        CancelAlias,
    }
    let mut pending_action: Option<CardAction> = None;

    let devices_snapshot: Vec<DeviceInfo> = app.devices.clone();

    egui::ScrollArea::vertical()
        .id_salt("devices_scroll")
        .max_height(list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;

            for dev in &devices_snapshot {
                let is_selected = app.selected_serial.as_deref() == Some(dev.serial.as_str());
                let is_mirroring = app.is_device_mirroring(&dev.serial);
                let is_recording = app.scrcpy.is_recording(&dev.serial);
                let duration = app.scrcpy.session_duration_secs(&dev.serial);
                let display_name = app.device_display_name(dev);
                let is_editing = app.editing_alias_serial.as_deref() == Some(dev.serial.as_str());
                let is_online = dev.state == DeviceState::Online;

                let border_color = if is_selected { p.accent } else { p.border };
                let card_bg = if is_selected && !p.is_dark {
                    Color32::from_rgb(0xFF, 0xFF, 0xFE)
                } else {
                    p.surface
                };

                let frame_resp = Frame::new()
                    .fill(card_bg)
                    .stroke(Stroke::new(if is_selected { 1.5 } else { 1.0_f32 }, border_color))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(18, 15))
                    .shadow(p.card_shadow)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Device emblem box
                            let (emblem_rect, emblem_resp) =
                                ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
                            if emblem_resp.clicked() {
                                pending_action = Some(CardAction::Select(dev.serial.clone()));
                            }
                            let emblem_bg = if is_mirroring {
                                p.accent_soft
                            } else if is_online {
                                p.surface_subtle
                            } else {
                                p.warning_soft
                            };
                            let emblem_fg = if is_mirroring {
                                p.accent
                            } else if is_online {
                                p.text_primary
                            } else {
                                p.warning
                            };
                            ui.painter().rect_filled(emblem_rect, CornerRadius::same(11), emblem_bg);
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(emblem_rect.center(), Vec2::splat(22.0)),
                                Icon::Smartphone,
                                emblem_fg,
                            );

                            // Small connection dot badge at bottom-right of emblem
                            let dot_center = Pos2::new(emblem_rect.right() - 4.0, emblem_rect.bottom() - 4.0);
                            let dot_color = match dev.state {
                                DeviceState::Online => p.success,
                                DeviceState::Unauthorized => p.warning,
                                _ => p.danger,
                            };
                            ui.painter().circle_filled(dot_center, 5.5, p.surface);
                            ui.painter().circle_filled(dot_center, 3.8, dot_color);

                            ui.add_space(6.0);

                            // Device Info Column
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 5.0;

                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;

                                    if is_editing {
                                        let te = ui.add(
                                            egui::TextEdit::singleline(&mut app.alias_draft)
                                                .desired_width(170.0)
                                                .hint_text("输入自定义备注名…"),
                                        );
                                        if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                            pending_action = Some(CardAction::SaveAlias(dev.serial.clone()));
                                        }
                                        if studio_button(ui, p, "保存", None, ButtonVariant::Primary, true).clicked() {
                                            pending_action = Some(CardAction::SaveAlias(dev.serial.clone()));
                                        }
                                        if studio_button(ui, p, "取消", None, ButtonVariant::Subtle, true).clicked() {
                                            pending_action = Some(CardAction::CancelAlias);
                                        }
                                    } else {
                                        let name_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new(&display_name)
                                                    .size(15.5)
                                                    .strong()
                                                    .color(p.text_primary),
                                            )
                                            .sense(Sense::click()),
                                        );
                                        if name_resp.clicked() {
                                            pending_action = Some(CardAction::Select(dev.serial.clone()));
                                        }

                                        // Subtle inline rename pencil
                                        let (er, eresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                        let ec = if eresp.hovered() { p.accent } else { p.text_muted };
                                        draw_icon(
                                            ui.painter(),
                                            Rect::from_center_size(er.center(), Vec2::splat(13.0)),
                                            Icon::Edit,
                                            ec,
                                        );
                                        if eresp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if eresp.on_hover_text("修改设备备注名").clicked() {
                                            pending_action = Some(CardAction::StartEditAlias(
                                                dev.serial.clone(),
                                                display_name.clone(),
                                            ));
                                        }

                                        // Connection badge (USB / Wi-Fi)
                                        let (conn_fg, conn_bg) = match dev.connection {
                                            ConnectionKind::Usb => (p.text_secondary, p.surface_subtle),
                                            ConnectionKind::Wifi => (p.accent_text, p.accent_soft),
                                        };
                                        status_pill(ui, dev.connection.label(), conn_fg, conn_bg, false);

                                        // Live state badge
                                        if is_recording {
                                            status_pill(ui, "录制中", p.danger, p.danger_soft, true);
                                        } else if is_mirroring {
                                            let txt = if let Some(sec) = duration {
                                                format!("投屏中 {:02}:{:02}", sec / 60, sec % 60)
                                            } else {
                                                "投屏中".to_string()
                                            };
                                            status_pill(ui, &txt, p.success, p.success_soft, true);
                                        } else {
                                            match dev.state {
                                                DeviceState::Online => {
                                                    status_pill(ui, "就绪", p.success, p.success_soft, true);
                                                }
                                                DeviceState::Unauthorized => {
                                                    status_pill(ui, "请在手机上点击允许调试", p.warning, p.warning_soft, true);
                                                }
                                                _ => {
                                                    status_pill(ui, dev.state.label(), p.danger, p.danger_soft, true);
                                                }
                                            }
                                        }
                                    }
                                });

                                // Secondary technical metadata row
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    ui.label(
                                        RichText::new(&dev.serial)
                                            .monospace()
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                    if !dev.android_version.is_empty() {
                                        ui.label(RichText::new("·").size(11.5).color(p.border_strong));
                                        ui.label(
                                            RichText::new(&dev.android_version)
                                                .size(12.0)
                                                .color(p.text_secondary),
                                        );
                                    }
                                    if !dev.resolution.is_empty() {
                                        ui.label(RichText::new("·").size(11.5).color(p.border_strong));
                                        ui.label(
                                            RichText::new(&dev.resolution)
                                                .monospace()
                                                .size(11.5)
                                                .color(p.text_secondary),
                                        );
                                    }
                                    if let Some(bat) = dev.battery_level {
                                        ui.label(RichText::new("·").size(11.5).color(p.border_strong));
                                        let bat_color = if bat <= 20 {
                                            p.danger
                                        } else if dev.is_charging {
                                            p.success
                                        } else {
                                            p.text_secondary
                                        };
                                        let bat_txt = if dev.is_charging {
                                            format!("电量 {}% (充电中)", bat)
                                        } else {
                                            format!("电量 {}%", bat)
                                        };
                                        ui.label(RichText::new(bat_txt).size(12.0).color(bat_color));
                                    }
                                });
                            });

                            // Right-aligned Action Controls
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;

                                // Primary Mirror / Stop button
                                if is_mirroring {
                                    if studio_button(ui, p, "停止投屏", Some(Icon::Stop), ButtonVariant::Danger, true).clicked() {
                                        pending_action = Some(CardAction::StopMirror(dev.serial.clone()));
                                    }
                                } else if studio_button(ui, p, "开始投屏", Some(Icon::Play), ButtonVariant::Primary, is_online).clicked() {
                                    pending_action = Some(CardAction::StartMirror(dev.serial.clone(), false));
                                }

                                // Quick icon actions
                                if dev.connection == ConnectionKind::Wifi {
                                    if icon_action_button(ui, p, Icon::Unplug, "断开无线连接", false, true, true).clicked() {
                                        pending_action = Some(CardAction::DisconnectWifi(dev.serial.clone()));
                                    }
                                } else if icon_action_button(ui, p, Icon::Wifi, "一键切换为无线连接 (TCP/IP 5555)", false, false, is_online).clicked() {
                                    pending_action = Some(CardAction::SwitchWifi(dev.serial.clone(), display_name.clone()));
                                }

                                if icon_action_button(ui, p, Icon::Upload, "推送文件至设备", false, false, is_online).clicked() {
                                    pending_action = Some(CardAction::PushFile(dev.serial.clone()));
                                }

                                if icon_action_button(ui, p, Icon::Package, "安装 APK 应用", false, false, is_online).clicked() {
                                    pending_action = Some(CardAction::InstallApk(dev.serial.clone()));
                                }

                                if icon_action_button(ui, p, Icon::Camera, "快速截屏并保存", false, false, is_online).clicked() {
                                    pending_action = Some(CardAction::Screenshot(dev.serial.clone()));
                                }

                                if !is_mirroring
                                    && icon_action_button(ui, p, Icon::Record, "投屏并同步录屏", false, false, is_online).clicked()
                                {
                                    pending_action = Some(CardAction::StartMirror(dev.serial.clone(), true));
                                }
                            });
                        });
                    });

                // Clicking anywhere on the card background selects the device
                if frame_resp.response.interact(Sense::click()).clicked() && pending_action.is_none() {
                    pending_action = Some(CardAction::Select(dev.serial.clone()));
                }
            }
        });

    // Apply deferred card action
    if let Some(action) = pending_action {
        match action {
            CardAction::Select(serial) => {
                app.selected_serial = Some(serial);
            }
            CardAction::StartMirror(serial, record) => {
                app.selected_serial = Some(serial.clone());
                app.start_mirror(&serial, record);
            }
            CardAction::StopMirror(serial) => app.stop_mirror(&serial),
            CardAction::Screenshot(serial) => app.take_screenshot(&serial),
            CardAction::InstallApk(serial) => app.pick_and_install_apk(&serial),
            CardAction::PushFile(serial) => app.pick_and_push_file(&serial),
            CardAction::SwitchWifi(serial, name) => app.switch_usb_to_wifi(&serial, &name),
            CardAction::DisconnectWifi(serial) => app.disconnect_wireless(&serial),
            CardAction::StartEditAlias(serial, current) => {
                app.editing_alias_serial = Some(serial);
                app.alias_draft = current;
            }
            CardAction::SaveAlias(serial) => {
                let draft = app.alias_draft.trim().to_string();
                if draft.is_empty() {
                    app.config.device_aliases.remove(&serial);
                } else {
                    app.config.device_aliases.insert(serial, draft);
                }
                app.editing_alias_serial = None;
                app.save_config();
            }
            CardAction::CancelAlias => {
                app.editing_alias_serial = None;
            }
        }
    }

    // Bottom Quick Hardware Remote Dock for the selected online device
    if let Some(selected) = app.selected_device().filter(|d| d.state == DeviceState::Online).cloned() {
        let selected_name = app.device_display_name(&selected);
        ui.add_space(12.0);
        render_remote_dock(app, ui, p, &selected.serial, &selected_name);
    }
}

fn render_remote_dock(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    serial: &str,
    device_name: &str,
) {
    let mut key_to_send: Option<KeyAction> = None;
    let mut open_captures = false;

    card_frame(p).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new("快捷硬件遥控")
                        .size(11.5)
                        .strong()
                        .color(p.text_muted),
                );
                ui.label(
                    RichText::new(device_name)
                        .size(13.5)
                        .strong()
                        .color(p.text_primary),
                );
            });

            ui.add_space(12.0);

            // Vertical subtle separator
            let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 30.0), Sense::hover());
            ui.painter().line_segment(
                [Pos2::new(sep_rect.center().x, sep_rect.top()), Pos2::new(sep_rect.center().x, sep_rect.bottom())],
                Stroke::new(1.0_f32, p.border),
            );

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if icon_action_button(ui, p, Icon::Back, "返回 (Back)", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::Back);
                }
                if icon_action_button(ui, p, Icon::Home, "主页 (Home)", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::Home);
                }
                if icon_action_button(ui, p, Icon::Recents, "多任务切换 (Recents)", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::Recents);
                }
                ui.add_space(4.0);
                if icon_action_button(ui, p, Icon::Power, "电源 / 亮屏息屏", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::Power);
                }
                if icon_action_button(ui, p, Icon::VolDown, "降低音量", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::VolumeDown);
                }
                if icon_action_button(ui, p, Icon::VolUp, "提高音量", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::VolumeUp);
                }
                ui.add_space(4.0);
                if icon_action_button(ui, p, Icon::Bell, "展开通知栏", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::ExpandNotifications);
                }
                if icon_action_button(ui, p, Icon::Rotate, "切换为横屏", false, false, true).clicked() {
                    key_to_send = Some(KeyAction::RotateLandscape);
                }
                if studio_button(ui, p, "恢复自动旋转", None, ButtonVariant::Subtle, true).clicked() {
                    key_to_send = Some(KeyAction::RotateAuto);
                }
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if studio_button(ui, p, "截图目录", Some(Icon::Folder), ButtonVariant::Secondary, true).clicked() {
                    open_captures = true;
                }
            });
        });
    });

    if let Some(k) = key_to_send {
        app.send_key_action(serial, k);
    }
    if open_captures {
        app.open_capture_folder();
    }
}

fn render_empty_state(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    ui.add_space(24.0);
    let max_w = 540.0_f32.min(ui.available_width());
    let side_pad = ((ui.available_width() - max_w) * 0.5).max(0.0);

    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.allocate_ui(Vec2::new(max_w, 0.0), |ui| {
            card_frame(p).inner_margin(Margin::same(28)).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                    ui.painter().rect_filled(ic_rect, CornerRadius::same(16), p.accent_soft);
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(ic_rect.center(), Vec2::splat(28.0)),
                        Icon::Smartphone,
                        p.accent,
                    );

                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("暂未检测到 Android 设备")
                            .size(17.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("连接数据线或配置局域网无线调试后，设备将自动显示在此处")
                            .size(12.5)
                            .color(p.text_secondary),
                    );
                });

                ui.add_space(18.0);
                horizontal_divider(ui, p);
                ui.add_space(16.0);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    step_item(ui, p, "1", "在手机「设置 → 关于手机」中连续点击版本号 7 次，开启开发者选项");
                    step_item(ui, p, "2", "进入「开发者选项」，打开「USB 调试」（小米等机型需同步开启 USB 调试安全设置）");
                    step_item(ui, p, "3", "用数据线连接电脑，并在手机弹出的授权框中勾选「一律允许」并确认");
                });

                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    let inner_w = ui.available_width();
                    ui.add_space(((inner_w - 236.0) * 0.5).max(0.0));
                    if studio_button(ui, p, "无线连接设备", Some(Icon::Wifi), ButtonVariant::Primary, true).clicked() {
                        app.active_tab = ActiveTab::Wireless;
                    }
                    if studio_button(ui, p, "立即重新扫描", Some(Icon::Refresh), ButtonVariant::Secondary, !app.is_refreshing).clicked() {
                        app.refresh_devices();
                    }
                });
            });
        });
    });
}

fn step_item(ui: &mut Ui, p: &Palette, num: &str, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 10.0, p.accent_soft);
        let galley = ui.painter().layout_no_wrap(
            num.to_string(),
            egui::FontId::proportional(11.5),
            p.accent_text,
        );
        ui.painter().galley(rect.center() - galley.size() * 0.5, galley, p.accent_text);
        ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
    });
}
