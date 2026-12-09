use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Order, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};
use qrcode::{Color as QrColor, QrCode};

use crate::adb::{ConnectionKind, DeviceState};
use crate::app::{ActiveTab, ScrcpyDeskApp};
use crate::i18n::t;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, studio_text_edit, ButtonVariant};

/// Portrait slide-up sheet for Android 11+ QR code pairing, LAN IP direct connect, and Pairing Code.
pub fn render_wireless_sheet(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if app.qr_pairing.is_none() {
        app.start_qr_pairing();
    }
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let sheet_rect = Rect::from_min_max(
        Pos2::new(screen.left() + 10.0, screen.top() + 62.0),
        Pos2::new(screen.right() - 10.0, screen.bottom() - 10.0),
    );

    let modal_blocked = app.show_close_dialog
        || app.editing_alias_serial.is_some()
        || app.editing_app_override.is_some()
        || app.device_dropdown_open;
    let mut close_sheet = !modal_blocked
        && (ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || (!ctx.wants_keyboard_input()
                && !ctx.memory(|m| m.any_popup_open())
                && ctx.input(|i| i.pointer.secondary_clicked())));
    let mut connect_target: Option<(String, String)> = None;
    let mut pair_target: Option<(String, String)> = None;
    let mut usb_to_wifi: Option<(String, String)> = None;
    let mut trigger_regen_qr = false;

    let open_t = (app.tab_switched_at.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0);
    if open_t < 1.0 {
        ctx.request_repaint();
    }
    let ease = 1.0 - (1.0 - open_t).powi(3);
    let y_off = (1.0 - ease) * 28.0;

    egui::Area::new(egui::Id::new("wireless_sheet_v6"))
        .order(Order::Middle)
        .fixed_pos(Pos2::new(sheet_rect.left(), sheet_rect.top() + y_off))
        .show(ctx, |ui| {
            ui.multiply_opacity(ease);
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            Frame::new()
                .fill(p.canvas)
                .stroke(Stroke::new(1.0_f32, p.border_strong))
                .corner_radius(CornerRadius::same(24))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    let inner = sheet_rect.size() - Vec2::new(28.0, 20.0);
                    ui.set_min_size(inner);
                    ui.set_max_size(inner);

                    // Drag handle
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

                    // Header
                    ui.horizontal(|ui| {
                        let (br, bresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        if bresp.hovered() {
                            ui.painter()
                                .rect_filled(br, CornerRadius::same(8), p.surface_hover);
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(br.center(), Vec2::splat(16.0)),
                            Icon::Back,
                            p.text_primary,
                        );
                        if bresp.clicked() {
                            close_sheet = true;
                        }
                        ui.label(
                            RichText::new(t(lang, "无线连接与扫码配对", "Wireless & QR Pairing"))
                                .size(15.0)
                                .strong()
                                .color(p.text_primary),
                        );
                    });

                    ui.add_space(8.0);

                    egui::ScrollArea::vertical()
                        .id_salt("wireless_scroll_v6")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 14.0;

                            // 1. QR Code Pairing Card
                            if let Some(session) = app.qr_pairing.clone() {
                                Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(16))
                                    .inner_margin(Margin::same(14))
                                    .show(ui, |ui| {
                                        ui.vertical_centered(|ui| {
                                            ui.label(
                                                RichText::new(t(
                                                    lang,
                                                    "扫码无线配对 (Android 11+)",
                                                    "QR Code Wireless Pairing (Android 11+)",
                                                ))
                                                .size(13.5)
                                                .strong()
                                                .color(p.text_primary),
                                            );
                                            ui.add_space(8.0);
                                            let (qr_rect, _) =
                                                ui.allocate_exact_size(Vec2::splat(160.0), Sense::hover());
                                            paint_qr_code(ui.painter(), qr_rect, &session.payload);
                                            ui.add_space(8.0);
                                            ui.label(
                                                RichText::new(&session.status)
                                                    .size(11.5)
                                                    .color(if session.is_paired {
                                                        p.success
                                                    } else {
                                                        p.accent_text
                                                    }),
                                            );
                                            ui.label(
                                                RichText::new(t(
                                                    lang,
                                                    "手机：开发者选项 → 无线调试 → 使用二维码配对",
                                                    "Phone: Developer options → Wireless debugging → Pair with QR",
                                                ))
                                                .size(11.0)
                                                .color(p.text_muted),
                                            );
                                            ui.add_space(6.0);
                                            if studio_button(
                                                ui,
                                                p,
                                                t(lang, "刷新二维码", "Refresh QR"),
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

                            // 2. USB quick switch to Wi-Fi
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
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(14))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(t(lang, "有线设备转无线", "Switch USB to Wi-Fi"))
                                                .size(12.5)
                                                .strong()
                                                .color(p.text_primary),
                                        );
                                        for dev in &usb_devs {
                                            let name = app.device_display_name(dev);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&name)
                                                        .size(12.0)
                                                        .color(p.text_secondary),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .small_button(t(lang, "开启无线", "Enable Wi-Fi"))
                                                            .clicked()
                                                        {
                                                            usb_to_wifi = Some((dev.serial.clone(), name));
                                                        }
                                                    },
                                                );
                                            });
                                        }
                                    });
                            }

                            // 3. Direct LAN IP Connect (top-down stacked full-width form)
                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(t(lang, "局域网 IP 直连", "Direct LAN IP Connect"))
                                            .size(13.0)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(t(lang, "IP 地址", "IP Address"))
                                            .size(11.5)
                                            .color(p.text_secondary),
                                    );
                                    studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.wifi_ip_input,
                                        ui.available_width(),
                                        "192.168.10.7",
                                    );
                                    ui.label(
                                        RichText::new(t(lang, "端口", "Port"))
                                            .size(11.5)
                                            .color(p.text_secondary),
                                    );
                                    studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.wifi_port_input,
                                        ui.available_width(),
                                        "5555",
                                    );
                                    let can_conn = !app.wifi_ip_input.trim().is_empty();
                                    if studio_button(
                                        ui,
                                        p,
                                        t(lang, "立即连接", "Connect"),
                                        Some(Icon::Wifi),
                                        ButtonVariant::Primary,
                                        can_conn,
                                    )
                                    .clicked()
                                    {
                                        let addr = if app.wifi_ip_input.contains(':') {
                                            app.wifi_ip_input.trim().to_string()
                                        } else {
                                            let port = app.wifi_port_input.trim();
                                            let port = if port.is_empty() { "5555" } else { port };
                                            format!("{}:{}", app.wifi_ip_input.trim(), port)
                                        };
                                        connect_target = Some((addr, "无线设备".to_string()));
                                    }
                                });

                            // 4. Pairing Code Form (top-down stacked full-width form)
                            Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(t(lang, "配对码配对", "Pair with Pairing Code"))
                                            .size(13.0)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(t(lang, "配对地址 (IP:端口)", "Pairing Address (IP:Port)"))
                                            .size(11.5)
                                            .color(p.text_secondary),
                                    );
                                    studio_text_edit(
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
                                    studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.pair_code_input,
                                        ui.available_width(),
                                        "123456",
                                    );
                                    let can_pair = !app.pair_addr_input.trim().is_empty()
                                        && !app.pair_code_input.trim().is_empty();
                                    if studio_button(
                                        ui,
                                        p,
                                        t(lang, "配对", "Pair"),
                                        Some(Icon::Check),
                                        ButtonVariant::Secondary,
                                        can_pair,
                                    )
                                    .clicked()
                                    {
                                        pair_target = Some((
                                            app.pair_addr_input.trim().to_string(),
                                            app.pair_code_input.trim().to_string(),
                                        ));
                                    }
                                });

                            // 5. Recent Wireless History
                            if !app.config.wireless_history.is_empty() {
                                Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(14))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(t(lang, "历史连接", "Recent Connections"))
                                                .size(12.5)
                                                .strong()
                                                .color(p.text_primary),
                                        );
                                        for h in app.config.wireless_history.clone() {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&h.address)
                                                        .size(12.0)
                                                        .color(p.text_primary),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .small_button(t(lang, "重连", "Connect"))
                                                            .clicked()
                                                        {
                                                            connect_target = Some((h.address, h.label));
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

/// Renders a high-contrast, white-backed scannable QR code directly via egui Painter.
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
