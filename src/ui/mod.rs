pub mod devices;
pub mod icons;
pub mod logs;
pub mod preferences;
pub mod theme;
pub mod widgets;
pub mod wireless;

use eframe::egui::{self, Align2, Color32, CornerRadius, Frame, Margin, Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::config::ThemeMode;
use crate::paths;
use crate::ui::icons::{draw_brand_emblem, draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{horizontal_divider, nav_item, studio_button, ButtonVariant};

pub fn render_root(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    // Left Studio Navigation Rail
    egui::SidePanel::left("studio_sidebar")
        .resizable(false)
        .exact_width(214.0)
        .frame(
            Frame::new()
                .fill(p.sidebar)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::symmetric(14, 18)),
        )
        .show(ctx, |ui| {
            // Paint crisp right 1px hairline border
            let panel_rect = ui.max_rect().expand2(Vec2::new(14.0, 18.0));
            ui.painter().line_segment(
                [
                    Pos2::new(panel_rect.right(), panel_rect.top()),
                    Pos2::new(panel_rect.right(), panel_rect.bottom()),
                ],
                Stroke::new(1.0_f32, p.border),
            );

            // Brand Header
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (emblem_rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                draw_brand_emblem(ui.painter(), emblem_rect, p.accent);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new("Scrcpy Desk")
                            .size(15.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(format!("v{} · 纯净开源", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .color(p.text_muted),
                    );
                });
            });

            ui.add_space(20.0);

            // Primary Navigation
            let online_badge = if app.online_device_count() > 0 {
                Some(app.online_device_count().to_string())
            } else {
                None
            };

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;

                if nav_item(
                    ui,
                    p,
                    "设备管理",
                    Icon::Smartphone,
                    app.active_tab == ActiveTab::Devices,
                    online_badge.as_deref(),
                )
                .clicked()
                {
                    app.active_tab = ActiveTab::Devices;
                }

                if nav_item(
                    ui,
                    p,
                    "无线连接",
                    Icon::Wifi,
                    app.active_tab == ActiveTab::Wireless,
                    None,
                )
                .clicked()
                {
                    app.active_tab = ActiveTab::Wireless;
                }

                if nav_item(
                    ui,
                    p,
                    "投屏参数",
                    Icon::Sliders,
                    app.active_tab == ActiveTab::Preferences,
                    None,
                )
                .clicked()
                {
                    app.active_tab = ActiveTab::Preferences;
                }

                let err_count = app
                    .logs
                    .iter()
                    .filter(|l| l.level == LogLevel::Error)
                    .count();
                let err_badge = if err_count > 0 {
                    Some(err_count.to_string())
                } else {
                    None
                };

                if nav_item(
                    ui,
                    p,
                    "日志与设置",
                    Icon::Terminal,
                    app.active_tab == ActiveTab::Logs,
                    err_badge.as_deref(),
                )
                .clicked()
                {
                    app.active_tab = ActiveTab::Logs;
                }
            });

            // Bottom Pinned Status + Theme Switcher
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;

                // Dual Theme Switcher Pill
                let (t_rect, t_resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                if t_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let bg = if t_resp.hovered() {
                    p.surface_hover
                } else {
                    p.surface
                };
                ui.painter().rect(
                    t_rect,
                    CornerRadius::same(9),
                    bg,
                    Stroke::new(1.0_f32, p.border),
                    StrokeKind::Inside,
                );
                let (icon, label) = match app.config.theme {
                    ThemeMode::Light => (Icon::Moon, "切换深色石墨主题"),
                    ThemeMode::Dark => (Icon::Sun, "切换浅色陶瓷主题"),
                };
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(Pos2::new(t_rect.left() + 20.0, t_rect.center().y), Vec2::splat(15.0)),
                    icon,
                    p.text_secondary,
                );
                let galley = ui.painter().layout_no_wrap(
                    label.to_string(),
                    egui::FontId::proportional(12.0),
                    p.text_secondary,
                );
                ui.painter().galley(
                    Pos2::new(t_rect.left() + 36.0, t_rect.center().y - galley.size().y * 0.5),
                    galley,
                    p.text_secondary,
                );
                if t_resp.clicked() {
                    app.config.theme = match app.config.theme {
                        ThemeMode::Light => ThemeMode::Dark,
                        ThemeMode::Dark => ThemeMode::Light,
                    };
                    app.save_config();
                }

                // ADB / Scrcpy Runtime Status Strip
                Frame::new()
                    .fill(p.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let ok = app.adb_version.is_some() && app.scrcpy_version.is_some();
                            let dot_color = if ok { p.success } else { p.warning };
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.5, dot_color);
                            let status_txt = if ok {
                                "引擎就绪 · scrcpy 5"
                            } else if app.adb_error.is_some() || app.scrcpy_error.is_some() {
                                "环境未就绪"
                            } else {
                                "正在检测环境…"
                            };
                            ui.label(RichText::new(status_txt).size(11.5).color(p.text_secondary));
                        });
                    });

                horizontal_divider(ui, p);
            });
        });

    // Main Workspace Canvas
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(p.canvas)
                .inner_margin(Margin::symmetric(28, 22)),
        )
        .show(ctx, |ui| match app.active_tab {
            ActiveTab::Devices => devices::render(app, ui, p),
            ActiveTab::Wireless => wireless::render(app, ui, p),
            ActiveTab::Preferences => preferences::render(app, ui, p),
            ActiveTab::Logs => logs::render(app, ui, p),
        });

    // Drag & Drop Translucent Overlay
    let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if hovering_files {
        render_drop_overlay(app, ctx, p);
    }

    // Floating Toast Stack (bottom-right)
    if !app.toasts.is_empty() {
        render_toasts(app, ctx, p);
    }
}

fn render_drop_overlay(app: &ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, egui::Id::new("drop_overlay")));
    let scrim = if p.is_dark {
        Color32::from_rgba_unmultiplied(15, 17, 20, 200)
    } else {
        Color32::from_rgba_unmultiplied(246, 245, 241, 215)
    };
    painter.rect_filled(screen, CornerRadius::ZERO, scrim);

    let box_rect = Rect::from_center_size(screen.center(), Vec2::new(420.0, 170.0));
    painter.rect(
        box_rect,
        CornerRadius::same(16),
        p.surface,
        Stroke::new(2.0_f32, p.accent),
        StrokeKind::Inside,
    );

    draw_icon(
        &painter,
        Rect::from_center_size(Pos2::new(box_rect.center().x, box_rect.top() + 52.0), Vec2::splat(32.0)),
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
        ".apk 文件自动安装 · 其它文件自动推送到下载目录",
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
                    let accent = match toast.level {
                        LogLevel::Success => p.success,
                        LogLevel::Warn => p.warning,
                        LogLevel::Error => p.danger,
                        LogLevel::Info => p.accent,
                    };
                    Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border_strong))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .shadow(p.toast_shadow)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                ui.painter().circle_filled(dr.center(), 4.0, accent);
                                ui.label(RichText::new(&toast.message).size(12.5).color(p.text_primary));
                                if let Some(dir) = &toast.open_folder {
                                    if studio_button(ui, p, "打开目录", None, ButtonVariant::Subtle, true).clicked() {
                                        folder_to_open = Some(dir.clone());
                                    }
                                }
                            });
                        });
                }
            });
        });

    if let Some(dir) = folder_to_open {
        let _ = paths::open_folder_in_explorer(&dir);
    }
}
