pub mod deck;
pub mod icons;
pub mod logs;
pub mod preferences;
pub mod theme;
pub mod widgets;
pub mod wireless;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, Margin, Order, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Vec2,
};

use crate::adb::DeviceState;
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::config::ThemeMode;
use crate::paths;
use crate::ui::icons::{draw_brand_emblem, draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{device_pill_tab, header_nav_pill, studio_button, ButtonVariant};

pub fn render_root(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    // Proposal C: Crisp Top Device Switcher & Utility Header (62px)
    egui::TopBottomPanel::top("swiss_top_header")
        .exact_height(62.0)
        .frame(
            Frame::new()
                .fill(p.header)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::symmetric(24, 12)),
        )
        .show(ctx, |ui| {
            // Crisp bottom 1px hairline border
            let bar_rect = ui.max_rect().expand2(Vec2::new(24.0, 12.0));
            ui.painter().line_segment(
                [
                    Pos2::new(bar_rect.left(), bar_rect.bottom()),
                    Pos2::new(bar_rect.right(), bar_rect.bottom()),
                ],
                Stroke::new(1.0_f32, p.border),
            );

            let mut select_dev: Option<String> = None;
            let mut next_tab: Option<ActiveTab> = None;
            let mut toggle_theme = false;
            let mut trigger_refresh = false;

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;

                // Brand Emblem + Title (click returns to Focus Deck)
                let (brand_rect, brand_resp) =
                    ui.allocate_exact_size(Vec2::new(146.0, 36.0), Sense::click());
                if brand_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if brand_resp.clicked() {
                    next_tab = Some(ActiveTab::Deck);
                }
                let emblem_rect = Rect::from_min_size(
                    Pos2::new(brand_rect.left(), brand_rect.center().y - 16.0),
                    Vec2::splat(32.0),
                );
                draw_brand_emblem(ui.painter(), emblem_rect, p.accent);
                ui.painter().text(
                    Pos2::new(brand_rect.left() + 42.0, brand_rect.center().y),
                    Align2::LEFT_CENTER,
                    "Scrcpy Desk",
                    egui::FontId::proportional(15.5),
                    p.text_primary,
                );

                // Subtle vertical divider
                let (sep, _) = ui.allocate_exact_size(Vec2::new(1.0, 22.0), Sense::hover());
                ui.painter().line_segment(
                    [Pos2::new(sep.center().x, sep.top()), Pos2::new(sep.center().x, sep.bottom())],
                    Stroke::new(1.0_f32, p.border),
                );

                // Horizontal Device Switcher Pills
                let devices_snapshot = app.devices.clone();
                for dev in &devices_snapshot {
                    let name = app.device_display_name(dev);
                    let short_name: String = if name.chars().count() > 18 {
                        format!("{}…", name.chars().take(17).collect::<String>())
                    } else {
                        name
                    };
                    let pill_label = format!("{} · {}", short_name, dev.connection.label());
                    let dot_color = if app.is_device_mirroring(&dev.serial) {
                        p.accent
                    } else {
                        match dev.state {
                            DeviceState::Online => p.success,
                            DeviceState::Unauthorized => p.warning,
                            _ => p.danger,
                        }
                    };
                    let is_sel = app.active_tab == ActiveTab::Deck
                        && app.selected_serial.as_deref() == Some(dev.serial.as_str());
                    if device_pill_tab(ui, p, &pill_label, dot_color, is_sel).clicked() {
                        select_dev = Some(dev.serial.clone());
                        next_tab = Some(ActiveTab::Deck);
                    }
                }

                // "+ 无线连接" pill button
                if header_nav_pill(
                    ui,
                    p,
                    Icon::Wifi,
                    "无线连接",
                    app.active_tab == ActiveTab::Wireless,
                    0,
                )
                .clicked()
                {
                    next_tab = Some(ActiveTab::Wireless);
                }

                // Right-aligned Utility Navigation
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    let (theme_ic, theme_lbl) = match app.config.theme {
                        ThemeMode::Light => (Icon::Moon, "深色"),
                        ThemeMode::Dark => (Icon::Sun, "浅色"),
                    };
                    if header_nav_pill(ui, p, theme_ic, theme_lbl, false, 0).clicked() {
                        toggle_theme = true;
                    }

                    let err_count = app
                        .logs
                        .iter()
                        .filter(|l| l.level == LogLevel::Error)
                        .count();
                    if header_nav_pill(
                        ui,
                        p,
                        Icon::Terminal,
                        "运行日志",
                        app.active_tab == ActiveTab::Logs,
                        err_count,
                    )
                    .clicked()
                    {
                        next_tab = Some(ActiveTab::Logs);
                    }

                    if header_nav_pill(
                        ui,
                        p,
                        Icon::Sliders,
                        "画质参数",
                        app.active_tab == ActiveTab::Preferences,
                        0,
                    )
                    .clicked()
                    {
                        next_tab = Some(ActiveTab::Preferences);
                    }

                    if header_nav_pill(
                        ui,
                        p,
                        Icon::Refresh,
                        if app.is_refreshing { "扫描中" } else { "刷新" },
                        false,
                        0,
                    )
                    .clicked()
                    {
                        trigger_refresh = true;
                    }
                });
            });

            if let Some(serial) = select_dev {
                app.select_device(serial);
            }
            if let Some(tab) = next_tab {
                app.switch_tab(tab);
            }
            if toggle_theme {
                app.config.theme = match app.config.theme {
                    ThemeMode::Light => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::Light,
                };
                app.save_config();
            }
            if trigger_refresh {
                app.refresh_devices();
            }
        });

    // Smooth ease-out entrance offset on tab/device switch (10px -> 0px over 200ms)
    let elapsed = app
        .tab_switched_at
        .elapsed()
        .min(app.device_switched_at.elapsed())
        .as_secs_f32();
    let progress = (elapsed / 0.20).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - progress).powi(3);
    let top_slide = ((1.0 - eased) * 10.0) as i8;

    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(p.canvas)
                .inner_margin(Margin {
                    left: 26,
                    right: 26,
                    top: 20 + top_slide,
                    bottom: 20,
                }),
        )
        .show(ctx, |ui| match app.active_tab {
            ActiveTab::Deck => deck::render(app, ui, p),
            ActiveTab::Wireless => wireless::render(app, ui, p),
            ActiveTab::Preferences => preferences::render(app, ui, p),
            ActiveTab::Logs => logs::render(app, ui, p),
        });

    // Drag & Drop Overlay
    let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if hovering_files {
        render_drop_overlay(app, ctx, p);
    }

    // Animated Floating Toast Stack (bottom-right)
    if !app.toasts.is_empty() {
        render_toasts(app, ctx, p);
    }
}

fn render_drop_overlay(app: &ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        egui::Id::new("drop_overlay"),
    ));
    let scrim = if p.is_dark {
        Color32::from_rgba_unmultiplied(13, 17, 23, 205)
    } else {
        Color32::from_rgba_unmultiplied(243, 245, 249, 220)
    };
    painter.rect_filled(screen, CornerRadius::ZERO, scrim);

    let box_rect = Rect::from_center_size(screen.center(), Vec2::new(430.0, 172.0));
    painter.rect(
        box_rect,
        CornerRadius::same(18),
        p.surface,
        Stroke::new(2.0_f32, p.accent),
        StrokeKind::Inside,
    );

    draw_icon(
        &painter,
        Rect::from_center_size(
            Pos2::new(box_rect.center().x, box_rect.top() + 52.0),
            Vec2::splat(32.0),
        ),
        Icon::Upload,
        p.accent,
    );

    let target = app
        .selected_device()
        .map(|d| app.device_display_name(d))
        .unwrap_or_else(|| "当前在线设备".to_string());

    painter.text(
        Pos2::new(box_rect.center().x, box_rect.top() + 98.0),
        Align2::CENTER_CENTER,
        format!("松开鼠标发送至 {}", target),
        egui::FontId::proportional(16.0),
        p.text_primary,
    );
    painter.text(
        Pos2::new(box_rect.center().x, box_rect.top() + 128.0),
        Align2::CENTER_CENTER,
        ".apk 文件自动安装 · 其它文件自动推送至手机下载目录",
        egui::FontId::proportional(12.5),
        p.text_secondary,
    );
}

fn render_toasts(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let mut folder_to_open = None;

    egui::Area::new(egui::Id::new("studio_toast_area"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-22.0, -22.0))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for toast in &app.toasts {
                    let age = toast.created_at.elapsed().as_secs_f32();
                    let enter = (age / 0.18).clamp(0.0, 1.0);
                    let slide_x = (1.0 - (1.0 - enter).powi(3)) * 0.0 + (1.0 - enter).powi(3) * 28.0;
                    let remain = (1.0 - age / 4.2).clamp(0.0, 1.0);

                    let accent = match toast.level {
                        LogLevel::Success => p.success,
                        LogLevel::Warn => p.warning,
                        LogLevel::Error => p.danger,
                        LogLevel::Info => p.accent,
                    };

                    ui.horizontal(|ui| {
                        ui.add_space(slide_x);
                        let resp = Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border_strong))
                            .corner_radius(CornerRadius::same(11))
                            .inner_margin(Margin::symmetric(14, 10))
                            .shadow(p.toast_shadow)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let (dr, _) =
                                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 4.0, accent);
                                    ui.label(
                                        RichText::new(&toast.message)
                                            .size(12.5)
                                            .color(p.text_primary),
                                    );
                                    if let Some(dir) = &toast.open_folder {
                                        if studio_button(
                                            ui,
                                            p,
                                            "打开目录",
                                            None,
                                            ButtonVariant::Subtle,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            folder_to_open = Some(dir.clone());
                                        }
                                    }
                                });
                            })
                            .response;

                        // Subtle shrinking lifetime progress bar along bottom edge
                        let bar_rect = Rect::from_min_size(
                            Pos2::new(resp.rect.left() + 8.0, resp.rect.bottom() - 2.5),
                            Vec2::new((resp.rect.width() - 16.0) * remain, 2.0),
                        );
                        ui.painter()
                            .rect_filled(bar_rect, CornerRadius::same(1), accent);
                    });
                }
            });
        });

    if let Some(dir) = folder_to_open {
        let _ = paths::open_folder_in_explorer(&dir);
    }
}
