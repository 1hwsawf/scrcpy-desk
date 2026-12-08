use chrono::{Local, Timelike};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::adb::{ConnectionKind, DeviceState, KeyAction};
use crate::app::{ActiveTab, ScrcpyDeskApp};
use crate::config::{LaunchMode, ThemeMode};
use crate::i18n::t;
use crate::scrcpy::AndroidAppInfo;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::liquid_glass::{
    draw_glass_surface, draw_gradient_squircle, draw_ios_squircle_icon, draw_rounded_textured_rect,
    GlassStyle, WALLPAPERS,
};
use crate::ui::lockscreen::{draw_ios_battery_pill, glass_chip_btn, truncate_chars};
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, studio_toggle, ButtonVariant};

/// Renders the adapted pure-Rust iOS 26 Liquid Glass Home Screen (only interactive when unlocked).
pub fn render_home_screen(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lock_anim = app.lock_anim.clamp(0.0, 1.0);
    if app.is_locked && lock_anim <= 0.002 {
        return;
    }

    let screen = ctx.screen_rect();
    let lang = app.config.language;
    let is_dark = p.is_dark;
    let reduce_tx = app.config.reduce_transparency;

    let selected = app
        .selected_device()
        .filter(|d| d.state == DeviceState::Online)
        .or_else(|| app.devices.iter().find(|d| d.state == DeviceState::Online))
        .cloned();
    let serial_opt = selected.as_ref().map(|d| d.serial.clone());
    let dev_name = selected
        .as_ref()
        .map(|d| app.device_display_name(d))
        .unwrap_or_else(|| t(lang, "未连接", "Disconnected").to_string());
    let battery = selected.as_ref().and_then(|d| d.battery_level);
    let is_wifi = selected
        .as_ref()
        .is_some_and(|d| d.connection == ConnectionKind::Wifi);

    let active_sessions = serial_opt
        .as_deref()
        .map(|s| app.scrcpy.active_sessions_for(s))
        .unwrap_or_default();
    let vd_count = active_sessions
        .iter()
        .filter(|(_, _, m, _)| *m == LaunchMode::VirtualDisplay)
        .count();
    let is_mirroring = serial_opt
        .as_deref()
        .is_some_and(|s| app.is_device_mirroring(s));
    let live_fps = serial_opt
        .as_deref()
        .and_then(|s| app.live_fps.get(s).copied());

    // Deferred actions collected cleanly during UI pass
    let mut act_toggle_mirror = false;
    let mut act_stop_all = false;
    let mut act_open_vd_hub = false;
    let mut act_open_camera = false;
    let mut act_open_wireless = false;
    let mut act_open_files = false;
    let mut act_screenshot = false;
    let mut act_open_cc = false;
    let mut act_open_settings = false;
    let mut act_open_spotlight = false;
    let mut act_lock_screen = false;
    let mut act_refresh_apps = false;
    let mut act_launch_app: Option<AndroidAppInfo> = None;
    let mut act_context_app: Option<(Pos2, AndroidAppInfo)> = None;
    let mut icon_requests: Vec<String> = Vec::new();

    // Subtle scale-in as Lock Screen slides away (0.94 -> 1.0)
    let home_opacity = lock_anim.clamp(0.0, 1.0);
    let home_interactable = !app.is_locked
        && !app.settings_open
        && !app.control_center_open
        && !app.spotlight_open
        && !app.vd_hub_open
        && !app.camera_app_open
        && app.active_tab == ActiveTab::Deck;

    egui::Area::new(egui::Id::new("ios26_home_screen_layer"))
        .order(Order::Background)
        .fixed_pos(screen.min)
        .interactable(home_interactable)
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(home_opacity);
            ui.set_min_size(screen.size());
            ui.set_max_size(screen.size());

            let side_pad = 16.0;
            let content_w = (screen.width() - side_pad * 2.0).max(260.0);

            // 1. Top Status Bar + Interactive Dynamic Island
            let sb_rect = Rect::from_min_size(
                Pos2::new(screen.left() + side_pad, screen.top() + 10.0),
                Vec2::new(content_w, 30.0),
            );
            render_home_status_bar(
                ui,
                sb_rect,
                &dev_name,
                battery,
                is_wifi,
                is_mirroring,
                live_fps,
                app.island_expanded,
                lang,
                &mut app.island_expanded,
                &mut act_lock_screen,
                &mut act_open_cc,
            );

            // Optional Expanded Dynamic Island quick pill (floats smoothly right below status bar)
            let mut grid_top = sb_rect.bottom() + 14.0;
            if app.island_expanded {
                let exp_rect = Rect::from_min_size(
                    Pos2::new(screen.left() + side_pad, sb_rect.bottom() + 8.0),
                    Vec2::new(content_w, 54.0),
                );
                ui.painter().rect(
                    exp_rect,
                    CornerRadius::same(22),
                    Color32::from_rgba_unmultiplied(12, 12, 16, 240),
                    Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 48)),
                    StrokeKind::Inside,
                );
                let inner = exp_rect.shrink2(Vec2::new(12.0, 8.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.horizontal_centered(|ui| {
                        let m_lbl = if is_mirroring {
                            t(lang, "停止投屏", "Stop")
                        } else {
                            t(lang, "快速投屏", "Mirror")
                        };
                        let m_bg = if is_mirroring {
                            Color32::from_rgba_unmultiplied(255, 69, 58, 210)
                        } else {
                            Color32::from_rgba_unmultiplied(10, 132, 255, 220)
                        };
                        if glass_chip_btn(ui, m_lbl, Some(Icon::Monitor), m_bg, Color32::WHITE) {
                            if is_mirroring {
                                act_stop_all = true;
                            } else {
                                act_toggle_mirror = true;
                            }
                            app.island_expanded = false;
                        }
                        ui.add_space(6.0);
                        if glass_chip_btn(
                            ui,
                            t(lang, "控制中心", "Controls"),
                            Some(Icon::Sliders),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                            Color32::WHITE,
                        ) {
                            act_open_cc = true;
                            app.island_expanded = false;
                        }
                        ui.add_space(6.0);
                        if glass_chip_btn(
                            ui,
                            t(lang, "锁屏切设备", "Lock"),
                            Some(Icon::Lock),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                            Color32::WHITE,
                        ) {
                            act_lock_screen = true;
                            app.island_expanded = false;
                        }
                    });
                });
                grid_top = exp_rect.bottom() + 12.0;
            }

            // 2. Bottom Fixed Anchor Calculation (Spotlight Pill + Floating Liquid Glass Dock — ZERO CLIPPING!)
            let dock_h = 74.0;
            let dock_bottom_pad = 12.0;
            let dock_rect = Rect::from_min_max(
                Pos2::new(screen.left() + 14.0, screen.bottom() - dock_bottom_pad - dock_h),
                Pos2::new(screen.right() - 14.0, screen.bottom() - dock_bottom_pad),
            );
            let spot_h = 26.0;
            let spot_w = 104.0;
            let spot_rect = Rect::from_center_size(
                Pos2::new(screen.center().x, dock_rect.top() - 12.0 - spot_h * 0.5),
                Vec2::new(spot_w, spot_h),
            );

            // 3. Scrollable Main Home Screen Canvas strictly bounded between Status Bar and Spotlight!
            let scroll_rect = Rect::from_min_max(
                Pos2::new(screen.left() + side_pad, grid_top),
                Pos2::new(screen.right() - side_pad, spot_rect.top() - 10.0),
            );

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
                ui.set_clip_rect(scroll_rect);
                egui::ScrollArea::vertical()
                    .id_salt("ios26_home_apps_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        let gap = 14.0;
                        let col_w = ((avail_w - gap * 3.0) / 4.0).max(52.0);
                        let icon_sz = col_w.clamp(50.0, 62.0);
                        let cell_h = icon_sz + 22.0;

                        // === TOP HERO BLOCK: 2x2 Live Mirror Widget (Left) + 2x2 Utility Icons (Right) ===
                        let hero_h = cell_h * 2.0 + 10.0;
                        let (hero_rect, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, hero_h), Sense::hover());

                        let widget_w = col_w * 2.0 + gap;
                        let widget_rect = Rect::from_min_size(
                            hero_rect.min,
                            Vec2::new(widget_w, hero_h - 18.0),
                        );

                        // Draw 2x2 Live Preview Glass Widget
                        draw_live_preview_widget(
                            app,
                            ui,
                            screen,
                            widget_rect,
                            serial_opt.as_deref(),
                            &dev_name,
                            is_mirroring,
                            live_fps,
                            vd_count,
                            is_dark,
                            reduce_tx,
                            lang,
                            &mut act_toggle_mirror,
                            &mut act_open_vd_hub,
                        );
                        // Widget caption cleanly below widget (matches iOS widget label)
                        ui.painter().text(
                            Pos2::new(widget_rect.center().x, hero_rect.bottom() - 8.0),
                            Align2::CENTER_CENTER,
                            t(lang, "投屏预览", "Live Preview"),
                            FontId::proportional(11.0),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                        );

                        // Right 2x2 Built-in Utility Icons
                        let right_x0 = hero_rect.left() + widget_w + gap;
                        let right_x1 = right_x0 + col_w + gap;
                        let row1_y = hero_rect.top();
                        let row2_y = hero_rect.top() + cell_h + 10.0;

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(right_x0, row1_y), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            if is_mirroring {
                                t(lang, "投屏中", "Mirroring")
                            } else {
                                t(lang, "投屏", "Mirror")
                            },
                            Color32::from_rgb(0x2F, 0x9C, 0xFF),
                            Color32::from_rgb(0x00, 0x62, 0xE6),
                            Icon::Monitor,
                            Color32::WHITE,
                            if is_mirroring { Some("●".to_string()) } else { None },
                            Color32::from_rgb(0x30, 0xD1, 0x58),
                            "tile_mirror",
                        ) {
                            act_toggle_mirror = true;
                        }

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(right_x1, row1_y), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            t(lang, "虚拟屏", "Virtual"),
                            Color32::from_rgb(0xB1, 0x6C, 0xFF),
                            Color32::from_rgb(0x6D, 0x3A, 0xF5),
                            Icon::ExpandMode,
                            Color32::WHITE,
                            if vd_count > 0 { Some(vd_count.to_string()) } else { None },
                            Color32::from_rgb(0xFF, 0x3B, 0x30),
                            "tile_vd",
                        ) {
                            act_open_vd_hub = true;
                        }

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(right_x0, row2_y), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            t(lang, "无线配对", "Wireless"),
                            Color32::from_rgb(0x46, 0xDE, 0x7A),
                            Color32::from_rgb(0x18, 0xA9, 0x57),
                            Icon::Wifi,
                            Color32::WHITE,
                            None,
                            Color32::TRANSPARENT,
                            "tile_wireless",
                        ) {
                            act_open_wireless = true;
                        }

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(right_x1, row2_y), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            t(lang, "摄像头", "Camera"),
                            Color32::from_rgb(0xC8, 0xCC, 0xD4),
                            Color32::from_rgb(0x6C, 0x70, 0x7A),
                            Icon::Camera,
                            Color32::from_rgb(0x1C, 0x1C, 0x1E),
                            None,
                            Color32::TRANSPARENT,
                            "tile_camera",
                        ) {
                            act_open_camera = true;
                        }

                        ui.add_space(12.0);

                        // === ROW 3: 4 Built-in Utility Apps ===
                        let (row3_rect, _) =
                            ui.allocate_exact_size(Vec2::new(avail_w, cell_h), Sense::hover());
                        let xs = [
                            row3_rect.left(),
                            row3_rect.left() + (col_w + gap),
                            row3_rect.left() + (col_w + gap) * 2.0,
                            row3_rect.left() + (col_w + gap) * 3.0,
                        ];

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(xs[0], row3_rect.top()), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            t(lang, "文件", "Files"),
                            Color32::from_rgb(0xF6, 0xF8, 0xFC),
                            Color32::from_rgb(0xDC, 0xE2, 0xEC),
                            Icon::Folder,
                            Color32::from_rgb(0x00, 0x7A, 0xFF),
                            None,
                            Color32::TRANSPARENT,
                            "tile_files",
                        ) {
                            act_open_files = true;
                        }

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(xs[1], row3_rect.top()), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            t(lang, "截屏", "Capture"),
                            Color32::from_rgb(0xFF, 0xFF, 0xFF),
                            Color32::from_rgb(0xEA, 0xEE, 0xF5),
                            Icon::Photo,
                            Color32::WHITE,
                            None,
                            Color32::TRANSPARENT,
                            "tile_shot",
                        ) {
                            act_screenshot = true;
                        }

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(xs[2], row3_rect.top()), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            t(lang, "控制中心", "Controls"),
                            Color32::from_rgb(0x4E, 0x56, 0x6A),
                            Color32::from_rgb(0x23, 0x27, 0x33),
                            Icon::Sliders,
                            Color32::WHITE,
                            None,
                            Color32::TRANSPARENT,
                            "tile_cc",
                        ) {
                            act_open_cc = true;
                        }

                        if draw_home_tile(
                            ui,
                            Rect::from_min_size(Pos2::new(xs[3], row3_rect.top()), Vec2::new(col_w, cell_h)),
                            icon_sz,
                            t(lang, "设置", "Settings"),
                            Color32::from_rgb(0xC6, 0xCA, 0xD2),
                            Color32::from_rgb(0x6E, 0x72, 0x7B),
                            Icon::AndroidGear,
                            Color32::from_rgb(0x22, 0x24, 0x2A),
                            None,
                            Color32::TRANSPARENT,
                            "tile_settings",
                        ) {
                            act_open_settings = true;
                        }

                        ui.add_space(14.0);

                        // === INSTALLED ANDROID APPS SECTION ===
                        let apps_list: Vec<AndroidAppInfo> = serial_opt
                            .as_deref()
                            .and_then(|s| app.device_apps.get(s))
                            .cloned()
                            .unwrap_or_default();

                        ui.horizontal(|ui| {
                            let title = if lang.is_en() {
                                format!("Phone Apps ({})", apps_list.len())
                            } else {
                                format!("手机应用 ({})", apps_list.len())
                            };
                            ui.label(
                                RichText::new(title)
                                    .size(12.0)
                                    .strong()
                                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 210)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if glass_chip_btn(
                                    ui,
                                    if app.loading_apps {
                                        t(lang, "加载中", "Loading")
                                    } else {
                                        t(lang, "刷新应用", "Refresh")
                                    },
                                    Some(Icon::Refresh),
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                                    Color32::WHITE,
                                ) {
                                    act_refresh_apps = true;
                                }
                            });
                        });
                        ui.add_space(8.0);

                        if apps_list.is_empty() {
                            let empty_lbl = if app.loading_apps {
                                t(lang, "正在读取手机已安装应用…", "Loading installed Android apps…")
                            } else {
                                t(lang, "点击右上角刷新以加载手机应用列表", "Tap Refresh to load installed apps")
                            };
                            ui.label(
                                RichText::new(empty_lbl)
                                    .size(11.5)
                                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 175)),
                            );
                        } else {
                            // Show real Android apps in clean 4-column iOS squircle grid
                            for chunk in apps_list.chunks(4) {
                                let (row_r, _) = ui.allocate_exact_size(
                                    Vec2::new(avail_w, cell_h),
                                    Sense::hover(),
                                );
                                for (ci, app_info) in chunk.iter().enumerate() {
                                    let cell = Rect::from_min_size(
                                        Pos2::new(
                                            row_r.left() + (col_w + gap) * ci as f32,
                                            row_r.top(),
                                        ),
                                        Vec2::new(col_w, cell_h),
                                    );
                                    let icon_r = Rect::from_center_size(
                                        Pos2::new(cell.center().x, cell.top() + icon_sz * 0.5),
                                        Vec2::splat(icon_sz),
                                    );
                                    let resp = ui.interact(
                                        cell,
                                        egui::Id::new(("home_android_app", &app_info.package)),
                                        Sense::click(),
                                    );
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let scale = if resp.is_pointer_button_down_on() {
                                        0.92
                                    } else {
                                        1.0
                                    };
                                    let draw_r = Rect::from_center_size(
                                        icon_r.center(),
                                        icon_r.size() * scale,
                                    );
                                    let rad = draw_r.width() * 0.24;

                                    if let Some(tex) = app.app_icons.get(&app_info.package) {
                                        ui.painter().rect_filled(
                                            draw_r.translate(Vec2::new(0.0, 3.0)),
                                            CornerRadius::same(rad.round() as u8),
                                            Color32::from_rgba_unmultiplied(0, 0, 0, 56),
                                        );
                                        draw_rounded_textured_rect(
                                            ui.painter(),
                                            draw_r,
                                            rad,
                                            tex.id(),
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                        ui.painter().rect_stroke(
                                            draw_r,
                                            CornerRadius::same(rad.round() as u8),
                                            Stroke::new(
                                                0.5_f32,
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 44),
                                            ),
                                            StrokeKind::Inside,
                                        );
                                    } else {
                                        if !app.app_icon_requested.contains(&app_info.package) {
                                            icon_requests.push(app_info.package.clone());
                                        }
                                        draw_monogram_squircle(ui.painter(), draw_r, &app_info.name, &app_info.package);
                                    }

                                    // Crisp centered label with subtle shadow
                                    let disp = truncate_chars(&app_info.name, 8);
                                    let lbl_pos = Pos2::new(cell.center().x, icon_r.bottom() + 11.0);
                                    ui.painter().text(
                                        lbl_pos + Vec2::new(0.0, 1.0),
                                        Align2::CENTER_CENTER,
                                        &disp,
                                        FontId::proportional(10.5),
                                        Color32::from_rgba_unmultiplied(0, 0, 0, 115),
                                    );
                                    ui.painter().text(
                                        lbl_pos,
                                        Align2::CENTER_CENTER,
                                        &disp,
                                        FontId::proportional(10.5),
                                        Color32::WHITE,
                                    );

                                    if resp.clicked() {
                                        act_launch_app = Some(app_info.clone());
                                    } else if resp.secondary_clicked() {
                                        let pos = resp
                                            .interact_pointer_pos()
                                            .unwrap_or(cell.center());
                                        act_context_app = Some((pos, app_info.clone()));
                                    }
                                }
                                ui.add_space(10.0);
                            }
                        }
                        ui.add_space(8.0);
                    });
            });

            // 4. Spotlight Search Pill (Cleanly floating above Dock)
            draw_glass_surface(
                ui.painter(),
                screen,
                spot_rect,
                13.0,
                &app.liquid_glass,
                is_dark,
                reduce_tx,
                GlassStyle::Pill,
            );
            let spot_resp = ui.interact(
                spot_rect,
                egui::Id::new("ios26_spotlight_pill"),
                Sense::click(),
            );
            if spot_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            draw_icon(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(spot_rect.center().x - 22.0, spot_rect.center().y),
                    Vec2::splat(12.0),
                ),
                Icon::Search,
                Color32::WHITE,
            );
            ui.painter().text(
                Pos2::new(spot_rect.center().x + 8.0, spot_rect.center().y),
                Align2::CENTER_CENTER,
                t(lang, "搜索", "Search"),
                FontId::proportional(11.5),
                Color32::WHITE,
            );
            if spot_resp.clicked() {
                act_open_spotlight = true;
            }

            // 5. Floating Liquid Glass Dock (Guaranteed safe padding above bottom edge!)
            draw_glass_surface(
                ui.painter(),
                screen,
                dock_rect,
                28.0,
                &app.liquid_glass,
                is_dark,
                reduce_tx,
                GlassStyle::Dock,
            );
            let dock_icon_sz = 52.0_f32.min((dock_rect.width() - 48.0) / 4.0);
            let dock_step = (dock_rect.width() - 28.0) / 4.0;
            let dock_items = [
                (
                    "dock_mirror",
                    Color32::from_rgb(0x2F, 0x9C, 0xFF),
                    Color32::from_rgb(0x00, 0x62, 0xE6),
                    Icon::Monitor,
                    Color32::WHITE,
                    is_mirroring,
                ),
                (
                    "dock_files",
                    Color32::from_rgb(0xF6, 0xF8, 0xFC),
                    Color32::from_rgb(0xDC, 0xE2, 0xEC),
                    Icon::Folder,
                    Color32::from_rgb(0x00, 0x7A, 0xFF),
                    app.active_tab == ActiveTab::Files,
                ),
                (
                    "dock_vd",
                    Color32::from_rgb(0xB1, 0x6C, 0xFF),
                    Color32::from_rgb(0x6D, 0x3A, 0xF5),
                    Icon::ExpandMode,
                    Color32::WHITE,
                    vd_count > 0 || app.vd_hub_open,
                ),
                (
                    "dock_settings",
                    Color32::from_rgb(0xC6, 0xCA, 0xD2),
                    Color32::from_rgb(0x6E, 0x72, 0x7B),
                    Icon::AndroidGear,
                    Color32::from_rgb(0x22, 0x24, 0x2A),
                    app.settings_open,
                ),
            ];

            for (i, (id, c0, c1, ic, fg, active)) in dock_items.iter().enumerate() {
                let cx = dock_rect.left() + 14.0 + dock_step * (i as f32 + 0.5);
                let cy = dock_rect.center().y - 1.0;
                let ir = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(dock_icon_sz));
                let r = ui.interact(ir, egui::Id::new(*id), Sense::click());
                if r.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let scale = if r.is_pointer_button_down_on() {
                    0.90
                } else if r.hovered() {
                    1.04
                } else {
                    1.0
                };
                let draw_r = Rect::from_center_size(ir.center(), ir.size() * scale);
                draw_ios_squircle_icon(ui.painter(), draw_r, *c0, *c1, *ic, *fg);
                if *active {
                    ui.painter().circle_filled(
                        Pos2::new(cx, dock_rect.bottom() - 6.0),
                        2.5,
                        Color32::from_rgb(0x6E, 0xF2, 0x9C),
                    );
                }
                if r.clicked() {
                    match i {
                        0 => act_toggle_mirror = true,
                        1 => act_open_files = true,
                        2 => act_open_vd_hub = true,
                        _ => act_open_settings = true,
                    }
                }
            }
        });

    // Execute queued icon fetches & actions
    if let Some(serial) = &serial_opt {
        for pkg in icon_requests.into_iter().take(12) {
            app.request_app_icon(serial, &pkg);
        }
    }
    if act_lock_screen {
        app.lock_screen();
    }
    if act_stop_all {
        if let Some(serial) = &serial_opt {
            app.stop_mirror(serial);
        }
    } else if act_toggle_mirror {
        if let Some(serial) = &serial_opt {
            if app.is_device_mirroring(serial) {
                app.stop_mirror(serial);
            } else {
                app.start_session(serial, LaunchMode::Physical, false);
            }
        }
    }
    if act_open_vd_hub {
        app.vd_hub_open = true;
    }
    if act_open_camera {
        app.camera_app_open = true;
    }
    if act_open_wireless {
        app.switch_tab(ActiveTab::Wireless);
    }
    if act_open_files {
        app.switch_tab(ActiveTab::Files);
    }
    if act_screenshot {
        if let Some(serial) = &serial_opt {
            app.take_screenshot(serial);
        }
    }
    if act_open_cc {
        app.control_center_open = true;
    }
    if act_open_settings {
        app.open_settings();
    }
    if act_open_spotlight {
        app.spotlight_open = true;
        app.spotlight_query.clear();
        app.spotlight_focus_req = true;
    }
    if act_refresh_apps {
        if let Some(serial) = &serial_opt {
            app.load_device_apps(serial);
        }
    }
    if let Some(app_info) = act_launch_app {
        if let Some(serial) = &serial_opt {
            app.start_app_session(
                serial,
                LaunchMode::VirtualDisplay,
                Some((&app_info.package, &app_info.name)),
                false,
            );
        }
    }
    if let Some((pos, app_info)) = act_context_app {
        if let Some(serial) = serial_opt {
            app.app_context_menu = Some((pos, serial, app_info));
            app.context_menu_opened_at = std::time::Instant::now();
        }
    }

    // Render Home Screen native overlays (Control Center, Spotlight, Virtual Display Hub, Camera App)
    if !app.is_locked {
        render_control_center(app, ctx, p);
        render_spotlight(app, ctx, p);
        render_vd_hub(app, ctx, p);
        render_camera_app(app, ctx, p);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_home_status_bar(
    ui: &mut Ui,
    rect: Rect,
    dev_name: &str,
    battery: Option<u8>,
    is_wifi: bool,
    is_mirroring: bool,
    live_fps: Option<u32>,
    island_expanded: bool,
    lang: crate::i18n::Language,
    island_toggle: &mut bool,
    act_lock_screen: &mut bool,
    act_open_cc: &mut bool,
) {
    let painter = ui.painter();
    let now = Local::now();
    painter.text(
        Pos2::new(rect.left() + 4.0, rect.center().y),
        Align2::LEFT_CENTER,
        format!("{:02}:{:02}", now.hour(), now.minute()),
        FontId::proportional(13.0),
        Color32::WHITE,
    );

    let _ = (dev_name, act_lock_screen);

    // Interactive Dynamic Island pill: compact pure-black idle pill + TrueDepth lens glint; expands when mirroring
    let island_w = (if is_mirroring || island_expanded { 156.0_f32 } else { 112.0_f32 })
        .min(rect.width() - 136.0)
        .max(104.0);
    let island_rect = Rect::from_center_size(rect.center(), Vec2::new(island_w, 26.0));
    let iresp = ui.interact(
        island_rect,
        egui::Id::new("ios26_dynamic_island_pill"),
        Sense::click(),
    );
    if iresp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    painter.rect_filled(
        island_rect,
        CornerRadius::same(13),
        Color32::from_rgb(6, 6, 8),
    );
    if is_mirroring || island_expanded || iresp.hovered() {
        painter.rect_stroke(
            island_rect,
            CornerRadius::same(13),
            Stroke::new(
                0.8_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, if is_mirroring { 64 } else { 36 }),
            ),
            StrokeKind::Inside,
        );
    }

    if is_mirroring || island_expanded {
        let dot_col = if is_mirroring {
            Color32::from_rgb(0x30, 0xD1, 0x58)
        } else {
            Color32::from_rgb(0x38, 0xBD, 0xF8)
        };
        painter.circle_filled(
            Pos2::new(island_rect.left() + 13.0, island_rect.center().y),
            3.5,
            dot_col,
        );
        let island_txt = if is_mirroring {
            if let Some(fps) = live_fps {
                format!("{} · {}fps", t(lang, "投屏中", "Live"), fps)
            } else {
                t(lang, "投屏中 Live", "Mirroring").to_string()
            }
        } else {
            t(lang, "快捷控制", "Quick Controls").to_string()
        };
        painter.text(
            Pos2::new(island_rect.left() + 23.0, island_rect.center().y),
            Align2::LEFT_CENTER,
            island_txt,
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    } else {
        // Subtle TrueDepth lens glint on the right side of the idle black pill
        let lens_c = Pos2::new(island_rect.right() - 15.0, island_rect.center().y);
        painter.circle_filled(lens_c, 4.5, Color32::from_rgb(16, 20, 36));
        painter.circle_filled(lens_c - Vec2::new(1.0, 1.0), 1.6, Color32::from_rgba_unmultiplied(96, 145, 235, 90));
    }
    if iresp.clicked() {
        *island_toggle = !*island_toggle;
    }

    // Right side: Wi-Fi/USB + Battery pill (tap right status area to open Control Center)
    let right_anchor = rect.right() - 4.0;
    if let Some(pct) = battery {
        let bat_rect = Rect::from_center_size(
            Pos2::new(right_anchor - 14.0, rect.center().y),
            Vec2::new(28.0, 13.5),
        );
        draw_ios_battery_pill(painter, bat_rect, pct);
        let cc_hit = ui.interact(
            bat_rect.expand(6.0),
            egui::Id::new("home_sb_cc_trigger"),
            Sense::click(),
        );
        if cc_hit.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if cc_hit.clicked() {
            *act_open_cc = true;
        }
    }

    let conn_x = if battery.is_some() {
        right_anchor - 39.0
    } else {
        right_anchor - 12.0
    };
    draw_icon(
        painter,
        Rect::from_center_size(Pos2::new(conn_x, rect.center().y), Vec2::splat(13.0)),
        if is_wifi { Icon::Wifi } else { Icon::Usb },
        Color32::from_rgba_unmultiplied(255, 255, 255, 225),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_live_preview_widget(
    app: &ScrcpyDeskApp,
    ui: &mut Ui,
    screen: Rect,
    rect: Rect,
    serial_opt: Option<&str>,
    dev_name: &str,
    is_mirroring: bool,
    live_fps: Option<u32>,
    vd_count: usize,
    is_dark: bool,
    reduce_tx: bool,
    lang: crate::i18n::Language,
    act_toggle_mirror: &mut bool,
    act_open_vd_hub: &mut bool,
) {
    let rad = 24.0;
    let resp = ui.interact(
        rect,
        egui::Id::new("ios26_live_preview_widget"),
        Sense::click(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    draw_glass_surface(
        ui.painter(),
        screen,
        rect,
        rad,
        &app.liquid_glass,
        is_dark,
        reduce_tx,
        GlassStyle::CardStrong,
    );

    // Draw actual live phone screenshot texture inside the rounded widget if available!
    if let Some(tex) = serial_opt.and_then(|s| app.preview_textures.get(s)) {
        let ts = tex.size_vec2();
        if ts.x > 1.0 && ts.y > 1.0 {
            let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
            let uv_w = (rect.width() / (ts.x * scale)).clamp(0.0, 1.0);
            let uv_h = (rect.height() / (ts.y * scale)).clamp(0.0, 1.0);
            let uv = Rect::from_min_max(
                Pos2::new((1.0 - uv_w) * 0.5, (1.0 - uv_h) * 0.5),
                Pos2::new(1.0 - (1.0 - uv_w) * 0.5, 1.0 - (1.0 - uv_h) * 0.5),
            );
            draw_rounded_textured_rect(ui.painter(), rect.shrink(1.0), rad - 1.0, tex.id(), uv, Color32::WHITE);
            // Bottom legibility gradient scrim
            let scrim = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.bottom() - 62.0),
                Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
            );
            ui.painter().rect_filled(
                scrim,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: (rad - 1.0) as u8,
                    se: (rad - 1.0) as u8,
                },
                Color32::from_rgba_unmultiplied(6, 10, 22, 165),
            );
        }
    }

    // Top-left live dot + top-right accurate status badge (NEVER contradictory!)
    let dot_col = if is_mirroring {
        Color32::from_rgb(0x30, 0xD1, 0x58)
    } else {
        Color32::from_rgb(0x38, 0xBD, 0xF8)
    };
    ui.painter().circle_filled(
        Pos2::new(rect.left() + 15.0, rect.top() + 17.0),
        4.5,
        dot_col,
    );

    let badge_txt = if is_mirroring {
        if let Some(fps) = live_fps {
            format!("{fps} FPS")
        } else {
            t(lang, "投屏中", "Live").to_string()
        }
    } else if vd_count > 0 {
        format!("{} {}", vd_count, t(lang, "虚拟屏", "VD"))
    } else {
        t(lang, "已连接", "Ready").to_string()
    };
    let badge_w = badge_txt.chars().count() as f32 * 8.0 + 16.0;
    let badge_r = Rect::from_min_size(
        Pos2::new(rect.right() - badge_w - 10.0, rect.top() + 9.0),
        Vec2::new(badge_w, 20.0),
    );
    ui.painter().rect_filled(
        badge_r,
        CornerRadius::same(10),
        if is_mirroring {
            Color32::from_rgba_unmultiplied(48, 209, 88, 210)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 128)
        },
    );
    ui.painter().text(
        badge_r.center(),
        Align2::CENTER_CENTER,
        badge_txt,
        FontId::proportional(10.0),
        Color32::WHITE,
    );

    // Bottom title & hint
    ui.painter().text(
        Pos2::new(rect.left() + 12.0, rect.bottom() - 32.0),
        Align2::LEFT_CENTER,
        truncate_chars(dev_name, 14),
        FontId::proportional(13.0),
        Color32::WHITE,
    );
    let sub = if is_mirroring {
        t(lang, "运行中 · 点击停止", "Active · Tap to stop")
    } else if vd_count > 0 {
        t(lang, "虚拟屏运行中 · 查看", "Virtual apps · View")
    } else {
        t(lang, "点击开启实时投屏", "Tap to start mirror")
    };
    ui.painter().text(
        Pos2::new(rect.left() + 12.0, rect.bottom() - 15.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(10.5),
        Color32::from_rgba_unmultiplied(255, 255, 255, 205),
    );

    if resp.clicked() {
        if vd_count > 0 && !is_mirroring {
            *act_open_vd_hub = true;
        } else {
            *act_toggle_mirror = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_home_tile(
    ui: &mut Ui,
    cell: Rect,
    icon_sz: f32,
    label: &str,
    top_col: Color32,
    bot_col: Color32,
    icon: Icon,
    glyph_col: Color32,
    badge: Option<String>,
    badge_bg: Color32,
    id_salt: &str,
) -> bool {
    let resp = ui.interact(cell, egui::Id::new(id_salt), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let scale = if resp.is_pointer_button_down_on() {
        0.91
    } else if resp.hovered() {
        1.03
    } else {
        1.0
    };
    let icon_r = Rect::from_center_size(
        Pos2::new(cell.center().x, cell.top() + icon_sz * 0.5),
        Vec2::splat(icon_sz * scale),
    );
    draw_ios_squircle_icon(ui.painter(), icon_r, top_col, bot_col, icon, glyph_col);

    if let Some(b) = badge {
        let br = Rect::from_center_size(
            Pos2::new(icon_r.right() - 2.0, icon_r.top() + 2.0),
            Vec2::splat(18.0),
        );
        ui.painter().circle_filled(br.center(), 9.0, badge_bg);
        ui.painter().text(
            br.center(),
            Align2::CENTER_CENTER,
            b,
            FontId::proportional(10.0),
            Color32::WHITE,
        );
    }

    let lbl_pos = Pos2::new(cell.center().x, cell.top() + icon_sz + 11.0);
    ui.painter().text(
        lbl_pos + Vec2::new(0.0, 1.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    );
    ui.painter().text(
        lbl_pos,
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        Color32::WHITE,
    );
    resp.clicked()
}

fn draw_monogram_squircle(painter: &egui::Painter, rect: Rect, name: &str, pkg: &str) {
    let mut hash: u32 = 2166136261;
    for b in pkg.bytes() {
        hash = (hash ^ b as u32).wrapping_mul(16777619);
    }
    let palettes = [
        (Color32::from_rgb(0x3B, 0x82, 0xF6), Color32::from_rgb(0x1D, 0x4E, 0xD8)),
        (Color32::from_rgb(0x34, 0xC7, 0x59), Color32::from_rgb(0x15, 0x80, 0x3D)),
        (Color32::from_rgb(0xF9, 0x73, 0x16), Color32::from_rgb(0xC2, 0x41, 0x0C)),
        (Color32::from_rgb(0xA8, 0x55, 0xF7), Color32::from_rgb(0x6D, 0x28, 0xD9)),
        (Color32::from_rgb(0xEC, 0x48, 0x99), Color32::from_rgb(0xBE, 0x18, 0x5D)),
        (Color32::from_rgb(0x06, 0xB6, 0xD4), Color32::from_rgb(0x0E, 0x74, 0x90)),
    ];
    let (c0, c1) = palettes[(hash as usize) % palettes.len()];
    let rad = rect.width() * 0.24;
    let cr = CornerRadius::same(rad.round() as u8);
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 3.0)),
        cr,
        Color32::from_rgba_unmultiplied(0, 0, 0, 48),
    );
    draw_gradient_squircle(painter, rect, c0, c1, rad);
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(0.55_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 52)),
        StrokeKind::Inside,
    );
    let ch = name.chars().next().unwrap_or('A').to_uppercase().to_string();
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        ch,
        FontId::proportional(rect.width() * 0.42),
        Color32::WHITE,
    );
}

/// iOS 26 Control Center Frosted Overlay (hardware keys, wallpaper picker, dark mode, audio, lock screen).
fn render_control_center(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let anim = app.control_center_anim.clamp(0.0, 1.0);
    if !app.control_center_open && anim <= 0.005 {
        return;
    }

    let screen = ctx.screen_rect();
    let lang = app.config.language;
    let serial_opt = app.selected_serial.clone();

    if app.control_center_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.control_center_open = false;
    }

    let mut close_cc = false;
    let mut lock_now = false;
    let mut key_action: Option<(KeyAction, &'static str)> = None;
    let mut toggle_audio = false;
    let mut toggle_mirror = false;
    let mut toggle_dark = false;
    let mut pick_wp: Option<&'static str> = None;

    egui::Area::new(egui::Id::new("ios26_control_center_overlay"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(anim);
            let (_, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(8, 10, 18, (anim * 188.0).round() as u8),
            );
            if bg_resp.clicked() {
                close_cc = true;
            }

            let y_off = (1.0 - anim) * -28.0;
            let panel = Rect::from_min_max(
                Pos2::new(screen.left() + 14.0, screen.top() + 18.0 + y_off),
                Pos2::new(screen.right() - 14.0, (screen.top() + 530.0 + y_off).min(screen.bottom() - 16.0)),
            );
            draw_glass_surface(
                ui.painter(),
                screen,
                panel,
                28.0,
                &app.liquid_glass,
                true,
                app.config.reduce_transparency,
                GlassStyle::ControlTile,
            );

            let inner = panel.shrink2(Vec2::new(16.0, 14.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(lang, "控制中心", "Control Center"))
                            .size(16.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if glass_chip_btn(
                            ui,
                            t(lang, "完成", "Done"),
                            None,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 40),
                            Color32::WHITE,
                        ) {
                            close_cc = true;
                        }
                    });
                });
                ui.add_space(12.0);

                // Row 1: Quick Toggles (Mirror, Audio, Dark Mode, Lock Screen)
                let is_mirroring = serial_opt
                    .as_deref()
                    .is_some_and(|s| app.is_device_mirroring(s));
                let audio_on = app.config.mirror.enable_audio;
                let dark_on = p.is_dark;

                let tile_w = (ui.available_width() - 10.0) * 0.5;
                ui.horizontal(|ui| {
                    if cc_toggle_tile(
                        ui,
                        Vec2::new(tile_w, 58.0),
                        Icon::Monitor,
                        t(lang, "屏幕投屏", "Mirroring"),
                        if is_mirroring { t(lang, "运行中", "Active") } else { t(lang, "未开启", "Off") },
                        is_mirroring,
                        Color32::from_rgb(0x0A, 0x84, 0xFF),
                    ) {
                        toggle_mirror = true;
                    }
                    ui.add_space(10.0);
                    if cc_toggle_tile(
                        ui,
                        Vec2::new(tile_w, 58.0),
                        Icon::AndroidVolume,
                        t(lang, "音频转发", "Audio"),
                        if audio_on { t(lang, "已开启", "On") } else { t(lang, "已静音", "Muted") },
                        audio_on,
                        Color32::from_rgb(0x30, 0xD1, 0x58),
                    ) {
                        toggle_audio = true;
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if cc_toggle_tile(
                        ui,
                        Vec2::new(tile_w, 58.0),
                        if dark_on { Icon::Moon } else { Icon::Sun },
                        t(lang, "深色模式", "Dark Mode"),
                        if dark_on { t(lang, "深色", "Dark") } else { t(lang, "浅色", "Light") },
                        dark_on,
                        Color32::from_rgb(0x5E, 0x5C, 0xE6),
                    ) {
                        toggle_dark = true;
                    }
                    ui.add_space(10.0);
                    if cc_toggle_tile(
                        ui,
                        Vec2::new(tile_w, 58.0),
                        Icon::Lock,
                        t(lang, "锁定切换", "Lock"),
                        t(lang, "返回锁屏", "Switch Dev"),
                        false,
                        Color32::from_rgb(0xFF, 0x9F, 0x0A),
                    ) {
                        lock_now = true;
                    }
                });

                ui.add_space(14.0);
                ui.label(
                    RichText::new(t(lang, "Liquid Glass 壁纸", "Liquid Glass Wallpaper"))
                        .size(12.0)
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 185)),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let w_each = (ui.available_width() - 24.0) / 4.0;
                    for wp in WALLPAPERS {
                        let active = app.config.wallpaper == wp.id;
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(w_each, 44.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().rect_filled(r, CornerRadius::same(12), wp.preview_mid);
                        ui.painter().rect_filled(
                            Rect::from_min_max(r.min, Pos2::new(r.right(), r.center().y)),
                            CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 },
                            wp.preview_top,
                        );
                        ui.painter().rect_stroke(
                            r,
                            CornerRadius::same(12),
                            Stroke::new(
                                if active { 2.0 } else { 0.8_f32 },
                                if active {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 70)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            if lang.is_en() { wp.name_en } else { wp.name_zh },
                            FontId::proportional(10.5),
                            Color32::WHITE,
                        );
                        if resp.clicked() {
                            pick_wp = Some(wp.id);
                        }
                        ui.add_space(8.0);
                    }
                });

                ui.add_space(14.0);
                ui.label(
                    RichText::new(t(lang, "手机快捷按键", "Phone Quick Keys"))
                        .size(12.0)
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 185)),
                );
                ui.add_space(6.0);

                let keys: &[(Icon, &str, KeyAction)] = &[
                    (Icon::Back, t(lang, "返回", "Back"), KeyAction::Back),
                    (Icon::Home, t(lang, "主页", "Home"), KeyAction::Home),
                    (Icon::Recents, t(lang, "多任务", "Recents"), KeyAction::Recents),
                    (Icon::Power, t(lang, "电源", "Power"), KeyAction::Power),
                    (Icon::VolUp, t(lang, "音量+", "Vol+"), KeyAction::VolumeUp),
                    (Icon::VolDown, t(lang, "音量-", "Vol-"), KeyAction::VolumeDown),
                    (Icon::Rotate, t(lang, "旋转", "Rotate"), KeyAction::Rotate),
                    (Icon::Moon, t(lang, "息屏", "Sleep"), KeyAction::Sleep),
                ];
                let kw = (ui.available_width() - 24.0) / 4.0;
                for row in keys.chunks(4) {
                    ui.horizontal(|ui| {
                        for (ic, lbl, act) in row {
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(kw, 50.0), Sense::click());
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            ui.painter().rect(
                                r,
                                CornerRadius::same(14),
                                Color32::from_rgba_unmultiplied(
                                    255,
                                    255,
                                    255,
                                    if resp.hovered() { 48 } else { 26 },
                                ),
                                Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
                                StrokeKind::Inside,
                            );
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(r.center().x, r.center().y - 7.0),
                                    Vec2::splat(16.0),
                                ),
                                *ic,
                                Color32::WHITE,
                            );
                            ui.painter().text(
                                Pos2::new(r.center().x, r.bottom() - 10.0),
                                Align2::CENTER_CENTER,
                                *lbl,
                                FontId::proportional(10.0),
                                Color32::WHITE,
                            );
                            if resp.clicked() {
                                key_action = Some((*act, *lbl));
                            }
                            ui.add_space(8.0);
                        }
                    });
                    ui.add_space(8.0);
                }
            });
        });

    if close_cc {
        app.control_center_open = false;
    }
    if lock_now {
        app.lock_screen();
    }
    if toggle_dark {
        app.config.theme = if app.config.theme == ThemeMode::Dark {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        let _ = app.config.save();
    }
    if toggle_audio {
        app.config.mirror.enable_audio = !app.config.mirror.enable_audio;
        let _ = app.config.save();
    }
    if let Some(wp) = pick_wp {
        app.config.wallpaper = wp.to_string();
        let _ = app.config.save();
    }
    if toggle_mirror {
        if let Some(serial) = &serial_opt {
            if app.is_device_mirroring(serial) {
                app.stop_mirror(serial);
            } else {
                app.start_session(serial, LaunchMode::Physical, false);
            }
        }
    }
    if let Some((act, lbl)) = key_action {
        if let Some(serial) = &serial_opt {
            app.send_key_action(serial, act, lbl);
        }
    }
}

fn cc_toggle_tile(
    ui: &mut Ui,
    size: Vec2,
    icon: Icon,
    title: &str,
    sub: &str,
    active: bool,
    active_col: Color32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if active {
        Color32::from_rgba_unmultiplied(255, 255, 255, 232)
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 42)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 26)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(18),
        bg,
        Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 48)),
        StrokeKind::Inside,
    );
    let ic_c = Pos2::new(rect.left() + 26.0, rect.center().y);
    ui.painter().circle_filled(
        ic_c,
        16.0,
        if active {
            active_col
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 36)
        },
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(ic_c, Vec2::splat(16.0)),
        icon,
        Color32::WHITE,
    );
    let txt_primary = if active {
        Color32::from_rgb(18, 20, 26)
    } else {
        Color32::WHITE
    };
    let txt_sub = if active {
        Color32::from_rgb(90, 94, 108)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 175)
    };
    ui.painter().text(
        Pos2::new(rect.left() + 50.0, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.0),
        txt_primary,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 50.0, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(10.5),
        txt_sub,
    );
    resp.clicked()
}

/// Spotlight Instant Search Overlay (searches installed Android apps & quick system tools).
fn render_spotlight(app: &mut ScrcpyDeskApp, ctx: &egui::Context, _p: &Palette) {
    if !app.spotlight_open {
        return;
    }
    let screen = ctx.screen_rect();
    let lang = app.config.language;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.spotlight_open = false;
        return;
    }

    let mut close_spot = false;
    let mut launch_app: Option<AndroidAppInfo> = None;
    let mut open_settings_sub: Option<usize> = None;
    let mut open_files = false;

    egui::Area::new(egui::Id::new("ios26_spotlight_overlay"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (_, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(8, 10, 18, 185),
            );
            if bg_resp.clicked() {
                close_spot = true;
            }

            let box_rect = Rect::from_min_max(
                Pos2::new(screen.left() + 16.0, screen.top() + 34.0),
                Pos2::new(screen.right() - 16.0, (screen.bottom() - 28.0).min(screen.top() + 520.0)),
            );
            draw_glass_surface(
                ui.painter(),
                screen,
                box_rect,
                24.0,
                &app.liquid_glass,
                true,
                app.config.reduce_transparency,
                GlassStyle::ControlTile,
            );

            let inner = box_rect.shrink2(Vec2::new(14.0, 12.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal(|ui| {
                    let edit_w = (ui.available_width() - 60.0).max(120.0);
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 28))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(edit_w);
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut app.spotlight_query)
                                    .hint_text(
                                        RichText::new(t(lang, "搜索手机应用或设置…", "Search apps or settings…"))
                                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
                                    )
                                    .text_color(Color32::WHITE)
                                    .frame(false),
                            );
                            if app.spotlight_focus_req {
                                te.request_focus();
                                app.spotlight_focus_req = false;
                            }
                        });
                    if glass_chip_btn(
                        ui,
                        t(lang, "取消", "Cancel"),
                        None,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                        Color32::WHITE,
                    ) {
                        close_spot = true;
                    }
                });

                ui.add_space(10.0);
                let q = app.spotlight_query.trim().to_lowercase();
                let apps_list: Vec<AndroidAppInfo> = app
                    .selected_serial
                    .as_deref()
                    .and_then(|s| app.device_apps.get(s))
                    .cloned()
                    .unwrap_or_default();

                egui::ScrollArea::vertical()
                    .id_salt("spotlight_results_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        // Quick Settings & Files shortcuts
                        let quick = [
                            (t(lang, "文件管理器", "Files"), 99usize),
                            (t(lang, "设置 · 画质与弱网缓冲", "Settings · Quality & Buffer"), 2),
                            (t(lang, "设置 · 虚拟显示器", "Settings · Virtual Display"), 1),
                            (t(lang, "设置 · 外观与壁纸", "Settings · Appearance & Wallpaper"), 0),
                        ];
                        for (lbl, target) in quick {
                            if !q.is_empty() && !lbl.to_lowercase().contains(&q) {
                                continue;
                            }
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 38.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(12),
                                Color32::from_rgba_unmultiplied(
                                    255,
                                    255,
                                    255,
                                    if resp.hovered() { 42 } else { 20 },
                                ),
                            );
                            ui.painter().text(
                                Pos2::new(r.left() + 14.0, r.center().y),
                                Align2::LEFT_CENTER,
                                lbl,
                                FontId::proportional(13.0),
                                Color32::WHITE,
                            );
                            if resp.clicked() {
                                if target == 99 {
                                    open_files = true;
                                } else {
                                    open_settings_sub = Some(target);
                                }
                                close_spot = true;
                            }
                        }

                        // Matching Android apps
                        for a in apps_list.iter().filter(|a| {
                            q.is_empty()
                                || a.name.to_lowercase().contains(&q)
                                || a.package.to_lowercase().contains(&q)
                        }).take(24) {
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 44.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(12),
                                Color32::from_rgba_unmultiplied(
                                    255,
                                    255,
                                    255,
                                    if resp.hovered() { 42 } else { 18 },
                                ),
                            );
                            let ir = Rect::from_center_size(
                                Pos2::new(r.left() + 22.0, r.center().y),
                                Vec2::splat(28.0),
                            );
                            if let Some(tex) = app.app_icons.get(&a.package) {
                                draw_rounded_textured_rect(
                                    ui.painter(),
                                    ir,
                                    7.0,
                                    tex.id(),
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                draw_monogram_squircle(ui.painter(), ir, &a.name, &a.package);
                            }
                            ui.painter().text(
                                Pos2::new(r.left() + 44.0, r.center().y - 7.0),
                                Align2::LEFT_CENTER,
                                &a.name,
                                FontId::proportional(13.0),
                                Color32::WHITE,
                            );
                            ui.painter().text(
                                Pos2::new(r.left() + 44.0, r.center().y + 9.0),
                                Align2::LEFT_CENTER,
                                &a.package,
                                FontId::proportional(10.0),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 150),
                            );
                            if resp.clicked() {
                                launch_app = Some(a.clone());
                                close_spot = true;
                            }
                        }
                    });
            });
        });

    if close_spot {
        app.spotlight_open = false;
    }
    if open_files {
        app.switch_tab(ActiveTab::Files);
    }
    if let Some(sub) = open_settings_sub {
        app.open_settings_subpage(sub, false);
    }
    if let Some(a) = launch_app {
        if let Some(serial) = app.selected_serial.clone() {
            app.start_app_session(
                &serial,
                LaunchMode::VirtualDisplay,
                Some((&a.package, &a.name)),
                false,
            );
        }
    }
}

/// iOS 26 Virtual Display Hub App (adaptive multi-tile stage for active VD windows + launch new desktop).
fn render_vd_hub(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if !app.vd_hub_open {
        return;
    }
    let screen = ctx.screen_rect();
    let lang = app.config.language;
    let serial_opt = app.selected_serial.clone();

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.vd_hub_open = false;
        return;
    }

    let mut close_hub = false;
    let mut launch_vd_desktop = false;
    let mut stop_key: Option<String> = None;
    let mut stop_all_vd = false;
    let mut open_vd_settings = false;

    egui::Area::new(egui::Id::new("ios26_vd_hub_app"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.canvas)
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_min_size(screen.size() - Vec2::new(32.0, 28.0));
                    ui.set_max_size(screen.size() - Vec2::new(32.0, 28.0));

                    // iOS Navigation Header
                    ui.horizontal(|ui| {
                        if studio_button(
                            ui,
                            p,
                            t(lang, "返回", "Back"),
                            Some(Icon::Back),
                            ButtonVariant::Subtle,
                            true,
                        )
                        .clicked()
                        {
                            close_hub = true;
                        }
                        ui.label(
                            RichText::new(t(lang, "虚拟显示器", "Virtual Display"))
                                .size(17.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if studio_button(
                                ui,
                                p,
                                t(lang, "参数", "Config"),
                                Some(Icon::Sliders),
                                ButtonVariant::Secondary,
                                true,
                            )
                            .clicked()
                            {
                                open_vd_settings = true;
                                close_hub = true;
                            }
                        });
                    });

                    ui.add_space(12.0);

                    let vd_sessions: Vec<(String, String, Option<String>)> = serial_opt
                        .as_deref()
                        .map(|s| {
                            app.scrcpy
                                .active_sessions_for(s)
                                .into_iter()
                                .filter(|(_, _, m, _)| *m == LaunchMode::VirtualDisplay)
                                .map(|(k, lbl, _, pkg)| (k, lbl, pkg))
                                .collect()
                        })
                        .unwrap_or_default();

                    let res_badge = format!(
                        "{}×{} · {} DPI",
                        app.config.virtual_display.default_width,
                        app.config.virtual_display.default_height,
                        app.config.virtual_display.default_dpi
                    );

                    // Top Action Bar
                    Frame::new()
                        .fill(p.surface)
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(t(lang, "当前虚拟屏规格", "Display Spec"))
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                    ui.label(
                                        RichText::new(&res_badge)
                                            .size(14.0)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if studio_button(
                                            ui,
                                            p,
                                            t(lang, "新建虚拟桌面", "New Desktop"),
                                            Some(Icon::Plus),
                                            ButtonVariant::Primary,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            launch_vd_desktop = true;
                                        }
                                    },
                                );
                            });
                        });

                    ui.add_space(12.0);

                    if vd_sessions.is_empty() {
                        Frame::new()
                            .fill(p.surface)
                            .corner_radius(CornerRadius::same(18))
                            .inner_margin(Margin::same(24))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical_centered(|ui| {
                                    let r = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover()).0;
                                    draw_ios_squircle_icon(
                                        ui.painter(),
                                        r,
                                        Color32::from_rgb(0xB1, 0x6C, 0xFF),
                                        Color32::from_rgb(0x6D, 0x3A, 0xF5),
                                        Icon::ExpandMode,
                                        Color32::WHITE,
                                    );
                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new(t(lang, "暂无运行中的虚拟屏窗口", "No Active Virtual Displays"))
                                            .size(14.5)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(t(
                                            lang,
                                            "可在主屏直接点击任意手机应用图标，或点击上方新建完整虚拟桌面",
                                            "Tap any Android app on Home Screen or launch a blank virtual desktop above",
                                        ))
                                        .size(12.0)
                                        .color(p.text_muted),
                                    );
                                });
                            });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} ({})",
                                    t(lang, "运行中的虚拟屏", "Active Windows"),
                                    vd_sessions.len()
                                ))
                                .size(13.0)
                                .strong()
                                .color(p.text_secondary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if studio_button(
                                    ui,
                                    p,
                                    t(lang, "全部关闭", "Close All"),
                                    Some(Icon::Stop),
                                    ButtonVariant::Danger,
                                    true,
                                )
                                .clicked()
                                {
                                    stop_all_vd = true;
                                }
                            });
                        });
                        ui.add_space(8.0);

                        let cols = if vd_sessions.len() == 1 { 1 } else { 2 };
                        let gap = 10.0;
                        let card_w = ((ui.available_width() - gap * (cols - 1) as f32) / cols as f32).max(120.0);
                        let card_h = if cols == 1 { 170.0 } else { 148.0 };

                        egui::ScrollArea::vertical()
                            .id_salt("vd_hub_tiles_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for row in vd_sessions.chunks(cols) {
                                    ui.horizontal(|ui| {
                                        for (key, lbl, pkg) in row {
                                            Frame::new()
                                                .fill(p.surface)
                                                .stroke(Stroke::new(0.8_f32, p.border))
                                                .corner_radius(CornerRadius::same(18))
                                                .inner_margin(Margin::same(12))
                                                .show(ui, |ui| {
                                                    ui.set_min_size(Vec2::new(card_w - 24.0, card_h - 24.0));
                                                    ui.set_max_size(Vec2::new(card_w - 24.0, card_h - 24.0));
                                                    ui.vertical_centered(|ui| {
                                                        let ir = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover()).0;
                                                        if let Some(tex) = pkg.as_deref().and_then(|pk| app.app_icons.get(pk)) {
                                                            draw_rounded_textured_rect(
                                                                ui.painter(),
                                                                ir,
                                                                12.0,
                                                                tex.id(),
                                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                                Color32::WHITE,
                                                            );
                                                        } else {
                                                            draw_ios_squircle_icon(
                                                                ui.painter(),
                                                                ir,
                                                                Color32::from_rgb(0xB1, 0x6C, 0xFF),
                                                                Color32::from_rgb(0x6D, 0x3A, 0xF5),
                                                                Icon::ExpandMode,
                                                                Color32::WHITE,
                                                            );
                                                        }
                                                        ui.add_space(6.0);
                                                        ui.label(
                                                            RichText::new(truncate_chars(lbl, 14))
                                                                .size(13.0)
                                                                .strong()
                                                                .color(p.text_primary),
                                                        );
                                                        ui.label(
                                                            RichText::new(&res_badge)
                                                                .size(10.5)
                                                                .color(p.text_muted),
                                                        );
                                                        ui.add_space(8.0);
                                                        if studio_button(
                                                            ui,
                                                            p,
                                                            t(lang, "关闭窗口", "Close"),
                                                            Some(Icon::Close),
                                                            ButtonVariant::Danger,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            stop_key = Some(key.clone());
                                                        }
                                                    });
                                                });
                                            ui.add_space(gap);
                                        }
                                    });
                                    ui.add_space(gap);
                                }
                            });
                    }
                });
        });

    if close_hub {
        app.vd_hub_open = false;
    }
    if open_vd_settings {
        app.open_settings_subpage(1, false);
    }
    if launch_vd_desktop {
        if let Some(serial) = &serial_opt {
            app.start_session(serial, LaunchMode::VirtualDisplay, false);
        }
    }
    if let Some(key) = stop_key {
        app.stop_session_by_key(&key);
    }
    if stop_all_vd {
        if let Some(serial) = &serial_opt {
            let keys: Vec<String> = app
                .scrcpy
                .active_sessions_for(serial)
                .into_iter()
                .filter(|(_, _, m, _)| *m == LaunchMode::VirtualDisplay)
                .map(|(k, _, _, _)| k)
                .collect();
            for k in keys {
                app.stop_session_by_key(&k);
            }
        }
    }
}

/// iOS 26 Camera Streaming App sheet (visual camera emblem + lens/resolution/FPS parameters + start/stop).
fn render_camera_app(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if !app.camera_app_open {
        return;
    }
    let screen = ctx.screen_rect();
    let lang = app.config.language;
    let serial_opt = app.selected_serial.clone();

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.camera_app_open = false;
        return;
    }

    let mut close_cam = false;
    let mut toggle_cam_stream = false;
    let mut cfg_changed = false;

    let cam_running = serial_opt.as_deref().is_some_and(|s| {
        app.scrcpy
            .active_sessions_for(s)
            .iter()
            .any(|(_, _, m, _)| *m == LaunchMode::Camera)
    });

    egui::Area::new(egui::Id::new("ios26_camera_app"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.canvas)
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_min_size(screen.size() - Vec2::new(32.0, 28.0));
                    ui.set_max_size(screen.size() - Vec2::new(32.0, 28.0));

                    ui.horizontal(|ui| {
                        if studio_button(
                            ui,
                            p,
                            t(lang, "返回", "Back"),
                            Some(Icon::Back),
                            ButtonVariant::Subtle,
                            true,
                        )
                        .clicked()
                        {
                            close_cam = true;
                        }
                        ui.label(
                            RichText::new(t(lang, "手机摄像头", "Phone Camera"))
                                .size(17.0)
                                .strong()
                                .color(p.text_primary),
                        );
                    });

                    ui.add_space(12.0);

                    // Visual Camera Hero Card
                    Frame::new()
                        .fill(p.surface)
                        .corner_radius(CornerRadius::same(20))
                        .inner_margin(Margin::same(18))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical_centered(|ui| {
                                let lens_r = ui.allocate_exact_size(Vec2::splat(78.0), Sense::hover()).0;
                                ui.painter().circle_filled(
                                    lens_r.center(),
                                    38.0,
                                    Color32::from_rgb(0x1C, 0x1E, 0x26),
                                );
                                ui.painter().circle_stroke(
                                    lens_r.center(),
                                    36.0,
                                    Stroke::new(2.5_f32, p.accent),
                                );
                                ui.painter().circle_filled(
                                    lens_r.center(),
                                    24.0,
                                    Color32::from_rgb(0x0F, 0x17, 0x2A),
                                );
                                draw_icon(
                                    ui.painter(),
                                    Rect::from_center_size(lens_r.center(), Vec2::splat(26.0)),
                                    Icon::Camera,
                                    Color32::WHITE,
                                );
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {} · {} FPS",
                                        app.config.camera.facing_label_i18n(lang),
                                        app.config.camera.size,
                                        app.config.camera.fps
                                    ))
                                    .size(14.0)
                                    .strong()
                                    .color(p.text_primary),
                                );
                                ui.add_space(10.0);
                                if studio_button(
                                    ui,
                                    p,
                                    if cam_running {
                                        t(lang, "停止摄像头画面", "Stop Camera")
                                    } else {
                                        t(lang, "开启摄像头投屏", "Start Camera Stream")
                                    },
                                    Some(if cam_running { Icon::Stop } else { Icon::Play }),
                                    if cam_running {
                                        ButtonVariant::Danger
                                    } else {
                                        ButtonVariant::Primary
                                    },
                                    false,
                                )
                                .clicked()
                                {
                                    toggle_cam_stream = true;
                                }
                            });
                        });

                    ui.add_space(12.0);

                    // iOS Grouped Parameters Card
                    Frame::new()
                        .fill(p.surface)
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t(lang, "镜头方向", "Lens")).size(13.5).color(p.text_primary));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    for (f, lbl) in [
                                        ("front", t(lang, "前置", "Front")),
                                        ("back", t(lang, "后置", "Back")),
                                    ] {
                                        let active = app.config.camera.facing == f;
                                        if studio_button(
                                            ui,
                                            p,
                                            lbl,
                                            None,
                                            if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                            true,
                                        )
                                        .clicked()
                                        {
                                            app.config.camera.facing = f.to_string();
                                            cfg_changed = true;
                                        }
                                    }
                                });
                            });
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t(lang, "分辨率", "Resolution")).size(13.5).color(p.text_primary));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    for res in ["1920x1080", "1280x720"] {
                                        let active = app.config.camera.size == res;
                                        if studio_button(
                                            ui,
                                            p,
                                            res,
                                            None,
                                            if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                            true,
                                        )
                                        .clicked()
                                        {
                                            app.config.camera.size = res.to_string();
                                            cfg_changed = true;
                                        }
                                    }
                                });
                            });
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t(lang, "目标帧率", "FPS")).size(13.5).color(p.text_primary));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    for fps in [60u32, 30u32] {
                                        let active = app.config.camera.fps == fps;
                                        if studio_button(
                                            ui,
                                            p,
                                            &format!("{fps}"),
                                            None,
                                            if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                            true,
                                        )
                                        .clicked()
                                        {
                                            app.config.camera.fps = fps;
                                            cfg_changed = true;
                                        }
                                    }
                                });
                            });
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t(lang, "开启麦克风拾音", "Enable Mic")).size(13.5).color(p.text_primary));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if studio_toggle(ui, p, &mut app.config.camera.enable_mic).changed() {
                                        cfg_changed = true;
                                    }
                                });
                            });
                        });
                });
        });

    if cfg_changed {
        let _ = app.config.save();
    }
    if close_cam {
        app.camera_app_open = false;
    }
    if toggle_cam_stream {
        if let Some(serial) = &serial_opt {
            if cam_running {
                let key = crate::scrcpy::ScrcpyManager::compute_session_key(
                    serial,
                    LaunchMode::Camera,
                    None,
                );
                app.stop_session_by_key(&key);
            } else {
                app.start_session(serial, LaunchMode::Camera, false);
            }
        }
    }
}
