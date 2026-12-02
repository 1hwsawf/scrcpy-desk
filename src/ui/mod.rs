pub mod deck;
pub mod files;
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
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp, GITHUB_REPO_URL};
use crate::config::{LaunchMode, ThemeMode};
use crate::paths;
use crate::system;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{device_pill_tab, studio_button, ButtonVariant};

pub fn render_root(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    // Top Navigation Bar:
    // - Left: Device Switcher Pills (NO duplicate "Scrcpy Desk" title!) + "+ 添加设备"
    // - Right: Fixed-position 36x36 ICON-ONLY toolbar (never shifts when text/state changes!)
    //   [Refresh] [Files] [Video Params] [Logs] [GitHub] [Theme Toggle]
    egui::TopBottomPanel::top("swiss_top_header_v3")
        .exact_height(58.0)
        .frame(
            Frame::new()
                .fill(p.header)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::symmetric(20, 11)),
        )
        .show(ctx, |ui| {
            let bar_rect = ui.max_rect().expand2(Vec2::new(20.0, 11.0));
            ui.painter().line_segment(
                [
                    Pos2::new(bar_rect.left(), bar_rect.bottom()),
                    Pos2::new(bar_rect.right(), bar_rect.bottom()),
                ],
                Stroke::new(1.0_f32, p.border),
            );

            let mut select_dev: Option<String> = None;
            let mut remove_dev: Option<String> = None;
            let mut next_tab: Option<ActiveTab> = None;
            let mut trigger_theme_pos: Option<Pos2> = None;
            let mut trigger_refresh = false;
            let mut trigger_github = false;

            let full_w = ui.available_width();
            // Fixed right toolbar width: 6 icons * 36px + 5 gaps * 8px = 256px (100% locked!)
            let right_bar_w = 6.0 * 36.0 + 5.0 * 8.0;
            let left_bar_w = (full_w - right_bar_w - 16.0).max(260.0);

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;

                // Left Device Switcher Zone (strictly spans left_bar_w so right 6 icons NEVER shift!)
                ui.allocate_ui_with_layout(
                    Vec2::new(left_bar_w, 36.0),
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
                            resp.context_menu(|ui| {
                                if ui.button("切换到此设备").clicked() {
                                    select_dev = Some(dev.serial.clone());
                                    next_tab = Some(ActiveTab::Deck);
                                    ui.close_menu();
                                }
                                if ui.button("断开并移除设备").clicked() {
                                    remove_dev = Some(dev.serial.clone());
                                    ui.close_menu();
                                }
                            });
                        }

                        // "+ 添加设备" dashed pill
                        let add_active = app.active_tab == ActiveTab::Wireless;
                        let (ar, aresp) = ui.allocate_exact_size(Vec2::new(98.0, 34.0), Sense::click());
                        let abg = if add_active || aresp.hovered() {
                            p.accent_soft
                        } else {
                            p.surface_subtle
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
                            Stroke::new(1.1_f32, aborder),
                            StrokeKind::Inside,
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(Pos2::new(ar.left() + 18.0, ar.center().y), Vec2::splat(13.0)),
                            Icon::Plus,
                            p.accent_text,
                        );
                        ui.painter().text(
                            Pos2::new(ar.left() + 30.0, ar.center().y),
                            Align2::LEFT_CENTER,
                            "添加设备",
                            egui::FontId::proportional(12.5),
                            p.accent_text,
                        );
                        if aresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if aresp.on_hover_text("连接局域网无线设备或配对新手机").clicked() {
                            next_tab = Some(ActiveTab::Wireless);
                        }
                    },
                );

                // Right Fixed-Position ICON-ONLY Toolbar (zero text, exact 36×36 slots!)
                ui.allocate_ui_with_layout(
                    Vec2::new(right_bar_w, 36.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        // 1. Refresh icon (shows smart rule in tooltip, never changes width!)
                        let refresh_tip = if app.has_online_device() {
                            "立即刷新设备（已连接设备时每 5 分钟自动刷新）"
                        } else {
                            "立即刷新设备（未连接设备时每 5 秒自动扫描）"
                        };
                        if fixed_header_icon_btn(ui, p, Icon::Refresh, false, false, refresh_tip).clicked() {
                            trigger_refresh = true;
                        }

                        // 2. Full-Screen File Manager icon
                        if fixed_header_icon_btn(
                            ui,
                            p,
                            Icon::Folder,
                            app.active_tab == ActiveTab::Files,
                            false,
                            "手机文件管理（全屏视图 · 书签 & 拖拽上传）",
                        )
                        .clicked()
                        {
                            next_tab = Some(if app.active_tab == ActiveTab::Files {
                                ActiveTab::Deck
                            } else {
                                ActiveTab::Files
                            });
                        }

                        // 3. Detailed Video & Frame Generation Params icon
                        if fixed_header_icon_btn(
                            ui,
                            p,
                            Icon::Sliders,
                            app.active_tab == ActiveTab::Preferences,
                            false,
                            "高级画质、刷新率与帧生成参数",
                        )
                        .clicked()
                        {
                            next_tab = Some(if app.active_tab == ActiveTab::Preferences {
                                ActiveTab::Deck
                            } else {
                                ActiveTab::Preferences
                            });
                        }

                        // 4. Logs & Environment icon (red corner dot if any error exists, zero width shift!)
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

                        // 5. GitHub Repository icon (positioned directly to the LEFT of Day/Night toggle!)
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

                        // 6. Day/Night Circular Reveal Theme Toggle icon
                        let (theme_ic, theme_tip) = match app.config.theme {
                            ThemeMode::Light => (Icon::Moon, "切换深色主题（圆形扩散动效）"),
                            ThemeMode::Dark => (Icon::Sun, "切换浅色主题（圆形扩散动效）"),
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
            if let Some(serial) = remove_dev {
                app.remove_or_disconnect_device(&serial);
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

    // Smooth ease-out page transition (10px -> 0px over 200ms)
    let elapsed = app
        .tab_switched_at
        .elapsed()
        .min(app.device_switched_at.elapsed())
        .as_secs_f32();
    let progress = (elapsed / 0.20).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - progress).powi(3);
    let top_slide = ((1.0 - eased) * 10.0) as i8;

    let margin_side = if app.active_tab == ActiveTab::Files { 16 } else { 22 };
    let margin_vert = if app.active_tab == ActiveTab::Files { 14 } else { 18 };

    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(p.canvas)
                .inner_margin(Margin {
                    left: margin_side,
                    right: margin_side,
                    top: margin_vert + top_slide,
                    bottom: margin_vert,
                }),
        )
        .show(ctx, |ui| match app.active_tab {
            ActiveTab::Deck => deck::render(app, ui, p),
            ActiveTab::Files => files::render(app, ui, p),
            ActiveTab::Wireless => wireless::render(app, ui, p),
            ActiveTab::Preferences => preferences::render(app, ui, p),
            ActiveTab::Logs => logs::render(app, ui, p),
        });

    // Drag & Drop Overlay
    let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if hovering_files {
        render_drop_overlay(app, ctx, p);
    }

    // Animated Floating Toast Stack (bottom-right, supports clickable phone notifications!)
    if !app.toasts.is_empty() {
        render_toasts(app, ctx, p);
    }

    // Circular Expanding Theme Reveal Animation Overlay (radiates out from the Sun/Moon button!)
    if let Some(anim) = app.theme_reveal.clone() {
        render_theme_reveal_overlay(ctx, &anim);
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), resp.hovered());
    let press_y = if resp.is_pointer_button_down_on() { 1.2 } else { 0.0 };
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
        Stroke::new(if active { 1.4_f32 } else { 1.0_f32 }, border),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(draw_rect.center(), Vec2::splat(16.5)),
        icon,
        fg,
    );

    if alert_dot {
        ui.painter().circle_filled(
            Pos2::new(draw_rect.right() - 6.0, draw_rect.top() + 6.0),
            3.6,
            p.danger,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// Renders the circular wave expanding outward from the Sun/Moon button to cover the whole screen.
fn render_theme_reveal_overlay(ctx: &egui::Context, anim: &crate::app::ThemeRevealAnim) {
    let screen = ctx.screen_rect();
    let elapsed = anim.started_at.elapsed().as_secs_f32();
    let total_dur = 0.48_f32;
    let t = (elapsed / total_dur).clamp(0.0, 1.0);

    // Compute exact distance from the clicked button to the farthest corner of the viewport
    let corners = [
        screen.left_top(),
        screen.right_top(),
        screen.left_bottom(),
        screen.right_bottom(),
    ];
    let max_radius = corners
        .iter()
        .map(|c| anim.origin.distance(*c))
        .fold(0.0_f32, f32::max)
        + 40.0;

    // Ease-out radial expansion reaches full coverage quickly, then smoothly dissolves
    let expand_t = (elapsed / 0.24).clamp(0.0, 1.0);
    let eased_expand = 1.0 - (1.0 - expand_t).powi(3);
    let radius = max_radius * eased_expand;

    let alpha_factor = if elapsed < 0.20 {
        (elapsed / 0.08).clamp(0.0, 1.0) * 0.92
    } else {
        let fade_t = ((elapsed - 0.20) / (total_dur - 0.20)).clamp(0.0, 1.0);
        (1.0 - fade_t).powi(2) * 0.92
    };

    let target_palette = Palette::for_mode(anim.target_theme);
    let fill = Color32::from_rgba_unmultiplied(
        target_palette.canvas.r(),
        target_palette.canvas.g(),
        target_palette.canvas.b(),
        (alpha_factor * 255.0) as u8,
    );
    let ring = Color32::from_rgba_unmultiplied(
        target_palette.accent.r(),
        target_palette.accent.g(),
        target_palette.accent.b(),
        ((1.0 - t) * 180.0) as u8,
    );

    let painter = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        egui::Id::new("circular_theme_reveal"),
    ));
    painter.circle(anim.origin, radius, fill, Stroke::new(2.5_f32, ring));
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
        egui::FontId::proportional(16.0),
        p.text_primary,
    );
    painter.text(
        Pos2::new(box_rect.center().x, box_rect.top() + 128.0),
        Align2::CENTER_CENTER,
        format!(".apk 文件默认自动安装 · 其它文件上传至 {}", target_dir),
        egui::FontId::proportional(12.5),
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
