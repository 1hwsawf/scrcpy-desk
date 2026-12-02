use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    Ui, Vec2,
};
use qrcode::{Color as QrColor, QrCode};

use crate::adb::{ConnectionKind, DeviceState};
use crate::app::ScrcpyDeskApp;
use crate::ui::icons::Icon;
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, icon_action_button, page_header, status_pill, studio_button,
    studio_button_sized, studio_text_edit, subtle_card_frame, ButtonVariant,
};

/// Wireless Connection Page:
/// - Native Android 11+ QR Code Pairing (`WIFI:T:ADB;S:...;P:...;;`) with live mDNS discovery
/// - Top-down stacked full-width forms (Label ABOVE full-width input + ample inline validation room)
/// - USB auto-Wi-Fi quick-switch card & recent wireless history
pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    if app.qr_pairing.is_none() {
        app.start_qr_pairing();
    }

    page_header(
        ui,
        p,
        "无线连接与扫码配对",
        "支持 Android 11+ 扫码一键配对、局域网 IP 直连、配对码配对，以及有线接入自动转无线",
        |ui| {
            if studio_button(
                ui,
                p,
                "刷新设备",
                Some(Icon::Refresh),
                ButtonVariant::Secondary,
                !app.is_refreshing,
            )
            .clicked()
            {
                app.refresh_devices();
            }
        },
    );

    let mut connect_target: Option<(String, String)> = None;
    let mut pair_target: Option<(String, String)> = None;
    let mut usb_to_wifi: Option<(String, String)> = None;
    let mut delete_history_idx: Option<usize> = None;
    let mut trigger_regen_qr = false;

    let avail_w = ui.available_width();
    let content_w = avail_w.min(980.0).max(560.0);
    let side_pad = ((avail_w - content_w) * 0.5).max(0.0);

    egui::ScrollArea::vertical()
        .id_salt("wireless_scroll_v5")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(side_pad);
                ui.allocate_ui_with_layout(
                    Vec2::new(content_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(content_w);
                        ui.spacing_mut().item_spacing.y = 16.0;

                        // ─── 1. QR Code Wireless Pairing Card ────────────────────
                        if let Some(session) = app.qr_pairing.clone() {
                            card_frame(p).inner_margin(Margin::same(18)).show(ui, |ui| {
                                let inner_w = content_w - 38.0;
                                ui.set_width(inner_w);

                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 20.0;

                                    // Left: Crisp white-backed scannable QR code (always white quiet-zone for camera reliability!)
                                    let qr_box_size = 148.0;
                                    let (qr_rect, _) = ui.allocate_exact_size(
                                        Vec2::splat(qr_box_size),
                                        Sense::hover(),
                                    );
                                    paint_qr_code(ui.painter(), qr_rect, &session.payload);

                                    // Right: Instructions + Live mDNS Status + Refresh QR button
                                    let info_w = (inner_w - qr_box_size - 20.0).max(260.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(info_w, qr_box_size),
                                        egui::Layout::top_down(egui::Align::LEFT),
                                        |ui| {
                                            ui.set_width(info_w);
                                            ui.spacing_mut().item_spacing.y = 8.0;

                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new("扫码无线连接（Android 11+）")
                                                        .size(15.5)
                                                        .strong()
                                                        .color(p.text_primary),
                                                );
                                                status_pill(
                                                    ui,
                                                    "免输 IP · 自动配对并连接",
                                                    p.accent_text,
                                                    p.accent_soft,
                                                    false,
                                                );
                                            });

                                            ui.label(
                                                RichText::new("1. 确保手机与电脑处于同一 Wi-Fi 局域网")
                                                    .size(12.0)
                                                    .color(p.text_secondary),
                                            );
                                            ui.label(
                                                RichText::new("2. 手机打开「开发者选项 → 无线调试 → 使用二维码配对设备」直接扫描左侧二维码")
                                                    .size(12.0)
                                                    .color(p.text_secondary),
                                            );
                                            ui.label(
                                                RichText::new("3. 扫码后程序将通过局域网 mDNS 自动完成配对与无线连接")
                                                    .size(12.0)
                                                    .color(p.text_secondary),
                                            );

                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                let (st_fg, st_bg) = if session.is_paired {
                                                    (p.success, p.success_soft)
                                                } else {
                                                    (p.accent_text, p.accent_soft)
                                                };
                                                status_pill(ui, &session.status, st_fg, st_bg, true);

                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if studio_button(
                                                            ui,
                                                            p,
                                                            "刷新二维码",
                                                            Some(Icon::Refresh),
                                                            ButtonVariant::Secondary,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            trigger_regen_qr = true;
                                                        }
                                                    },
                                                );
                                            });
                                        },
                                    );
                                });
                            });
                        }

                        // ─── 2. Two-Column Top-Down Stacked Full-Width Forms ─────
                        let gap = 16.0;
                        let col_w = ((content_w - gap) * 0.5).max(260.0);
                        let field_w = (col_w - 38.0).max(200.0);

                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;

                            // Left Form: 局域网 IP 直连 (Stacked top-down, full-width inputs)
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    card_frame(p).inner_margin(Margin::same(18)).show(ui, |ui| {
                                        ui.set_width(field_w);
                                        ui.set_min_height(246.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(field_w);
                                            ui.spacing_mut().item_spacing.y = 6.0;

                                            ui.label(
                                                RichText::new("局域网 IP 直连")
                                                    .size(15.0)
                                                    .strong()
                                                    .color(p.text_primary),
                                            );
                                            ui.label(
                                                RichText::new("输入已开启无线调试的手机 IP 与端口建立连接")
                                                    .size(11.5)
                                                    .color(p.text_muted),
                                            );

                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new("设备局域网 IP 地址")
                                                    .size(12.0)
                                                    .strong()
                                                    .color(p.text_secondary),
                                            );
                                            let ip_edit = studio_text_edit(
                                                ui,
                                                p,
                                                &mut app.wifi_ip_input,
                                                field_w,
                                                "例如 192.168.1.108",
                                            );
                                            let ip_trimmed = app.wifi_ip_input.trim();
                                            let ip_invalid = !ip_trimmed.is_empty()
                                                && !ip_trimmed.contains('.')
                                                && !ip_trimmed.contains(':');
                                            if ip_invalid {
                                                ui.label(
                                                    RichText::new("请输入有效的局域网 IPv4 地址（例如 192.168.1.108）")
                                                        .size(11.0)
                                                        .color(p.danger),
                                                );
                                            } else {
                                                ui.label(
                                                    RichText::new("支持直接粘贴 IP:端口，此时自动忽略下方端口")
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                );
                                            }

                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new("连接端口")
                                                    .size(12.0)
                                                    .strong()
                                                    .color(p.text_secondary),
                                            );
                                            let port_edit = studio_text_edit(
                                                ui,
                                                p,
                                                &mut app.wifi_port_input,
                                                field_w,
                                                "默认 5555",
                                            );
                                            let port_trimmed = app.wifi_port_input.trim();
                                            let port_invalid = !port_trimmed.is_empty()
                                                && port_trimmed.parse::<u16>().is_err();
                                            if port_invalid {
                                                ui.label(
                                                    RichText::new("端口号需为 1–65535 之间的整数")
                                                        .size(11.0)
                                                        .color(p.danger),
                                                );
                                            } else {
                                                ui.label(
                                                    RichText::new("USB 转无线默认 5555；Android 11+ 请看无线调试页端口")
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                );
                                            }

                                            ui.add_space(8.0);
                                            let can_connect =
                                                !ip_trimmed.is_empty() && !ip_invalid && !port_invalid;
                                            let submit_enter = (ip_edit.lost_focus()
                                                || port_edit.lost_focus())
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                            if (studio_button_sized(
                                                ui,
                                                p,
                                                "连接无线设备",
                                                Some(Icon::Wifi),
                                                ButtonVariant::Primary,
                                                can_connect,
                                                Some(field_w),
                                                36.0,
                                            )
                                            .clicked()
                                                || submit_enter)
                                                && can_connect
                                            {
                                                let full = if ip_trimmed.contains(':') {
                                                    ip_trimmed.to_string()
                                                } else if port_trimmed.is_empty() {
                                                    format!("{}:5555", ip_trimmed)
                                                } else {
                                                    format!("{}:{}", ip_trimmed, port_trimmed)
                                                };
                                                connect_target = Some((full, String::new()));
                                            }
                                        });
                                    });
                                },
                            );

                            // Right Form: Android 11+ 配对码配对 (Stacked top-down, full-width inputs)
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    card_frame(p).inner_margin(Margin::same(18)).show(ui, |ui| {
                                        ui.set_width(field_w);
                                        ui.set_min_height(246.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(field_w);
                                            ui.spacing_mut().item_spacing.y = 6.0;

                                            ui.label(
                                                RichText::new("配对码无线配对（Android 11+）")
                                                    .size(15.0)
                                                    .strong()
                                                    .color(p.text_primary),
                                            );
                                            ui.label(
                                                RichText::new("无法扫码时，可在「使用配对码配对设备」中手动输入")
                                                    .size(11.5)
                                                    .color(p.text_muted),
                                            );

                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new("配对地址 (IP:配对端口)")
                                                    .size(12.0)
                                                    .strong()
                                                    .color(p.text_secondary),
                                            );
                                            studio_text_edit(
                                                ui,
                                                p,
                                                &mut app.pair_addr_input,
                                                field_w,
                                                "例如 192.168.1.108:37891",
                                            );
                                            let p_addr = app.pair_addr_input.trim();
                                            let addr_invalid =
                                                !p_addr.is_empty() && !p_addr.contains(':');
                                            if addr_invalid {
                                                ui.label(
                                                    RichText::new("配对地址必须包含冒号和配对端口（如 192.168.1.108:37891）")
                                                        .size(11.0)
                                                        .color(p.danger),
                                                );
                                            } else {
                                                ui.label(
                                                    RichText::new("填写手机弹窗中显示的 IP 地址和配对端口")
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                );
                                            }

                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new("6 位无线配对码")
                                                    .size(12.0)
                                                    .strong()
                                                    .color(p.text_secondary),
                                            );
                                            let code_edit = studio_text_edit(
                                                ui,
                                                p,
                                                &mut app.pair_code_input,
                                                field_w,
                                                "输入 6 位数字配对码",
                                            );
                                            let p_code = app.pair_code_input.trim();
                                            let code_invalid = !p_code.is_empty()
                                                && (p_code.len() != 6
                                                    || !p_code.bytes().all(|b| b.is_ascii_digit()));
                                            if code_invalid {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "配对码应为 6 位纯数字（当前已输入 {} 位）",
                                                        p_code.chars().count()
                                                    ))
                                                    .size(11.0)
                                                    .color(p.danger),
                                                );
                                            } else {
                                                ui.label(
                                                    RichText::new("配对成功后会自动刷新设备，也可在左侧输入端口直连")
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                );
                                            }

                                            ui.add_space(8.0);
                                            let can_pair = !p_addr.is_empty()
                                                && !p_code.is_empty()
                                                && !addr_invalid
                                                && !code_invalid;
                                            let pair_enter = code_edit.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                            if (studio_button_sized(
                                                ui,
                                                p,
                                                "配对设备",
                                                Some(Icon::Check),
                                                ButtonVariant::Secondary,
                                                can_pair,
                                                Some(field_w),
                                                36.0,
                                            )
                                            .clicked()
                                                || pair_enter)
                                                && can_pair
                                            {
                                                pair_target = Some((
                                                    p_addr.to_string(),
                                                    p_code.to_string(),
                                                ));
                                            }
                                        });
                                    });
                                },
                            );
                        });

                        // ─── 3. USB Auto-Wi-Fi & Manual Quick-Switch Card ────────
                        let usb_devices: Vec<(String, String)> = app
                            .devices
                            .iter()
                            .filter(|d| {
                                d.state == DeviceState::Online && d.connection == ConnectionKind::Usb
                            })
                            .map(|d| (d.serial.clone(), app.device_display_name(d)))
                            .collect();

                        card_frame(p).inner_margin(Margin::same(16)).show(ui, |ui| {
                            let inner_w = content_w - 34.0;
                            ui.set_width(inner_w);
                            ui.vertical(|ui| {
                                ui.set_width(inner_w);
                                ui.spacing_mut().item_spacing.y = 9.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("有线自动转无线调试")
                                            .size(14.5)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    if app.config.auto_wifi_on_usb {
                                        status_pill(
                                            ui,
                                            "自动开启已启用",
                                            p.success,
                                            p.success_soft,
                                            true,
                                        );
                                    } else {
                                        status_pill(
                                            ui,
                                            "手动模式",
                                            p.text_muted,
                                            p.surface_subtle,
                                            false,
                                        );
                                    }
                                });
                                ui.label(
                                    RichText::new("使用 USB 数据线连接手机后，将自动执行 tcpip:5555 并连接手机局域网 Wi-Fi，成功后即可拔掉数据线（可在设置中开关）")
                                        .size(12.0)
                                        .color(p.text_secondary),
                                );

                                if !usb_devices.is_empty() {
                                    for (serial, name) in usb_devices {
                                        subtle_card_frame(p).show(ui, |ui| {
                                            ui.set_width(inner_w - 30.0);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&name)
                                                        .size(13.0)
                                                        .strong()
                                                        .color(p.text_primary),
                                                );
                                                ui.label(
                                                    RichText::new(&serial)
                                                        .monospace()
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if studio_button(
                                                            ui,
                                                            p,
                                                            "立即转为无线",
                                                            Some(Icon::Wifi),
                                                            ButtonVariant::Primary,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            usb_to_wifi = Some((serial, name));
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    }
                                }
                            });
                        });

                        // ─── 4. Saved Wireless History Card ──────────────────────
                        card_frame(p).inner_margin(Margin::same(16)).show(ui, |ui| {
                            let inner_w = content_w - 34.0;
                            ui.set_width(inner_w);
                            ui.vertical(|ui| {
                                ui.set_width(inner_w);
                                ui.spacing_mut().item_spacing.y = 8.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("历史无线设备")
                                            .size(14.5)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} 条记录",
                                            app.config.wireless_history.len()
                                        ))
                                        .size(12.0)
                                        .color(p.text_muted),
                                    );
                                });

                                if app.config.wireless_history.is_empty() {
                                    ui.label(
                                        RichText::new("暂无历史记录。成功连接过的无线设备会自动保存在此处，方便下次一键重连。")
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                } else {
                                    for (idx, entry) in
                                        app.config.wireless_history.iter().enumerate()
                                    {
                                        if idx > 0 {
                                            horizontal_divider(ui, p);
                                        }
                                        Frame::new()
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(2, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(inner_w - 4.0);
                                                ui.horizontal(|ui| {
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 2.0;
                                                        ui.label(
                                                            RichText::new(&entry.label)
                                                                .size(13.0)
                                                                .strong()
                                                                .color(p.text_primary),
                                                        );
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(&entry.address)
                                                                    .monospace()
                                                                    .size(11.5)
                                                                    .color(p.text_secondary),
                                                            );
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "· 上次连接 {}",
                                                                    entry.last_connected
                                                                ))
                                                                .size(11.0)
                                                                .color(p.text_muted),
                                                            );
                                                        });
                                                    });

                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if icon_action_button(
                                                                ui,
                                                                p,
                                                                Icon::Trash,
                                                                "移除记录",
                                                                false,
                                                                true,
                                                                true,
                                                            )
                                                            .clicked()
                                                            {
                                                                delete_history_idx = Some(idx);
                                                            }
                                                            if studio_button(
                                                                ui,
                                                                p,
                                                                "一键重连",
                                                                Some(Icon::Wifi),
                                                                ButtonVariant::Secondary,
                                                                true,
                                                            )
                                                            .clicked()
                                                            {
                                                                connect_target = Some((
                                                                    entry.address.clone(),
                                                                    entry.label.clone(),
                                                                ));
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                    }
                                }
                            });
                        });

                        ui.add_space(12.0);
                    },
                );
            });
        });

    if trigger_regen_qr {
        app.start_qr_pairing();
    }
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

/// Paints a crisp, camera-scannable QR code on a guaranteed pure-white quiet-zone container.
fn paint_qr_code(painter: &egui::Painter, rect: Rect, payload: &str) {
    painter.rect(
        rect,
        CornerRadius::same(12),
        Color32::WHITE,
        Stroke::new(1.0_f32, Color32::from_rgb(0xE2, 0xE8, 0xF0)),
        StrokeKind::Inside,
    );

    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        return;
    };
    let dim = code.width();
    if dim == 0 {
        return;
    }

    let quiet = 10.0;
    let draw_area = rect.shrink(quiet);
    let cell = draw_area.width() / (dim as f32);
    let dark = Color32::from_rgb(0x11, 0x18, 0x27);

    for y in 0..dim {
        for x in 0..dim {
            if code[(x, y)] == QrColor::Dark {
                let min = Pos2::new(
                    draw_area.left() + x as f32 * cell,
                    draw_area.top() + y as f32 * cell,
                );
                let max = Pos2::new(min.x + cell + 0.35, min.y + cell + 0.35);
                painter.rect_filled(Rect::from_min_max(min, max), CornerRadius::ZERO, dark);
            }
        }
    }
}
