pub mod deck;
pub mod files;
pub mod icons;
pub mod logs;
pub mod preferences;
pub mod theme;
pub mod widgets;
pub mod wireless;

use std::f32::consts::TAU;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Mesh, Order, Pos2, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, Vec2,
};

use crate::adb::{DeviceState, KeyAction};
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp, ThemeRevealState, GITHUB_REPO_URL};
use crate::config::{CloseAction, LaunchMode, ThemeMode};
use crate::paths;
use crate::system;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    device_pill_tab, fluent_menu_frame, fluent_menu_item, fluent_menu_separator, studio_button,
    studio_button_sized, ButtonVariant,
};

pub fn render_root(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    // Always render custom borderless Fluent System Tray Popup viewport if open
    if app.tray_popup.is_some() {
        render_tray_popup_viewport(app, ctx, p);
    }

    // Native Windows Window-Triggered Mini Mode (`width < 780 || height < 520`)
    if app.is_mini_viewport {
        render_compact_mini_mode(app, ctx, p);
        if app.managing_favorites {
            deck::render_manage_favorites_modal(app, ctx, p);
        }
        if app.show_close_dialog {
            render_close_choice_dialog(app, ctx, p);
        }
        if let Some(ThemeRevealState::Animating {
            origin,
            started_at,
            old_tex,
        }) = app.theme_reveal.clone()
        {
            render_true_circular_reveal(ctx, origin, started_at, &old_tex, p);
        }
        return;
    }

    // Full Mode Top Navigation Bar:
    // - Left: Device Switcher Pills (no duplicate title) + "+ 添加设备"
    // - Right: Fixed-position 6-icon toolbar: [Refresh] [Files] [Params] [Logs] [GitHub] [Theme]
    egui::TopBottomPanel::top("swiss_top_header_v5")
        .exact_height(56.0)
        .frame(
            Frame::new()
                .fill(p.header)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::symmetric(20, 10)),
        )
        .show(ctx, |ui| {
            let bar_rect = ui.max_rect().expand2(Vec2::new(20.0, 10.0));
            ui.painter().line_segment(
                [
                    Pos2::new(bar_rect.left(), bar_rect.bottom()),
                    Pos2::new(bar_rect.right(), bar_rect.bottom()),
                ],
                Stroke::new(1.0_f32, p.border),
            );

            let mut select_dev: Option<String> = None;
            let mut open_dev_ctx: Option<(Pos2, String)> = None;
            let mut next_tab: Option<ActiveTab> = None;
            let mut trigger_theme_pos: Option<Pos2> = None;
            let mut trigger_refresh = false;
            let mut trigger_github = false;

            let full_w = ui.available_width();
            // Fixed right toolbar width: 6 icons * 34px + 5 gaps * 6px = 234px (100% locked!)
            let right_bar_w = 6.0 * 34.0 + 5.0 * 6.0;
            let left_bar_w = (full_w - right_bar_w - 16.0).max(260.0);

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;

                // Left Device Switcher Zone
                ui.allocate_ui_with_layout(
                    Vec2::new(left_bar_w, 34.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(left_bar_w);
                        ui.set_max_width(left_bar_w);
                        ui.spacing_mut().item_spacing.x = 8.0;

                        let devices_snapshot = app.devices.clone();
                        for dev in &devices_snapshot {
                            let name = app.device_display_name(dev);
                            let short_name: String = if name.chars().count() > 14 {
                                format!("{}…", name.chars().take(13).collect::<String>())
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

                            let resp = device_pill_tab(ui, p, &pill_label, dot_color, is_sel);
                            if resp.clicked() {
                                select_dev = Some(dev.serial.clone());
                                next_tab = Some(ActiveTab::Deck);
                            }
                            if resp.secondary_clicked() {
                                let pos = ctx
                                    .pointer_interact_pos()
                                    .unwrap_or(Pos2::new(resp.rect.left(), resp.rect.bottom() + 4.0));
                                open_dev_ctx = Some((pos, dev.serial.clone()));
                            }
                        }

                        // "+ 添加设备" pill
                        let add_active = app.active_tab == ActiveTab::Wireless;
                        let (ar, aresp) = ui.allocate_exact_size(Vec2::new(96.0, 32.0), Sense::click());
                        let abg = if add_active || aresp.hovered() {
                            p.accent_soft
                        } else {
                            p.surface
                        };
                        let aborder = if add_active || aresp.hovered() {
                            p.accent_border
                        } else {
                            p.border_strong
                        };
                        ui.painter().rect(
                            ar,
                            CornerRadius::same(100),
                            abg,
                            Stroke::new(1.0_f32, aborder),
                            StrokeKind::Inside,
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(Pos2::new(ar.left() + 17.0, ar.center().y), Vec2::splat(12.5)),
                            Icon::Plus,
                            p.accent_text,
                        );
                        ui.painter().text(
                            Pos2::new(ar.left() + 29.0, ar.center().y),
                            Align2::LEFT_CENTER,
                            "添加设备",
                            FontId::proportional(12.0),
                            p.accent_text,
                        );
                        if aresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if aresp.on_hover_text("扫码连接、局域网直连或配对新手机").clicked() {
                            next_tab = Some(ActiveTab::Wireless);
                        }
                    },
                );

                // Right Fixed-Position ICON-ONLY Toolbar (6 locked 34×34 slots)
                ui.allocate_ui_with_layout(
                    Vec2::new(right_bar_w, 34.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // 1. Refresh icon
                        let refresh_tip = if app.has_online_device() {
                            "立即刷新设备（已连接设备时每 5 分钟自动刷新）"
                        } else {
                            "立即刷新设备（未连接设备时每 5 秒自动扫描）"
                        };
                        if fixed_header_icon_btn(ui, p, Icon::Refresh, false, false, refresh_tip).clicked() {
                            trigger_refresh = true;
                        }

                        // 2. Full-Screen File Manager
                        if fixed_header_icon_btn(
                            ui,
                            p,
                            Icon::Folder,
                            app.active_tab == ActiveTab::Files,
                            false,
                            "全屏文件管理（缩略图视图 · 增删改查 · 拖拽上传）",
                        )
                        .clicked()
                        {
                            next_tab = Some(if app.active_tab == ActiveTab::Files {
                                ActiveTab::Deck
                            } else {
                                ActiveTab::Files
                            });
                        }

                        // 3. Settings & Video/Audio Parameters
                        if fixed_header_icon_btn(
                            ui,
                            p,
                            Icon::Sliders,
                            app.active_tab == ActiveTab::Preferences,
                            false,
                            "设置与高级画质参数",
                        )
                        .clicked()
                        {
                            next_tab = Some(if app.active_tab == ActiveTab::Preferences {
                                ActiveTab::Deck
                            } else {
                                ActiveTab::Preferences
                            });
                        }

                        // 4. Logs & Environment
                        let has_err = app.logs.iter().any(|l| l.level == LogLevel::Error);
                        if fixed_header_icon_btn(
                            ui,
                            p,
                            Icon::Terminal,
                            app.active_tab == ActiveTab::Logs,
                            has_err,
                            "运行日志与环境路径",
                        )
                        .clicked()
                        {
                            next_tab = Some(if app.active_tab == ActiveTab::Logs {
                                ActiveTab::Deck
                            } else {
                                ActiveTab::Logs
                            });
                        }

                        // 5. GitHub Repository (directly to the left of Theme toggle)
                        if fixed_header_icon_btn(
                            ui,
                            p,
                            Icon::GitHub,
                            false,
                            false,
                            "打开 GitHub 项目主页 (1hwsawf/scrcpy-desk)",
                        )
                        .clicked()
                        {
                            trigger_github = true;
                        }

                        // 6. Day/Night True Circular Clip-Path Reveal Toggle
                        let (theme_ic, theme_tip) = match app.config.theme {
                            ThemeMode::Light => (Icon::Moon, "切换深色主题"),
                            ThemeMode::Dark => (Icon::Sun, "切换浅色主题"),
                        };
                        let theme_resp = fixed_header_icon_btn(ui, p, theme_ic, false, false, theme_tip);
                        if theme_resp.clicked() {
                            trigger_theme_pos = Some(theme_resp.rect.center());
                        }
                    },
                );
            });

            if let Some(serial) = select_dev {
                app.select_device(serial);
            }
            if let Some(menu) = open_dev_ctx {
                app.close_all_context_menus();
                app.device_context_menu = Some(menu);
            }
            if let Some(tab) = next_tab {
                app.switch_tab(tab);
            }
            if let Some(pos) = trigger_theme_pos {
                app.trigger_theme_toggle(pos);
            }
            if trigger_refresh {
                app.refresh_devices();
            }
            if trigger_github {
                system::open_url(GITHUB_REPO_URL);
            }
        });

    // Smooth ease-out page transition
    let elapsed = app
        .tab_switched_at
        .elapsed()
        .min(app.device_switched_at.elapsed())
        .as_secs_f32();
    let progress = (elapsed / 0.18).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - progress).powi(3);
    let top_slide = ((1.0 - eased) * 8.0) as i8;

    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(p.canvas)
                .inner_margin(Margin {
                    left: 20,
                    right: 20,
                    top: 16 + top_slide,
                    bottom: 18,
                }),
        )
        .show(ctx, |ui| match app.active_tab {
            ActiveTab::Deck => deck::render(app, ui, p),
            ActiveTab::Files => files::render(app, ui, p),
            ActiveTab::Wireless => wireless::render(app, ui, p),
            ActiveTab::Preferences => preferences::render(app, ui, p),
            ActiveTab::Logs => logs::render(app, ui, p),
        });

    // Theme-Adapted Device Context Menu
    if app.device_context_menu.is_some() {
        render_device_context_menu(app, ctx, p);
    }

    // Customizable & Replaceable Favorite Apps Manager Modal
    if app.managing_favorites {
        deck::render_manage_favorites_modal(app, ctx, p);
    }

    // Window Close (`×`) Choice Dialog
    if app.show_close_dialog {
        render_close_choice_dialog(app, ctx, p);
    }

    // Drag & Drop Overlay
    let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if hovering_files {
        render_drop_overlay(app, ctx, p);
    }

    // Animated Floating Toast Stack
    if !app.toasts.is_empty() {
        render_toasts(app, ctx, p);
    }

    // True Circular Clip-Path Theme Reveal Overlay (textured old-frame annulus exposing real new UI inside!)
    if let Some(ThemeRevealState::Animating {
        origin,
        started_at,
        old_tex,
    }) = app.theme_reveal.clone()
    {
        render_true_circular_reveal(ctx, origin, started_at, &old_tex, p);
    }
}

/// Native Windows Window-Triggered Mini Mode (`width < 780 || height < 520`):
/// Automatically appears when the user shrinks or snaps the Windows window smaller,
/// and automatically expands back to Full Mode when resized wider or maximized!
fn render_compact_mini_mode(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let mut trigger_mode: Option<LaunchMode> = None;
    let mut trigger_app: Option<(String, String)> = None;
    let mut trigger_stop = false;
    let mut trigger_manage_favs = false;
    let mut trigger_theme_pos: Option<Pos2> = None;

    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(14)))
        .show(ctx, |ui| {
            let dev = app.selected_device().cloned();
            let is_online = dev.as_ref().is_some_and(|d| d.state == DeviceState::Online);
            let is_running = dev.as_ref().is_some_and(|d| app.is_device_mirroring(&d.serial));

            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 11.0;

                        // Row 1: Device Name + Battery + Subtle Hint + Theme Toggle
                        ui.horizontal(|ui| {
                            let dot_col = if is_online { p.success } else { p.text_muted };
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 4.2, dot_col);

                            let name = dev
                                .as_ref()
                                .map(|d| app.device_display_name(d))
                                .unwrap_or_else(|| "等待设备连接".to_string());
                            let short: String = if name.chars().count() > 11 {
                                format!("{}…", name.chars().take(10).collect::<String>())
                            } else {
                                name
                            };
                            ui.label(RichText::new(short).size(14.0).strong().color(p.text_primary));

                            if let Some(lvl) = dev.as_ref().and_then(|d| d.battery_level) {
                                ui.label(
                                    RichText::new(format!("{}%", lvl))
                                        .size(11.5)
                                        .strong()
                                        .color(if lvl <= 20 { p.danger } else { p.success }),
                                );
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (theme_ic, theme_tip) = match app.config.theme {
                                    ThemeMode::Light => (Icon::Moon, "切换深色主题"),
                                    ThemeMode::Dark => (Icon::Sun, "切换浅色主题"),
                                };
                                let (tr, tresp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                                ui.painter().rect(
                                    tr,
                                    CornerRadius::same(7),
                                    if tresp.hovered() { p.surface_elevated } else { p.surface_subtle },
                                    Stroke::new(1.0_f32, p.border),
                                    StrokeKind::Inside,
                                );
                                draw_icon(
                                    ui.painter(),
                                    Rect::from_center_size(tr.center(), Vec2::splat(13.5)),
                                    theme_ic,
                                    p.text_secondary,
                                );
                                if tresp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if tresp.on_hover_text(theme_tip).clicked() {
                                    trigger_theme_pos = Some(tr.center());
                                }

                                ui.label(
                                    RichText::new("拉宽窗口恢复完整界面")
                                        .size(10.5)
                                        .color(p.text_muted),
                                );
                            });
                        });

                        // Row 2: 3 Quick Launch Buttons (实体主屏 | 虚拟屏 | 摄像头) or Stop
                        let inner_w = ui.available_width();
                        let btn_w = ((inner_w - 14.0) / 3.0).max(86.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            if is_running {
                                if studio_button_sized(
                                    ui,
                                    p,
                                    "停止投屏",
                                    Some(Icon::Stop),
                                    ButtonVariant::Danger,
                                    true,
                                    Some(btn_w),
                                    34.0,
                                )
                                .clicked()
                                {
                                    trigger_stop = true;
                                }
                            } else if studio_button_sized(
                                ui,
                                p,
                                "实体主屏",
                                Some(Icon::Play),
                                ButtonVariant::Primary,
                                is_online,
                                Some(btn_w),
                                34.0,
                            )
                            .clicked()
                            {
                                trigger_mode = Some(LaunchMode::Physical);
                            }

                            if studio_button_sized(
                                ui,
                                p,
                                "虚拟屏",
                                None,
                                ButtonVariant::Secondary,
                                is_online,
                                Some(btn_w),
                                34.0,
                            )
                            .clicked()
                            {
                                trigger_mode = Some(LaunchMode::VirtualDisplay);
                            }

                            if studio_button_sized(
                                ui,
                                p,
                                "摄像头",
                                None,
                                ButtonVariant::Secondary,
                                is_online,
                                Some(btn_w),
                                34.0,
                            )
                            .clicked()
                            {
                                trigger_mode = Some(LaunchMode::Camera);
                            }
                        });

                        // Divider + Customizable Pinned App Quick Icons
                        widgets::horizontal_divider(ui, p);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(RichText::new("常用 App").size(11.5).strong().color(p.text_muted));

                            let pinned = app.config.pinned_tray_apps.clone();
                            for pin in pinned.iter().take(6) {
                                if let Some(d) = &dev {
                                    app.request_app_icon(&d.serial, &pin.package);
                                }
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                                let draw_r = if resp.is_pointer_button_down_on() {
                                    r.translate(Vec2::new(0.0, 1.2))
                                } else {
                                    r
                                };
                                if let Some(tex) = app.app_icons.get(&pin.package) {
                                    ui.painter().image(
                                        tex.id(),
                                        draw_r,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    let (bg, glyph) = deck::app_brand_visual(&pin.name, &pin.package);
                                    ui.painter().rect_filled(draw_r, CornerRadius::same(9), bg);
                                    ui.painter().text(
                                        draw_r.center(),
                                        Align2::CENTER_CENTER,
                                        &glyph,
                                        FontId::proportional(13.5),
                                        Color32::WHITE,
                                    );
                                }
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    ui.painter().rect_stroke(
                                        draw_r,
                                        CornerRadius::same(9),
                                        Stroke::new(1.5_f32, p.accent),
                                        StrokeKind::Outside,
                                    );
                                }
                                if resp.on_hover_text(format!("虚拟屏启动：{}", pin.name)).clicked() && is_online {
                                    trigger_app = Some((pin.package.clone(), pin.name.clone()));
                                }
                            }

                            // "+" button to customize / add / replace favorite apps!
                            let (pr, presp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                            ui.painter().rect(
                                pr,
                                CornerRadius::same(9),
                                if presp.hovered() { p.accent_soft } else { p.surface_subtle },
                                Stroke::new(
                                    1.0_f32,
                                    if presp.hovered() { p.accent_border } else { p.border_strong },
                                ),
                                StrokeKind::Inside,
                            );
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(pr.center(), Vec2::splat(14.0)),
                                Icon::Plus,
                                if presp.hovered() { p.accent_text } else { p.text_secondary },
                            );
                            if presp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if presp.on_hover_text("自定义 / 添加 / 替换常用 App").clicked() {
                                trigger_manage_favs = true;
                            }
                        });
                    });
                });
        });

    if let Some(pos) = trigger_theme_pos {
        app.trigger_theme_toggle(pos);
    }
    if trigger_manage_favs {
        app.managing_favorites = true;
        app.replacing_favorite_slot = None;
    }
    if let Some(dev) = app.selected_device().cloned() {
        if trigger_stop {
            app.stop_mirror(&dev.serial);
        }
        if let Some(m) = trigger_mode {
            app.start_session(&dev.serial, m, false);
        }
        if let Some((pkg, name)) = trigger_app {
            app.start_app_session(&dev.serial, LaunchMode::VirtualDisplay, Some((&pkg, &name)), false);
        }
    }
}

/// Window Close (`×`) Choice Dialog: Minimize to Tray vs Quit Directly + Remember Choice.
fn render_close_choice_dialog(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let screen = ctx.screen_rect();
    let scrim = if p.is_dark {
        Color32::from_rgba_unmultiplied(8, 12, 18, 175)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 95)
    };
    ctx.layer_painter(egui::LayerId::new(Order::Foreground, egui::Id::new("close_scrim")))
        .rect_filled(screen, CornerRadius::ZERO, scrim);

    let mut do_tray = false;
    let mut do_quit = false;
    let mut do_cancel = false;

    egui::Area::new(egui::Id::new("close_choice_dialog_area"))
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border_strong))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(20))
                .shadow(p.toast_shadow)
                .show(ui, |ui| {
                    ui.set_width(310.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("关闭 Scrcpy Desk")
                                    .size(16.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (xr, xresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                draw_icon(
                                    ui.painter(),
                                    Rect::from_center_size(xr.center(), Vec2::splat(13.0)),
                                    Icon::Close,
                                    if xresp.hovered() { p.text_primary } else { p.text_muted },
                                );
                                if xresp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if xresp.clicked() {
                                    do_cancel = true;
                                }
                            });
                        });

                        ui.label(
                            RichText::new("最小化到系统托盘后，仍可接收手机通知并左键快速启动投屏。")
                                .size(12.0)
                                .color(p.text_secondary),
                        );

                        ui.add_space(4.0);
                        if studio_button_sized(
                            ui,
                            p,
                            "最小化到系统托盘",
                            None,
                            ButtonVariant::Primary,
                            true,
                            Some(310.0),
                            38.0,
                        )
                        .clicked()
                        {
                            do_tray = true;
                        }
                        if studio_button_sized(
                            ui,
                            p,
                            "直接退出程序",
                            None,
                            ButtonVariant::Secondary,
                            true,
                            Some(310.0),
                            36.0,
                        )
                        .clicked()
                        {
                            do_quit = true;
                        }

                        ui.add_space(2.0);
                        ui.checkbox(
                            &mut app.close_remember_choice,
                            RichText::new("记住我的选择（可在画质与系统设置中更改）")
                                .size(11.5)
                                .color(p.text_muted),
                        );
                    });
                });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        do_cancel = true;
    }

    if do_tray {
        if app.close_remember_choice {
            app.config.close_action = CloseAction::MinimizeToTray;
            app.save_config();
        }
        app.minimize_to_tray_now(ctx);
    } else if do_quit {
        if app.close_remember_choice {
            app.config.close_action = CloseAction::Quit;
            app.save_config();
        }
        app.request_quit_now(ctx);
    } else if do_cancel {
        app.show_close_dialog = false;
    }
}

/// Custom Borderless, Theme-Adapted (Light/Dark) Fluent System Tray Popup Viewport!
fn render_tray_popup_viewport(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some(pos) = app.tray_popup else {
        return;
    };
    let pinned = app.config.pinned_tray_apps.clone();
    let app_rows = pinned.len().min(6);
    let height = 228.0 + (app_rows as f32) * 32.0;

    let dev = app.selected_device().cloned();
    let dev_name = dev
        .as_ref()
        .map(|d| app.device_display_name(d))
        .unwrap_or_else(|| "等待设备连接".to_string());
    let bat_str = dev
        .as_ref()
        .and_then(|d| d.battery_level)
        .map(|b| format!(" · 电量 {}%", b))
        .unwrap_or_default();
    let is_online = dev.as_ref().is_some_and(|d| d.state == DeviceState::Online);

    enum TrayAct {
        Phys,
        Cam,
        VdApp(String, String),
        Wake,
        Sleep,
        Show,
        Quit,
        ClosePopup,
    }
    let mut act: Option<TrayAct> = None;

    let vp_id = egui::ViewportId::from_hash_of("scrcpy_desk_fluent_tray_popup");
    let builder = egui::ViewportBuilder::default()
        .with_title("Scrcpy Desk Tray")
        .with_decorations(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_position(pos)
        .with_inner_size([246.0, height]);

    ctx.show_viewport_immediate(vp_id, builder, |ctx, _class| {
        let p_sub = theme::apply_theme(ctx, app.config.theme);
        egui::CentralPanel::default()
            .frame(fluent_menu_frame(&p_sub).corner_radius(CornerRadius::same(12)))
            .show(ctx, |ui| {
                let w = 232.0;
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;

                    // Header
                    Frame::new().inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new(&dev_name)
                                    .size(13.0)
                                    .strong()
                                    .color(p_sub.text_primary),
                            );
                            let sub = if is_online {
                                format!("● 已连接{}", bat_str)
                            } else {
                                "● 未连接设备".to_string()
                            };
                            ui.label(
                                RichText::new(sub)
                                    .size(11.0)
                                    .color(if is_online { p_sub.success } else { p_sub.text_muted }),
                            );
                        });
                    });

                    fluent_menu_separator(ui, &p_sub, w);

                    if fluent_menu_item(ui, &p_sub, w, Some(Icon::Smartphone), "显示实体主屏", "左键", true, false).clicked() {
                        act = Some(TrayAct::Phys);
                    }
                    if fluent_menu_item(ui, &p_sub, w, Some(Icon::Camera), "启动摄像头", "", false, false).clicked() {
                        act = Some(TrayAct::Cam);
                    }

                    if !pinned.is_empty() {
                        fluent_menu_separator(ui, &p_sub, w);
                        for pin in pinned.iter().take(6) {
                            let lbl = format!("{}（虚拟屏）", pin.name);
                            if fluent_menu_item(ui, &p_sub, w, Some(Icon::Monitor), &lbl, "", false, false).clicked() {
                                act = Some(TrayAct::VdApp(pin.package.clone(), pin.name.clone()));
                            }
                        }
                    }

                    fluent_menu_separator(ui, &p_sub, w);
                    if fluent_menu_item(ui, &p_sub, w, Some(Icon::Sun), "唤醒手机屏幕", "", false, false).clicked() {
                        act = Some(TrayAct::Wake);
                    }
                    if fluent_menu_item(ui, &p_sub, w, Some(Icon::Moon), "关闭手机屏幕", "", false, false).clicked() {
                        act = Some(TrayAct::Sleep);
                    }

                    fluent_menu_separator(ui, &p_sub, w);
                    if fluent_menu_item(ui, &p_sub, w, Some(Icon::ExpandMode), "展开主窗口", "", false, false).clicked() {
                        act = Some(TrayAct::Show);
                    }
                    if fluent_menu_item(ui, &p_sub, w, Some(Icon::Close), "退出程序", "", false, true).clicked() {
                        act = Some(TrayAct::Quit);
                    }
                });
            });

        let focus_lost = app
            .tray_popup_opened_at
            .is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(350))
            && ctx.input(|i| i.viewport().focused == Some(false));
        if focus_lost
            || ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested())
        {
            act = Some(TrayAct::ClosePopup);
        }
    });

    if let Some(a) = act {
        app.tray_popup = None;
        app.tray_popup_opened_at = None;
        match a {
            TrayAct::Phys => {
                if let Some(d) = dev {
                    app.start_session(&d.serial, LaunchMode::Physical, false);
                }
            }
            TrayAct::Cam => {
                if let Some(d) = dev {
                    app.start_session(&d.serial, LaunchMode::Camera, false);
                }
            }
            TrayAct::VdApp(pkg, name) => {
                if let Some(d) = dev {
                    app.start_app_session(&d.serial, LaunchMode::VirtualDisplay, Some((&pkg, &name)), false);
                }
            }
            TrayAct::Wake => {
                if let Some(d) = dev {
                    app.send_key_action(&d.serial, KeyAction::WakeUp, "唤醒屏幕");
                }
            }
            TrayAct::Sleep => {
                if let Some(d) = dev {
                    app.send_key_action(&d.serial, KeyAction::Sleep, "关闭屏幕");
                }
            }
            TrayAct::Show => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            TrayAct::Quit => {
                app.request_quit_now(ctx);
            }
            TrayAct::ClosePopup => {}
        }
    }
    let _ = p;
}

fn render_device_context_menu(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some((pos, serial)) = app.device_context_menu.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    let clamped = Pos2::new(
        pos.x.min(screen.right() - 210.0).max(8.0),
        pos.y.min(screen.bottom() - 100.0).max(8.0),
    );
    let mut close = false;
    let mut select_dev = false;
    let mut remove_dev = false;

    let area_resp = egui::Area::new(egui::Id::new("device_fluent_ctx_menu"))
        .order(Order::Foreground)
        .fixed_pos(clamped)
        .show(ctx, |ui| {
            fluent_menu_frame(p).show(ui, |ui| {
                let w = 186.0;
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if fluent_menu_item(ui, p, w, Some(Icon::Smartphone), "切换到此设备", "", true, false).clicked() {
                        select_dev = true;
                        close = true;
                    }
                    fluent_menu_separator(ui, p, w);
                    if fluent_menu_item(ui, p, w, Some(Icon::Trash), "断开并移除设备", "", false, true).clicked() {
                        remove_dev = true;
                        close = true;
                    }
                });
            });
        })
        .response;

    if ctx.input(|i| {
        i.key_pressed(egui::Key::Escape)
            || (i.pointer.any_click()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pt| !area_resp.rect.contains(pt)))
    }) {
        close = true;
    }

    if select_dev {
        app.select_device(serial.clone());
        app.switch_tab(ActiveTab::Deck);
    }
    if remove_dev {
        app.remove_or_disconnect_device(&serial);
    }
    if close {
        app.device_context_menu = None;
    }
}

fn fixed_header_icon_btn(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    active: bool,
    alert_dot: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), resp.hovered());
    let press_y = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let draw_rect = rect.translate(Vec2::new(0.0, press_y));

    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };

    let (bg, border, fg) = if active {
        (p.accent_soft, p.accent_border, p.accent_text)
    } else {
        (
            lerp_c(p.surface, p.surface_hover, hover_t),
            lerp_c(p.border, p.border_strong, hover_t),
            lerp_c(p.text_secondary, p.text_primary, hover_t),
        )
    };

    ui.painter().rect(
        draw_rect,
        CornerRadius::same(9),
        bg,
        Stroke::new(if active { 1.3_f32 } else { 1.0_f32 }, border),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(draw_rect.center(), Vec2::splat(15.5)),
        icon,
        fg,
    );

    if alert_dot {
        ui.painter().circle_filled(
            Pos2::new(draw_rect.right() - 6.0, draw_rect.top() + 6.0),
            3.4,
            p.danger,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// True Circular Clip-Path Theme Reveal (Telegram / View Transitions style):
/// Renders the captured OLD-theme screenshot as a textured `egui::Mesh` annulus (full screen
/// minus an expanding transparent inner circle centered at the Sun/Moon button), exposing the
/// live NEW-theme UI directly inside the expanding hole with ZERO flat opaque circle overlay!
fn render_true_circular_reveal(
    ctx: &egui::Context,
    origin: Pos2,
    started_at: std::time::Instant,
    old_tex: &egui::TextureHandle,
    p: &Palette,
) {
    let screen = ctx.screen_rect();
    if screen.width() <= 1.0 || screen.height() <= 1.0 {
        return;
    }

    let elapsed = started_at.elapsed().as_secs_f32();
    let duration = 0.44_f32;
    let t = (elapsed / duration).clamp(0.0, 1.0);
    // Smooth cubic ease-in-out / ease-out curve
    let eased = 1.0 - (1.0 - t).powi(3);

    let corners = [
        screen.left_top(),
        screen.right_top(),
        screen.left_bottom(),
        screen.right_bottom(),
    ];
    let max_radius = corners
        .iter()
        .map(|c| origin.distance(*c))
        .fold(0.0_f32, f32::max)
        + 24.0;

    let inner_r = (max_radius * eased).max(0.5);
    let outer_r = max_radius + 48.0;

    let segments: usize = 72;
    let mut mesh = Mesh::with_texture(old_tex.id());
    mesh.vertices.reserve((segments + 1) * 2);
    mesh.indices.reserve(segments * 6);

    let to_uv = |pt: Pos2| -> Pos2 {
        Pos2::new(
            (pt.x - screen.left()) / screen.width(),
            (pt.y - screen.top()) / screen.height(),
        )
    };

    for i in 0..=segments {
        let angle = (i as f32 / segments as f32) * TAU;
        let dir = Vec2::new(angle.cos(), angle.sin());
        let p_in = origin + dir * inner_r;
        let p_out = origin + dir * outer_r;

        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_in,
            uv: to_uv(p_in),
            color: Color32::WHITE,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_out,
            uv: to_uv(p_out),
            color: Color32::WHITE,
        });
    }

    for i in 0..segments {
        let base = (i * 2) as u32;
        mesh.indices.push(base);
        mesh.indices.push(base + 1);
        mesh.indices.push(base + 3);
        mesh.indices.push(base);
        mesh.indices.push(base + 3);
        mesh.indices.push(base + 2);
    }

    let painter = ctx
        .layer_painter(egui::LayerId::new(
            Order::Foreground,
            egui::Id::new("true_circular_clip_reveal"),
        ))
        .with_clip_rect(screen);
    painter.add(Shape::mesh(mesh));

    // Crisp ultra-thin hairline edge right along the expanding reveal wave
    let ring_alpha = ((1.0 - t) * 140.0) as u8;
    let ring_col = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), ring_alpha);
    painter.circle_stroke(origin, inner_r, Stroke::new(1.5_f32, ring_col));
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

    let box_rect = Rect::from_center_size(screen.center(), Vec2::new(450.0, 174.0));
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

    let target_dir = if app.active_tab == ActiveTab::Files {
        app.fm_current_dir.as_str()
    } else {
        app.config.push_target_dir.as_str()
    };

    painter.text(
        Pos2::new(box_rect.center().x, box_rect.top() + 98.0),
        Align2::CENTER_CENTER,
        "松开鼠标立即执行",
        FontId::proportional(16.0),
        p.text_primary,
    );
    painter.text(
        Pos2::new(box_rect.center().x, box_rect.top() + 128.0),
        Align2::CENTER_CENTER,
        format!(".apk 文件默认自动安装 · 其它文件上传至 {}", target_dir),
        FontId::proportional(12.5),
        p.text_secondary,
    );
}

fn render_toasts(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let mut folder_to_open = None;
    let mut launch_vd: Option<(String, String, String)> = None;

    egui::Area::new(egui::Id::new("studio_toast_area"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-22.0, -22.0))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for toast in &app.toasts {
                    let age = toast.created_at.elapsed().as_secs_f32();
                    let limit = if toast.launch_vd_app.is_some() { 6.5 } else { 4.2 };
                    let enter = (age / 0.18).clamp(0.0, 1.0);
                    let slide_x = (1.0 - enter).powi(3) * 28.0;
                    let remain = (1.0 - age / limit).clamp(0.0, 1.0);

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
                                    if let Some((s, pkg, name)) = &toast.launch_vd_app {
                                        if studio_button(
                                            ui,
                                            p,
                                            "虚拟屏打开",
                                            Some(Icon::Monitor),
                                            ButtonVariant::Primary,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            launch_vd = Some((s.clone(), pkg.clone(), name.clone()));
                                        }
                                    } else if let Some(dir) = &toast.open_folder {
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
    if let Some((serial, pkg, name)) = launch_vd {
        app.start_app_session(&serial, LaunchMode::VirtualDisplay, Some((&pkg, &name)), false);
    }
}
