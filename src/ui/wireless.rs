use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Order, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};
use qrcode::{Color as QrColor, QrCode};

use crate::adb::{self, ConnectionKind, DeviceState};
use crate::app::{ActiveTab, ScrcpyDeskApp};
use crate::i18n::t;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::liquid_glass;
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, studio_text_edit, ButtonVariant};

/// iOS 26 Wireless Pairing & LAN Connection sheet:
/// - Positioned cleanly below `y=102` on portrait (`58px` on wide desktop)
/// - Grouped iOS `--app-card` layout, `adb::normalize_address` live validation,
///   Enter-key submission on all inputs, and Copy address buttons on paired/history entries.
pub fn render_wireless_sheet(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if app.qr_pairing.is_none() {
        app.start_qr_pairing();
    }
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let is_portrait = screen.width() < 680.0;
    let top_inset = if is_portrait { 104.0 } else { 58.0 };
    let sheet_rect = Rect::from_min_max(
        Pos2::new(screen.left() + 10.0, screen.top() + top_inset),
        Pos2::new(screen.right() - 10.0, screen.bottom() - 10.0),
    );

    let modal_blocked = app.show_close_dialog
        || app.editing_alias_serial.is_some()
        || app.editing_app_override.is_some()
        || app.device_dropdown_open
        || app.cc_open
        || app.lock_open
        || app.spotlight_open
        || app.switcher_open
        || app.show_shortcuts_modal
        || app.confirm_reset_settings;
    let mut close_sheet = !modal_blocked
        && (ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || (!ctx.wants_keyboard_input()
                && !ctx.memory(|m| m.any_popup_open())
                && ctx.input(|i| i.pointer.secondary_clicked())));
    let mut connect_target: Option<(String, String)> = None;
    let mut pair_target: Option<(String, String)> = None;
    let mut usb_to_wifi: Option<(String, String)> = None;
    let mut copy_addr_req: Option<String> = None;
    let mut trigger_regen_qr = false;

    let open_t = (app.tab_switched_at.elapsed().as_secs_f32() / 0.24).clamp(0.0, 1.0);
    if open_t < 1.0 {
        ctx.request_repaint();
    }
    let ease = crate::app::cubic_bezier_spring(open_t);
    let y_off = (1.0 - ease) * 24.0;

    let sheet_bg = if app.config.reduce_transparency {
        p.canvas
    } else if p.is_dark {
        Color32::from_rgba_unmultiplied(0x14, 0x16, 0x1E, 236)
    } else {
        Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF7, 240)
    };
    let card_bg = if app.config.reduce_transparency {
        p.surface
    } else if p.is_dark {
        Color32::from_rgba_unmultiplied(0x1E, 0x22, 0x2C, 224)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 236)
    };

    egui::Area::new(egui::Id::new("wireless_sheet_v6"))
        .order(Order::Middle)
        .fixed_pos(Pos2::new(sheet_rect.left(), sheet_rect.top() + y_off))
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(ease.max(0.05));
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            Frame::new()
                .fill(sheet_bg)
                .stroke(Stroke::new(1.0_f32, p.border_strong))
                .corner_radius(CornerRadius::same(24))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    let inner = sheet_rect.size() - Vec2::new(28.0, 20.0);
                    ui.set_min_size(inner);
                    ui.set_max_size(inner);

                    // Grabber pill handle
                    let (hr, hresp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 14.0),
                        Sense::click_and_drag(),
                    );
                    ui.painter().rect_filled(
                        Rect::from_center_size(hr.center(), Vec2::new(38.0, 4.0)),
                        CornerRadius::same(2),
                        p.border_strong,
                    );
                    if hresp.clicked() || (hresp.dragged() && hresp.drag_delta().y > 10.0) {
                        close_sheet = true;
                    }

                    // Header row (iOS back pill + Bold Title)
                    ui.horizontal(|ui| {
                        let (br, bresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        ui.painter().rect_filled(
                            br,
                            CornerRadius::same(15),
                            if bresp.hovered() {
                                p.surface_hover
                            } else {
                                p.surface_subtle
                            },
                        );
                        if bresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(br.center(), Vec2::splat(15.0)),
                            Icon::ArrowBack,
                            p.accent,
                        );
                        if bresp.clicked() {
                            close_sheet = true;
                        }
                        ui.label(
                            RichText::new(t(lang, "无线连接与扫码配对", "Wireless & QR Pairing"))
                                .size(17.5)
                                .strong()
                                .color(p.text_primary),
                        );
                    });

                    ui.add_space(8.0);

                    egui::ScrollArea::vertical()
                        .id_salt("wireless_scroll_v6")
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;

                            // 1. Android 11+ QR Code Pairing (--app-card style)
                            if let Some(session) = app.qr_pairing.clone() {
                                Frame::new()
                                    .fill(card_bg)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(20))
                                    .shadow(if p.is_dark { egui::Shadow::NONE } else { p.card_shadow })
                                    .inner_margin(Margin::same(16))
                                    .show(ui, |ui| {
                                        ui.set_width((inner.x - 32.0).max(200.0));
                                        ui.vertical_centered(|ui| {
                                            render_card_badge_header(
                                                ui,
                                                p,
                                                Color32::from_rgb(0x00, 0x7A, 0xFF),
                                                Icon::Camera,
                                                t(
                                                    lang,
                                                    "扫码无线配对 (Android 11+)",
                                                    "QR Code Wireless Pairing (Android 11+)",
                                                ),
                                            );
                                            ui.add_space(10.0);
                                            let (qr_rect, _) = ui.allocate_exact_size(
                                                Vec2::splat(154.0),
                                                Sense::hover(),
                                            );
                                            paint_qr_code(ui.painter(), qr_rect, &session.payload);
                                            ui.add_space(8.0);
                                            ui.label(
                                                RichText::new(&session.status)
                                                    .size(12.0)
                                                    .color(if session.is_paired {
                                                        p.success
                                                    } else {
                                                        p.accent_text
                                                    }),
                                            );
                                            ui.label(
                                                RichText::new(t(
                                                    lang,
                                                    "手机路径：开发者选项 → 无线调试 → 使用二维码配对",
                                                    "Phone: Developer options → Wireless debugging → Pair with QR",
                                                ))
                                                .size(11.0)
                                                .color(p.text_muted),
                                            );
                                            ui.add_space(8.0);
                                            if studio_button(
                                                ui,
                                                p,
                                                t(lang, "刷新配对码", "Refresh QR"),
                                                Some(Icon::Refresh),
                                                ButtonVariant::Secondary,
                                                true,
                                            )
                                            .clicked()
                                            {
                                                trigger_regen_qr = true;
                                            }
                                        });
                                    });
                            }

                            // 2. USB quick switch to Wi-Fi (--app-card)
                            let usb_devs: Vec<_> = app
                                .devices
                                .iter()
                                .filter(|d| {
                                    d.state == DeviceState::Online
                                        && d.connection == ConnectionKind::Usb
                                })
                                .cloned()
                                .collect();
                            if !usb_devs.is_empty() {
                                Frame::new()
                                    .fill(card_bg)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(20))
                                    .inner_margin(Margin::same(14))
                                    .show(ui, |ui| {
                                        ui.set_width((inner.x - 28.0).max(200.0));
                                        render_card_badge_header(
                                            ui,
                                            p,
                                            Color32::from_rgb(0x34, 0xC7, 0x59),
                                            Icon::Usb,
                                            t(lang, "有线设备一键转无线", "Switch USB to Wi-Fi"),
                                        );
                                        ui.add_space(6.0);
                                        for dev in &usb_devs {
                                            let name = app.device_display_name(dev);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&name)
                                                        .size(13.0)
                                                        .color(p.text_primary),
                                                );
                                                if let Some(ip) = &dev.wifi_ip {
                                                    ui.label(
                                                        RichText::new(ip)
                                                            .monospace()
                                                            .size(11.5)
                                                            .color(p.text_muted),
                                                    );
                                                }
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if studio_button(
                                                            ui,
                                                            p,
                                                            t(lang, "开启无线", "Enable Wi-Fi"),
                                                            Some(Icon::Wifi),
                                                            ButtonVariant::Secondary,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            usb_to_wifi =
                                                                Some((dev.serial.clone(), name));
                                                        }
                                                    },
                                                );
                                            });
                                        }
                                    });
                            }

                            // 3. Paired / Connected Wireless Addresses (with Copy button)
                            let wifi_devs: Vec<_> = app
                                .devices
                                .iter()
                                .filter(|d| {
                                    d.state == DeviceState::Online
                                        && d.connection == ConnectionKind::Wifi
                                })
                                .cloned()
                                .collect();
                            if !wifi_devs.is_empty() {
                                Frame::new()
                                    .fill(card_bg)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(20))
                                    .inner_margin(Margin::same(14))
                                    .show(ui, |ui| {
                                        ui.set_width((inner.x - 28.0).max(200.0));
                                        render_card_badge_header(
                                            ui,
                                            p,
                                            Color32::from_rgb(0x58, 0x56, 0xD6),
                                            Icon::Wifi,
                                            t(lang, "已配对无线设备", "Paired Wireless Devices"),
                                        );
                                        ui.add_space(6.0);
                                        for dev in &wifi_devs {
                                            let name = app.device_display_name(dev);
                                            let addr_display = dev
                                                .wifi_ip
                                                .as_deref()
                                                .filter(|s| !s.is_empty())
                                                .unwrap_or(&dev.serial)
                                                .to_string();
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&name)
                                                        .size(13.0)
                                                        .color(p.text_primary),
                                                );
                                                ui.label(
                                                    RichText::new(&addr_display)
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(p.text_secondary),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if copy_icon_btn(
                                                            ui,
                                                            ctx,
                                                            p,
                                                            t(lang, "复制配对地址", "Copy address"),
                                                        )
                                                        .clicked()
                                                        {
                                                            copy_addr_req =
                                                                Some(addr_display.clone());
                                                        }
                                                    },
                                                );
                                            });
                                        }
                                    });
                            }

                            // 4. Direct LAN IP Connect (with adb::normalize_address validation & Enter submit)
                            Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(20))
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_width((inner.x - 28.0).max(200.0));
                                    render_card_badge_header(
                                        ui,
                                        p,
                                        Color32::from_rgb(0x0A, 0x84, 0xFF),
                                        Icon::Wifi,
                                        t(lang, "局域网 IP 直连", "Direct LAN IP Connect"),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(t(
                                            lang,
                                            "IP 地址或 IP:端口",
                                            "IP Address or IP:Port",
                                        ))
                                        .size(11.5)
                                        .color(p.text_secondary),
                                    );
                                    let ip_resp = studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.wifi_ip_input,
                                        ui.available_width(),
                                        "192.168.10.7",
                                    );
                                    ui.label(
                                        RichText::new(t(lang, "端口（默认 5555）", "Port (default 5555)"))
                                            .size(11.5)
                                            .color(p.text_secondary),
                                    );
                                    let port_resp = studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.wifi_port_input,
                                        ui.available_width(),
                                        "5555",
                                    );

                                    let raw_ip = app.wifi_ip_input.trim();
                                    let combined_raw = if raw_ip.is_empty() {
                                        String::new()
                                    } else if raw_ip.contains(':') {
                                        raw_ip.to_string()
                                    } else {
                                        let port = app.wifi_port_input.trim();
                                        let port = if port.is_empty() { "5555" } else { port };
                                        format!("{}:{}", raw_ip, port)
                                    };
                                    let validated = if combined_raw.is_empty() {
                                        None
                                    } else {
                                        Some(adb::normalize_address(&combined_raw))
                                    };

                                    match &validated {
                                        Some(Ok(norm)) => {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!("✓ {}", norm))
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(p.success),
                                                );
                                                if copy_icon_btn(
                                                    ui,
                                                    ctx,
                                                    p,
                                                    t(lang, "复制目标地址", "Copy normalized address"),
                                                )
                                                .clicked()
                                                {
                                                    copy_addr_req = Some(norm.clone());
                                                }
                                            });
                                        }
                                        Some(Err(err_msg)) => {
                                            ui.label(
                                                RichText::new(err_msg)
                                                    .size(11.5)
                                                    .color(p.danger),
                                            );
                                        }
                                        None => {}
                                    }

                                    let valid_addr = validated.and_then(|r| r.ok());
                                    let can_conn = valid_addr.is_some();
                                    let enter_submit = (ip_resp.lost_focus() || port_resp.lost_focus())
                                        && ctx.input(|i| i.key_pressed(egui::Key::Enter));

                                    if (studio_button(
                                        ui,
                                        p,
                                        t(lang, "立即连接", "Connect"),
                                        Some(Icon::Wifi),
                                        ButtonVariant::Primary,
                                        can_conn,
                                    )
                                    .clicked()
                                        || enter_submit)
                                        && can_conn
                                    {
                                        if let Some(addr) = valid_addr {
                                            connect_target = Some((addr, "无线设备".to_string()));
                                        }
                                    }
                                });

                            // 5. Pairing Code Form (with adb::normalize_address validation, Enter submit & Copy)
                            Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(20))
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_width((inner.x - 28.0).max(200.0));
                                    render_card_badge_header(
                                        ui,
                                        p,
                                        Color32::from_rgb(0xFF, 0x95, 0x00),
                                        Icon::Layers,
                                        t(lang, "配对码配对", "Pair with Pairing Code"),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(t(
                                            lang,
                                            "配对地址 (IP:端口)",
                                            "Pairing Address (IP:Port)",
                                        ))
                                        .size(11.5)
                                        .color(p.text_secondary),
                                    );
                                    let paddr_resp = studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.pair_addr_input,
                                        ui.available_width(),
                                        "192.168.10.7:37123",
                                    );
                                    ui.label(
                                        RichText::new(t(lang, "6 位配对码", "6-digit Pairing Code"))
                                            .size(11.5)
                                            .color(p.text_secondary),
                                    );
                                    let pcode_resp = studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.pair_code_input,
                                        ui.available_width(),
                                        "123456",
                                    );

                                    let paddr_raw = app.pair_addr_input.trim();
                                    let pcode_raw = app.pair_code_input.trim();
                                    let pair_addr_check = if paddr_raw.is_empty() {
                                        None
                                    } else if !paddr_raw.contains(':') {
                                        Some(Err(t(
                                            lang,
                                            "配对地址必须包含无线调试界面显示的端口号（例如 IP:37123）",
                                            "Pairing address must include port (e.g. IP:37123)",
                                        )
                                        .to_string()))
                                    } else {
                                        Some(adb::normalize_address(paddr_raw))
                                    };

                                    match &pair_addr_check {
                                        Some(Ok(norm)) => {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!("✓ {}", norm))
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(p.success),
                                                );
                                                if copy_icon_btn(
                                                    ui,
                                                    ctx,
                                                    p,
                                                    t(lang, "复制配对地址", "Copy pairing address"),
                                                )
                                                .clicked()
                                                {
                                                    copy_addr_req = Some(norm.clone());
                                                }
                                            });
                                        }
                                        Some(Err(err_msg)) => {
                                            ui.label(
                                                RichText::new(err_msg)
                                                    .size(11.5)
                                                    .color(p.danger),
                                            );
                                        }
                                        None => {}
                                    }

                                    let valid_paddr = pair_addr_check.and_then(|r| r.ok());
                                    let valid_code = !pcode_raw.is_empty()
                                        && pcode_raw.chars().all(|c| c.is_ascii_digit());
                                    if !pcode_raw.is_empty() && !valid_code {
                                        ui.label(
                                            RichText::new(t(
                                                lang,
                                                "配对码应为纯数字",
                                                "Pairing code must be digits",
                                            ))
                                            .size(11.5)
                                            .color(p.danger),
                                        );
                                    }

                                    let can_pair = valid_paddr.is_some() && valid_code;
                                    let enter_pair = (paddr_resp.lost_focus()
                                        || pcode_resp.lost_focus())
                                        && ctx.input(|i| i.key_pressed(egui::Key::Enter));

                                    if (studio_button(
                                        ui,
                                        p,
                                        t(lang, "配对", "Pair"),
                                        Some(Icon::Check),
                                        ButtonVariant::Secondary,
                                        can_pair,
                                    )
                                    .clicked()
                                        || enter_pair)
                                        && can_pair
                                    {
                                        if let Some(addr) = valid_paddr {
                                            pair_target = Some((addr, pcode_raw.to_string()));
                                        }
                                    }
                                });

                            // 6. Recent Wireless History (with Copy & Reconnect)
                            if !app.config.wireless_history.is_empty() {
                                Frame::new()
                                    .fill(card_bg)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(20))
                                    .inner_margin(Margin::same(14))
                                    .show(ui, |ui| {
                                        ui.set_width((inner.x - 28.0).max(200.0));
                                        render_card_badge_header(
                                            ui,
                                            p,
                                            Color32::from_rgb(0x8E, 0x8E, 0x93),
                                            Icon::Clock,
                                            t(lang, "历史无线连接", "Recent Connections"),
                                        );
                                        ui.add_space(6.0);
                                        for h in app.config.wireless_history.clone() {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        RichText::new(&h.label)
                                                            .size(12.5)
                                                            .strong()
                                                            .color(p.text_primary),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} · {}",
                                                            h.address, h.last_connected
                                                        ))
                                                        .monospace()
                                                        .size(11.0)
                                                        .color(p.text_muted),
                                                    );
                                                });
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if studio_button(
                                                            ui,
                                                            p,
                                                            t(lang, "重连", "Connect"),
                                                            None,
                                                            ButtonVariant::Secondary,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            connect_target =
                                                                Some((h.address.clone(), h.label.clone()));
                                                        }
                                                        if copy_icon_btn(
                                                            ui,
                                                            ctx,
                                                            p,
                                                            t(lang, "复制地址", "Copy address"),
                                                        )
                                                        .clicked()
                                                        {
                                                            copy_addr_req = Some(h.address.clone());
                                                        }
                                                    },
                                                );
                                            });
                                        }
                                    });
                            }
                        });
                });
        });

    if let Some(addr_to_copy) = copy_addr_req {
        app.copy_to_clipboard(
            ctx,
            &addr_to_copy,
            t(lang, "已复制无线地址到剪贴板", "Address copied to clipboard"),
        );
    }
    if close_sheet {
        app.switch_tab(ActiveTab::Deck);
    }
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
}

fn render_card_badge_header(
    ui: &mut egui::Ui,
    p: &Palette,
    badge_bg: Color32,
    icon: Icon,
    title: &str,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (br, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        liquid_glass::draw_squircle_filled(ui.painter(), br, badge_bg, 4.75);
        draw_icon(
            ui.painter(),
            Rect::from_center_size(br.center(), Vec2::splat(14.5)),
            icon,
            Color32::WHITE,
        );
        ui.label(
            RichText::new(title)
                .size(13.5)
                .strong()
                .color(p.text_primary),
        );
    });
}

fn copy_icon_btn(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &Palette,
    tip: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(7), p.accent_soft);
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    draw_icon(
        ui.painter(),
        Rect::from_center_size(r.center(), Vec2::splat(13.5)),
        Icon::Layers,
        if resp.hovered() { p.accent } else { p.text_muted },
    );
    resp.on_hover_text(tip)
}

/// Renders a high-contrast, white-backed scannable QR code directly via egui Painter.
fn paint_qr_code(painter: &egui::Painter, rect: Rect, payload: &str) {
    painter.rect(
        rect,
        CornerRadius::same(14),
        Color32::WHITE,
        Stroke::new(1.0_f32, Color32::from_rgb(0xE2, 0xE8, 0xF0)),
        StrokeKind::Inside,
    );

    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        return;
    };
    let width = code.width();
    if width == 0 {
        return;
    }
    let quiet = 2usize;
    let total = width + quiet * 2;
    let cell = (rect.width().min(rect.height()) - 12.0) / total as f32;
    let start_x = rect.center().x - (total as f32 * cell) * 0.5;
    let start_y = rect.center().y - (total as f32 * cell) * 0.5;

    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == QrColor::Dark {
                let px = start_x + (x + quiet) as f32 * cell;
                let py = start_y + (y + quiet) as f32 * cell;
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(px, py), Vec2::splat(cell.ceil())),
                    CornerRadius::ZERO,
                    Color32::from_rgb(0x0F, 0x17, 0x2A),
                );
            }
        }
    }
}
