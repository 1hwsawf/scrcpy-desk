use eframe::egui::{self, CornerRadius, Margin, RichText, Ui, Vec2};

use crate::adb::{ConnectionKind, DeviceState};
use crate::app::ScrcpyDeskApp;
use crate::ui::icons::Icon;
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, icon_action_button, page_header, status_pill, studio_button,
    studio_text_edit, subtle_card_frame, ButtonVariant,
};

pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    page_header(
        ui,
        p,
        "无线连接",
        "支持局域网 TCP/IP 直连、USB 一键转无线，以及 Android 11+ 无线调试配对",
        |ui| {
            if studio_button(ui, p, "刷新设备", Some(Icon::Refresh), ButtonVariant::Secondary, !app.is_refreshing).clicked() {
                app.refresh_devices();
            }
        },
    );

    let mut connect_target: Option<(String, String)> = None;
    let mut pair_target: Option<(String, String)> = None;
    let mut usb_to_wifi: Option<(String, String)> = None;
    let mut delete_history_idx: Option<usize> = None;

    egui::ScrollArea::vertical()
        .id_salt("wireless_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 16.0;

            // Two-column primary wireless cards (equal height)
            let total_w = ui.available_width();
            let gap = 16.0;
            let col_w = ((total_w - gap) * 0.5).max(280.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Left Column: IP Direct Connect
                ui.allocate_ui(Vec2::new(col_w, 0.0), |ui| {
                    card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(162.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.label(
                                RichText::new("局域网 IP 直连")
                                    .size(15.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new("输入手机的局域网 IP 与调试端口（默认 5555）即可建立无线连接")
                                    .size(12.0)
                                    .color(p.text_secondary),
                            );

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("IP 地址").size(12.0).color(p.text_secondary));
                                    studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.wifi_ip_input,
                                        (col_w - 154.0).max(130.0),
                                        "例如 192.168.1.108",
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("端口").size(12.0).color(p.text_secondary));
                                    studio_text_edit(ui, p, &mut app.wifi_port_input, 76.0, "5555");
                                });
                            });

                            ui.add_space(4.0);
                            let can_connect = !app.wifi_ip_input.trim().is_empty();
                            if studio_button(ui, p, "连接无线设备", Some(Icon::Wifi), ButtonVariant::Primary, can_connect).clicked() {
                                let ip = app.wifi_ip_input.trim();
                                let port = app.wifi_port_input.trim();
                                let full = if ip.contains(':') {
                                    ip.to_string()
                                } else if port.is_empty() {
                                    format!("{}:5555", ip)
                                } else {
                                    format!("{}:{}", ip, port)
                                };
                                connect_target = Some((full, String::new()));
                            }
                        });
                    });
                });

                // Right Column: Android 11+ Wireless Debugging Pairing
                ui.allocate_ui(Vec2::new(col_w, 0.0), |ui| {
                    card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(162.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.label(
                                RichText::new("Android 11+ 无线调试配对")
                                    .size(15.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new("在「开发者选项 → 无线调试 → 使用配对码配对」中查看地址与配对码")
                                    .size(12.0)
                                    .color(p.text_secondary),
                            );

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("配对地址 (IP:端口)").size(12.0).color(p.text_secondary));
                                    studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.pair_addr_input,
                                        (col_w - 168.0).max(130.0),
                                        "192.168.1.108:37891",
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("6 位配对码").size(12.0).color(p.text_secondary));
                                    studio_text_edit(ui, p, &mut app.pair_code_input, 90.0, "123456");
                                });
                            });

                            ui.add_space(4.0);
                            let can_pair = !app.pair_addr_input.trim().is_empty()
                                && !app.pair_code_input.trim().is_empty();
                            if studio_button(ui, p, "配对设备", Some(Icon::Check), ButtonVariant::Secondary, can_pair).clicked() {
                                pair_target = Some((
                                    app.pair_addr_input.trim().to_string(),
                                    app.pair_code_input.trim().to_string(),
                                ));
                            }
                        });
                    });
                });
            });

            // USB-to-Wi-Fi Quick Switch Card (shown whenever USB online devices exist)
            let usb_devices: Vec<(String, String)> = app
                .devices
                .iter()
                .filter(|d| d.state == DeviceState::Online && d.connection == ConnectionKind::Usb)
                .map(|d| (d.serial.clone(), app.device_display_name(d)))
                .collect();

            if !usb_devices.is_empty() {
                card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("USB 一键转无线")
                                    .size(15.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            status_pill(ui, "推荐", p.accent_text, p.accent_soft, false);
                        });
                        ui.label(
                            RichText::new("自动开启设备 5555 调试端口并读取 Wi-Fi IP 建立无线连接，成功后即可拔掉数据线")
                                .size(12.0)
                                .color(p.text_secondary),
                        );

                        for (serial, name) in usb_devices {
                            subtle_card_frame(p).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&name).size(13.5).strong().color(p.text_primary));
                                    ui.label(RichText::new(&serial).monospace().size(11.5).color(p.text_muted));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if studio_button(ui, p, "切换为无线", Some(Icon::Wifi), ButtonVariant::Primary, true).clicked() {
                                            usb_to_wifi = Some((serial, name));
                                        }
                                    });
                                });
                            });
                        }
                    });
                });
            }

            // Saved Wireless History Card
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("历史无线设备")
                                .size(15.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("{} 条记录", app.config.wireless_history.len()))
                                .size(12.0)
                                .color(p.text_muted),
                        );
                    });

                    if app.config.wireless_history.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("暂无历史记录。成功连接过的无线设备会自动保存在此处，方便下次一键重连。")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                    } else {
                        for (idx, entry) in app.config.wireless_history.iter().enumerate() {
                            if idx > 0 {
                                horizontal_divider(ui, p);
                            }
                            egui::Frame::new()
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(4, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            ui.label(
                                                RichText::new(&entry.label)
                                                    .size(13.5)
                                                    .strong()
                                                    .color(p.text_primary),
                                            );
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&entry.address)
                                                        .monospace()
                                                        .size(12.0)
                                                        .color(p.text_secondary),
                                                );
                                                ui.label(
                                                    RichText::new(format!("· 上次连接 {}", entry.last_connected))
                                                        .size(11.5)
                                                        .color(p.text_muted),
                                                );
                                            });
                                        });

                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if icon_action_button(ui, p, Icon::Trash, "移除记录", false, true, true).clicked() {
                                                delete_history_idx = Some(idx);
                                            }
                                            if studio_button(ui, p, "一键重连", Some(Icon::Wifi), ButtonVariant::Secondary, true).clicked() {
                                                connect_target = Some((entry.address.clone(), entry.label.clone()));
                                            }
                                        });
                                    });
                                });
                        }
                    }
                });
            });
        });

    if let Some((addr, label)) = connect_target {
        app.connect_wireless_address(&addr, &label);
    }
    if let Some((addr, code)) = pair_target {
        app.pair_wireless_device(&addr, &code);
    }
    if let Some((serial, name)) = usb_to_wifi {
        app.switch_usb_to_wifi(&serial, &name);
    }
    if let Some(idx) = delete_history_idx {
        if idx < app.config.wireless_history.len() {
            app.config.wireless_history.remove(idx);
            app.save_config();
        }
    }
}
