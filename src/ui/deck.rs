use std::time::Instant;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2,
};

use crate::adb::DeviceState;
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::config::LaunchMode;
use crate::i18n::t;
use crate::scrcpy::AndroidAppInfo;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, ButtonVariant};

pub fn render_immersive_deck(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let screen = ctx.screen_rect();
    let anim = app.app_drawer_anim.clamp(0.0, 1.0);

    let collapsed_h = 240.0_f32;
    let expanded_h = (screen.height() - 74.0).max(420.0);
    let sheet_h = collapsed_h + (expanded_h - collapsed_h) * anim;

    let sheet_rect = Rect::from_min_max(
        Pos2::new(screen.left() + 10.0, screen.bottom() - 10.0 - sheet_h),
        Pos2::new(screen.right() - 10.0, screen.bottom() - 10.0),
    );

    egui::Area::new(egui::Id::new("immersive_bottom_sheet_v7"))
        .order(Order::Middle)
        .fixed_pos(sheet_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            Frame::new()
                .fill(p.canvas)
                .stroke(Stroke::new(1.0_f32, p.border_strong))
                .corner_radius(CornerRadius::same(24))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_min_size(sheet_rect.size() - Vec2::new(32.0, 20.0));
                    ui.set_max_size(sheet_rect.size() - Vec2::new(32.0, 20.0));

                    render_sheet_handle(app, ui, p);
                    ui.add_space(6.0);

                    if anim < 0.35 {
                        render_collapsed_controls(app, ctx, ui, p);
                    } else {
                        render_expanded_app_drawer(app, ctx, ui, p);
                    }
                });
        });
}

fn render_sheet_handle(app: &mut ScrcpyDeskApp, ui: &mut egui::Ui, p: &Palette) {
    let lang = app.config.language;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 28.0),
        Sense::click_and_drag(),
    );

    // Drag pill indicator
    let pill = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 5.0),
        Vec2::new(38.0, 4.0),
    );
    ui.painter()
        .rect_filled(pill, CornerRadius::same(2), p.border_strong);

    let (icon, hint) = if app.app_drawer_open {
        (Icon::ChevronDown, t(lang, "下滑收起", "Swipe down to collapse"))
    } else {
        (Icon::ChevronUp, t(lang, "上滑打开应用列表", "Swipe up for App List"))
    };
    let ink = if resp.hovered() {
        p.text_primary
    } else {
        p.text_muted
    };
    let galley = ui
        .painter()
        .layout_no_wrap(hint.to_string(), FontId::proportional(11.5), ink);
    let total_w = 13.0 + 4.0 + galley.size().x;
    let sx = rect.center().x - total_w * 0.5;
    let cy = rect.top() + 19.0;
    draw_icon(
        ui.painter(),
        Rect::from_center_size(Pos2::new(sx + 6.5, cy), Vec2::splat(13.0)),
        icon,
        ink,
    );
    ui.painter().text(
        Pos2::new(sx + 17.0, cy),
        Align2::LEFT_CENTER,
        hint,
        FontId::proportional(11.5),
        ink,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        app.app_drawer_open = !app.app_drawer_open;
    }
    if resp.dragged() {
        let dy = resp.drag_delta().y;
        if !app.app_drawer_open && dy < -10.0 {
            app.app_drawer_open = true;
        } else if app.app_drawer_open && dy > 10.0 {
            app.app_drawer_open = false;
        }
    }
}

/// Scheme 1 collapsed control card: Mode switch -> Launch + Settings + Files -> Favorite Apps.
fn render_collapsed_controls(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: &Palette,
) {
    let lang = app.config.language;
    let selected = app.selected_device().cloned();
    let is_online = selected
        .as_ref()
        .is_some_and(|d| d.state == DeviceState::Online);
    let serial = selected.as_ref().map(|d| d.serial.clone()).unwrap_or_default();
    let is_running = !serial.is_empty() && app.is_device_mirroring(&serial);
    let fps = app.live_fps.get(&serial).copied();

    // 1. 3-way Segmented Mode Switch
    let seg_w = ui.available_width();
    let (seg_rect, _) = ui.allocate_exact_size(Vec2::new(seg_w, 38.0), Sense::hover());
    ui.painter().rect(
        seg_rect,
        CornerRadius::same(12),
        p.surface,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );
    let modes = [
        (LaunchMode::Physical, t(lang, "实体主屏", "Mirror")),
        (LaunchMode::VirtualDisplay, t(lang, "虚拟屏", "Virtual")),
        (LaunchMode::Camera, t(lang, "摄像头", "Camera")),
    ];
    let item_w = (seg_rect.width() - 6.0) / 3.0;
    let mut next_mode = None;
    for (idx, (mode, label)) in modes.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(seg_rect.left() + 3.0 + idx as f32 * item_w, seg_rect.top() + 3.0),
            Vec2::new(item_w, seg_rect.height() - 6.0),
        );
        let resp = ui.interact(r, ui.id().with(("seg_mode", idx)), Sense::click());
        let active = app.config.launch_mode == *mode;
        if active {
            ui.painter()
                .rect_filled(r, CornerRadius::same(9), p.surface_elevated);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, CornerRadius::same(9), p.surface_hover);
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(13.0),
            if active { p.text_primary } else { p.text_secondary },
        );
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            next_mode = Some(*mode);
        }
    }
    if let Some(m) = next_mode {
        app.config.launch_mode = m;
        app.save_config();
    }

    ui.add_space(10.0);

    // 2. Primary CTA Row: [▶ 启动投屏 / ■ 停止 · 120 FPS] + [⚙ 设置] + [📁 文件]
    let row_w = ui.available_width();
    let btn_h = 44.0_f32;
    let icon_btn_w = 44.0_f32;
    let primary_w = (row_w - icon_btn_w * 2.0 - 16.0).max(120.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        let (pr, presp) = ui.allocate_exact_size(Vec2::new(primary_w, btn_h), Sense::click());
        let (bg, border, ink, icon, label) = if is_running {
            let lbl = match fps {
                Some(v) => format!("{} · {} FPS", t(lang, "停止投屏", "Stop"), v),
                None => t(lang, "停止投屏", "Stop Mirror").to_string(),
            };
            (
                if presp.hovered() {
                    p.danger_hover
                } else {
                    p.danger_soft
                },
                p.danger,
                if presp.hovered() {
                    Color32::WHITE
                } else {
                    p.danger
                },
                Icon::Stop,
                lbl,
            )
        } else {
            let lbl = match app.config.launch_mode {
                LaunchMode::Camera => t(lang, "打开摄像头", "Open Camera").to_string(),
                _ => t(lang, "启动投屏", "Start Mirror").to_string(),
            };
            let bg_c = if !is_online {
                p.surface_subtle
            } else if presp.hovered() {
                p.accent_hover
            } else {
                p.accent
            };
            (
                bg_c,
                if is_online { p.accent } else { p.border },
                if is_online {
                    p.accent_btn_ink
                } else {
                    p.text_muted
                },
                Icon::Play,
                lbl,
            )
        };
        ui.painter().rect(
            pr,
            CornerRadius::same(13),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let galley = ui
            .painter()
            .layout_no_wrap(label.clone(), FontId::proportional(14.0), ink);
        let total_w = 16.0 + 7.0 + galley.size().x;
        let sx = pr.center().x - total_w * 0.5;
        draw_icon(
            ui.painter(),
            Rect::from_center_size(Pos2::new(sx + 8.0, pr.center().y), Vec2::splat(15.0)),
            icon,
            ink,
        );
        ui.painter().text(
            Pos2::new(sx + 23.0, pr.center().y),
            Align2::LEFT_CENTER,
            &label,
            FontId::proportional(14.0),
            ink,
        );
        if presp.hovered() && (is_online || is_running) {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if presp.clicked() {
            if is_running {
                app.stop_mirror(&serial);
            } else if is_online {
                app.start_session(&serial, app.config.launch_mode, false);
            } else {
                app.switch_tab(ActiveTab::Wireless);
            }
        }

        if square_action_btn(
            ui,
            p,
            icon_btn_w,
            btn_h,
            Icon::Sliders,
            app.settings_window_open,
            t(lang, "参数设置（独立窗口）", "Settings (Pop-out window)"),
        )
        .clicked()
        {
            app.settings_window_open = !app.settings_window_open;
        }

        if square_action_btn(
            ui,
            p,
            icon_btn_w,
            btn_h,
            Icon::Folder,
            false,
            t(lang, "文件管理", "File Manager"),
        )
        .clicked()
        {
            app.switch_tab(ActiveTab::Files);
        }
    });

    ui.add_space(10.0);

    // 3. Favorite Apps Row (strictly aligned with responsive cell width)
    let (_, cell_w) = compute_grid_metrics(ui.available_width());
    render_favorites_only_row(app, ctx, ui, p, &serial, is_online, cell_w);
}

fn square_action_btn(
    ui: &mut egui::Ui,
    p: &Palette,
    w: f32,
    h: f32,
    icon: Icon,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let bg = if active {
        p.accent_soft
    } else if resp.hovered() {
        p.surface_hover
    } else {
        p.surface
    };
    let bd = if active { p.accent_border } else { p.border };
    let fg = if active { p.accent_text } else { p.text_primary };
    ui.painter().rect(
        r,
        CornerRadius::same(13),
        bg,
        Stroke::new(1.0_f32, bd),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(r.center(), Vec2::splat(18.0)),
        icon,
        fg,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// Computes responsive column count (4 cols on 420px portrait, 6-8+ cols on wider desktop)
/// and uniform tile width so every section shares the EXACT same left alignment baseline!
fn compute_grid_metrics(avail_w: f32) -> (usize, f32) {
    let gap = 8.0_f32;
    let cols = ((avail_w + gap) / 92.0).floor().clamp(4.0, 10.0) as usize;
    let cell_w = ((avail_w - (cols - 1) as f32 * gap) / cols as f32).floor().max(72.0);
    (cols, cell_w)
}

fn render_favorites_only_row(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: &Palette,
    serial: &str,
    is_online: bool,
    cell_w: f32,
) {
    let lang = app.config.language;
    let favs = app.config.pinned_tray_apps.clone();
    let mut launch_app: Option<(String, String)> = None;
    let mut open_ctx: Option<(Pos2, AndroidAppInfo)> = None;
    let mut open_manage = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for fav in favs.iter().take(4) {
            if is_online && !serial.is_empty() {
                app.request_app_icon(serial, &fav.package);
            }
            let icon_tex = app.app_icons.get(&fav.package).cloned();
            let resp = draw_app_tile(ui, p, &fav.name, &fav.package, icon_tex.as_ref(), cell_w);
            if resp.clicked() && is_online {
                launch_app = Some((fav.package.clone(), fav.name.clone()));
            }
            if resp.secondary_clicked() {
                let pos = ctx
                    .pointer_interact_pos()
                    .unwrap_or(Pos2::new(resp.rect.center().x, resp.rect.bottom()));
                open_ctx = Some((
                    pos,
                    AndroidAppInfo {
                        name: fav.name.clone(),
                        package: fav.package.clone(),
                        is_system: false,
                    },
                ));
            }
        }

        if draw_add_tile(ui, p, t(lang, "添加", "Add"), cell_w).clicked() {
            open_manage = true;
        }
    });

    if let Some((pkg, name)) = launch_app {
        app.start_app_session(serial, LaunchMode::VirtualDisplay, Some((&pkg, &name)), false);
    }
    if let Some((pos, info)) = open_ctx {
        app.close_all_context_menus();
        app.app_context_menu = Some((pos, serial.to_string(), info));
        app.context_menu_opened_at = Instant::now();
    }
    if open_manage {
        app.managing_favorites = true;
        app.replacing_favorite_slot = None;
        app.fav_search_filter.clear();
    }
}

/// Scheme 2 Expanded App Drawer:
/// - Rounded search bar with vector magnifying glass + Esc support
/// - Compact unified `常用 & 最近打开` single row (vertical divider, strict grid alignment, zero big white card)
/// - Responsive 4~8+ column `全部应用` grid sharing the exact same left edge & cell width!
fn render_expanded_app_drawer(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: &Palette,
) {
    let lang = app.config.language;
    let selected = app.selected_device().cloned();
    let is_online = selected
        .as_ref()
        .is_some_and(|d| d.state == DeviceState::Online);
    let serial = selected.as_ref().map(|d| d.serial.clone()).unwrap_or_default();

    // Esc clears search or collapses drawer
    if ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && app.app_context_menu.is_none()
        && !app.managing_favorites
        && app.editing_app_override.is_none()
    {
        if !app.app_search_filter.is_empty() {
            app.app_search_filter.clear();
        } else {
            app.app_drawer_open = false;
        }
    }

    // 1. Rounded Search Bar with crisp vector Search icon (zero tofu!)
    let search_frame = Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(
            1.2_f32,
            if app.app_search_focused {
                p.accent
            } else {
                p.border
            },
        ))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(14, 8));

    let mut clear_search = false;
    let mut record_term: Option<String> = None;

    search_frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            draw_icon(ui.painter(), ir, Icon::Search, p.text_muted);

            let te = ui.add(
                egui::TextEdit::singleline(&mut app.app_search_filter)
                    .frame(false)
                    .desired_width((ui.available_width() - 28.0).max(80.0))
                    .hint_text(t(lang, "搜索应用（按名称或包名）", "Search apps by name or package")),
            );
            app.app_search_focused = te.has_focus();
            if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                record_term = Some(app.app_search_filter.clone());
            }
            if !app.app_search_filter.is_empty() {
                let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(cr.center(), Vec2::splat(12.0)),
                    Icon::Close,
                    if cresp.hovered() { p.text_primary } else { p.text_muted },
                );
                if cresp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if cresp.clicked() {
                    clear_search = true;
                }
            }
        });
    });

    if clear_search {
        app.app_search_filter.clear();
    }
    if let Some(term) = record_term {
        app.config.record_search_term(&term);
        app.save_config();
    }

    ui.add_space(10.0);

    // 2. Scrollable Scheme 2 Layout (Unified Responsive Grid Alignment!)
    let query = app.app_search_filter.trim().to_lowercase();
    let all_apps = app.device_apps.get(&serial).cloned().unwrap_or_default();
    let filtered: Vec<AndroidAppInfo> = all_apps
        .into_iter()
        .filter(|a| {
            query.is_empty()
                || a.name.to_lowercase().contains(&query)
                || a.package.to_lowercase().contains(&query)
        })
        .collect();

    let mut launch_app: Option<(String, String)> = None;
    let mut open_ctx: Option<(Pos2, AndroidAppInfo)> = None;
    let mut open_manage = false;

    egui::ScrollArea::vertical()
        .id_salt("app_drawer_scroll_v7")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let (cols, cell_w) = compute_grid_metrics(avail_w);

            // Scheme 2: Merged `常用 & 最近打开` compact single row on the EXACT same grid baseline!
            if query.is_empty() {
                let favs = app.config.pinned_tray_apps.clone();
                let recents: Vec<_> = app
                    .config
                    .recent_apps
                    .iter()
                    .filter(|r| !favs.iter().any(|f| f.package == r.package))
                    .cloned()
                    .collect();

                ui.horizontal(|ui| {
                    let heading = if recents.is_empty() {
                        t(lang, "常用应用", "Favorites")
                    } else {
                        t(lang, "常用 & 最近打开", "Favorites & Recent")
                    };
                    ui.label(
                        RichText::new(heading)
                            .size(12.0)
                            .strong()
                            .color(p.text_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mresp = ui.add(
                            egui::Label::new(
                                RichText::new(t(lang, "管理", "Manage"))
                                    .size(11.5)
                                    .color(p.accent_text),
                            )
                            .sense(Sense::click()),
                        );
                        if mresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if mresp.clicked() {
                            open_manage = true;
                        }
                    });
                });
                ui.add_space(6.0);

                // Place Favorites + "+ 添加" + [vertical divider] + Recent apps inside one clean horizontal row
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let max_favs = if recents.is_empty() {
                        cols.saturating_sub(1).max(1)
                    } else {
                        (cols / 2).max(2)
                    };
                    let mut slots_used = 0usize;

                    for fav in favs.iter().take(max_favs) {
                        if is_online && !serial.is_empty() {
                            app.request_app_icon(&serial, &fav.package);
                        }
                        let tex = app.app_icons.get(&fav.package).cloned();
                        let resp =
                            draw_app_tile(ui, p, &fav.name, &fav.package, tex.as_ref(), cell_w);
                        if resp.clicked() && is_online {
                            launch_app = Some((fav.package.clone(), fav.name.clone()));
                        }
                        if resp.secondary_clicked() {
                            let pos = ctx
                                .pointer_interact_pos()
                                .unwrap_or(Pos2::new(resp.rect.center().x, resp.rect.bottom()));
                            open_ctx = Some((
                                pos,
                                AndroidAppInfo {
                                    name: fav.name.clone(),
                                    package: fav.package.clone(),
                                    is_system: false,
                                },
                            ));
                        }
                        slots_used += 1;
                    }

                    if slots_used < cols {
                        if draw_add_tile(ui, p, t(lang, "添加", "Add"), cell_w).clicked() {
                            open_manage = true;
                        }
                        slots_used += 1;
                    }

                    let remaining = cols.saturating_sub(slots_used);
                    if !recents.is_empty() && remaining >= 2 {
                        // Crisp vertical divider occupying a compact slot
                        let (dr, _) = ui.allocate_exact_size(Vec2::new(10.0, 74.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(dr.center().x, dr.top() + 10.0),
                                Pos2::new(dr.center().x, dr.top() + 56.0),
                            ],
                            Stroke::new(1.0_f32, p.border_strong),
                        );
                        for rec in recents.iter().take(remaining) {
                            if is_online && !serial.is_empty() {
                                app.request_app_icon(&serial, &rec.package);
                            }
                            let tex = app.app_icons.get(&rec.package).cloned();
                            let resp =
                                draw_app_tile(ui, p, &rec.name, &rec.package, tex.as_ref(), cell_w);
                            if resp.clicked() && is_online {
                                launch_app = Some((rec.package.clone(), rec.name.clone()));
                            }
                            if resp.secondary_clicked() {
                                let pos = ctx
                                    .pointer_interact_pos()
                                    .unwrap_or(Pos2::new(resp.rect.center().x, resp.rect.bottom()));
                                open_ctx = Some((
                                    pos,
                                    AndroidAppInfo {
                                        name: rec.name.clone(),
                                        package: rec.package.clone(),
                                        is_system: false,
                                    },
                                ));
                            }
                        }
                    }
                });

                ui.add_space(6.0);
                let (sep_r, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 1.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        Pos2::new(sep_r.left(), sep_r.center().y),
                        Pos2::new(sep_r.right(), sep_r.center().y),
                    ],
                    Stroke::new(1.0_f32, p.border),
                );
                ui.add_space(8.0);
            }

            // All Apps header + Responsive Grid (same cols, same cell_w, same left edge!)
            ui.label(
                RichText::new(format!(
                    "{} · {}",
                    t(lang, "全部应用", "All Apps"),
                    filtered.len()
                ))
                .size(12.0)
                .strong()
                .color(p.text_secondary),
            );
            ui.add_space(8.0);

            if app.loading_apps && filtered.is_empty() {
                ui.label(
                    RichText::new(t(lang, "正在读取手机应用列表...", "Loading apps from device..."))
                        .size(12.5)
                        .color(p.text_muted),
                );
            } else if filtered.is_empty() {
                ui.label(
                    RichText::new(t(lang, "未找到匹配的应用", "No matching apps"))
                        .size(12.5)
                        .color(p.text_muted),
                );
            } else {
                for chunk in filtered.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for info in chunk {
                            if is_online && !serial.is_empty() {
                                app.request_app_icon(&serial, &info.package);
                            }
                            let tex = app.app_icons.get(&info.package).cloned();
                            let resp = draw_app_tile(
                                ui,
                                p,
                                &info.name,
                                &info.package,
                                tex.as_ref(),
                                cell_w,
                            );
                            if (resp.clicked() || resp.double_clicked()) && is_online {
                                if !query.is_empty() {
                                    app.config.record_search_term(&app.app_search_filter);
                                }
                                launch_app = Some((info.package.clone(), info.name.clone()));
                            }
                            if resp.secondary_clicked() {
                                let pos = ctx
                                    .pointer_interact_pos()
                                    .unwrap_or(Pos2::new(resp.rect.center().x, resp.rect.bottom()));
                                open_ctx = Some((pos, info.clone()));
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
            }
        });

    if let Some((pkg, name)) = launch_app {
        app.start_app_session(&serial, LaunchMode::VirtualDisplay, Some((&pkg, &name)), false);
    }
    if let Some((pos, info)) = open_ctx {
        app.close_all_context_menus();
        app.app_context_menu = Some((pos, serial, info));
        app.context_menu_opened_at = Instant::now();
    }
    if open_manage {
        app.managing_favorites = true;
        app.replacing_favorite_slot = None;
        app.fav_search_filter.clear();
    }
}

fn draw_add_tile(ui: &mut egui::Ui, p: &Palette, label: &str, width: f32) -> egui::Response {
    let (ar, aresp) = ui.allocate_exact_size(Vec2::new(width, 82.0), Sense::click());
    let box_rect = Rect::from_center_size(
        Pos2::new(ar.center().x, ar.top() + 27.0),
        Vec2::splat(44.0),
    );
    ui.painter().rect(
        box_rect,
        CornerRadius::same(13),
        if aresp.hovered() {
            p.surface_hover
        } else {
            Color32::TRANSPARENT
        },
        Stroke::new(1.2_f32, p.border_strong),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(box_rect.center(), Vec2::splat(16.0)),
        Icon::Plus,
        p.text_secondary,
    );
    ui.painter().text(
        Pos2::new(ar.center().x, ar.top() + 62.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        p.text_secondary,
    );
    if aresp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    aresp
}

/// Draws a crisp app icon tile:
/// - 44×44 rounded icon with subtle 1px border + soft shadow (keeps white icons like Grok/Chrome visible!)
/// - Full 2-line wrapped label using actual pixel width (never cuts `ChatGPT`/`Discord`/`Moonlight`!)
fn draw_app_tile(
    ui: &mut egui::Ui,
    p: &Palette,
    name: &str,
    package: &str,
    tex: Option<&egui::TextureHandle>,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 82.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(12), p.surface_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 27.0),
        Vec2::splat(44.0),
    );

    // Subtle soft shadow underneath every icon so white icons pop cleanly on Light backgrounds
    let shadow_col = if p.is_dark {
        Color32::from_rgba_unmultiplied(0, 0, 0, 75)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 24)
    };
    ui.painter().rect_filled(
        icon_rect.translate(Vec2::new(0.0, 1.5)),
        CornerRadius::same(13),
        shadow_col,
    );

    if let Some(t_handle) = tex {
        // Soft neutral plate behind transparent/white icons
        ui.painter().rect_filled(
            icon_rect,
            CornerRadius::same(13),
            if p.is_dark { p.surface_subtle } else { Color32::WHITE },
        );
        ui.painter().image(
            t_handle.id(),
            icon_rect.shrink(1.0),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let bg = app_fallback_color(package);
        ui.painter().rect_filled(icon_rect, CornerRadius::same(13), bg);
        let initial = name.chars().next().unwrap_or('A').to_string();
        ui.painter().text(
            icon_rect.center(),
            Align2::CENTER_CENTER,
            &initial,
            FontId::proportional(17.0),
            Color32::WHITE,
        );
    }

    // Subtle 1px border around every icon (makes Grok/Gemini/Chrome crisp in Light & Dark modes)
    let icon_border = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 28)
    };
    ui.painter().rect_stroke(
        icon_rect,
        CornerRadius::same(13),
        Stroke::new(1.0_f32, icon_border),
        StrokeKind::Inside,
    );

    // Wrapped 2-line label using full tile width (no aggressive 6-char truncation!)
    let mut job = egui::text::LayoutJob::simple(
        name.to_string(),
        FontId::proportional(11.5),
        p.text_primary,
        (width - 4.0).max(52.0),
    );
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(Pos2::new(rect.center().x, rect.top() + 54.0), galley, p.text_primary);

    resp.on_hover_text(format!("{}\n{}", name, package))
}

fn app_fallback_color(pkg: &str) -> Color32 {
    if pkg == "com.tencent.mm" {
        return Color32::from_rgb(0x07, 0xC1, 0x60);
    }
    if pkg == "com.phoenix.read" {
        return Color32::from_rgb(0xE5, 0x48, 0x4D);
    }
    let palette = [
        Color32::from_rgb(0x16, 0x77, 0xFF),
        Color32::from_rgb(0xFB, 0x72, 0x99),
        Color32::from_rgb(0xFF, 0x50, 0x00),
        Color32::from_rgb(0x1D, 0x9B, 0xF0),
        Color32::from_rgb(0x7C, 0x3A, 0xED),
        Color32::from_rgb(0x0D, 0x94, 0x88),
        Color32::from_rgb(0xD9, 0x77, 0x06),
        Color32::from_rgb(0xE1, 0x1D, 0x48),
    ];
    let hash: usize = pkg
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    palette[hash % palette.len()]
}

pub fn render_manage_favorites_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let mut open = app.managing_favorites;
    let serial = app.selected_serial.clone().unwrap_or_default();
    let apps = app.device_apps.get(&serial).cloned().unwrap_or_default();

    let mut remove_idx: Option<usize> = None;
    let mut add_or_replace: Option<(String, String)> = None;

    egui::Window::new(t(lang, "管理常用应用", "Manage Favorite Apps"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(360.0, 440.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(t(lang, "已添加的常用应用：", "Pinned Favorites:"))
                    .size(12.0)
                    .color(p.text_secondary),
            );
            ui.add_space(4.0);
            let pinned = app.config.pinned_tray_apps.clone();
            for (idx, fav) in pinned.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&fav.name).size(12.5).color(p.text_primary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(t(lang, "移除", "Remove")).clicked() {
                            remove_idx = Some(idx);
                        }
                        if ui.small_button(t(lang, "替换", "Replace")).clicked() {
                            app.replacing_favorite_slot = Some(idx);
                        }
                    });
                });
            }

            ui.separator();
            let prompt = match app.replacing_favorite_slot {
                Some(slot) => format!("选择应用替换第 {} 个位置：", slot + 1),
                None => t(lang, "搜索并添加手机应用：", "Search & add app:").to_string(),
            };
            ui.label(RichText::new(prompt).size(12.0).color(p.accent_text));
            ui.add(
                egui::TextEdit::singleline(&mut app.fav_search_filter)
                    .desired_width(f32::INFINITY)
                    .hint_text(t(lang, "输入应用名或包名...", "App name or package...")),
            );
            ui.add_space(6.0);

            let q = app.fav_search_filter.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                for a in apps
                    .iter()
                    .filter(|a| {
                        q.is_empty()
                            || a.name.to_lowercase().contains(&q)
                            || a.package.to_lowercase().contains(&q)
                    })
                    .take(60)
                {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&a.name).size(12.5).color(p.text_primary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("+").clicked() {
                                add_or_replace = Some((a.package.clone(), a.name.clone()));
                            }
                        });
                    });
                }
            });
        });

    if let Some(idx) = remove_idx {
        if idx < app.config.pinned_tray_apps.len() {
            app.config.pinned_tray_apps.remove(idx);
            app.save_config();
        }
    }
    if let Some((pkg, name)) = add_or_replace {
        if let Some(slot) = app.replacing_favorite_slot.take() {
            app.config.replace_pinned_tray_app(slot, &pkg, &name);
        } else {
            app.config.toggle_pinned_tray_app(&pkg, &name);
        }
        app.save_config();
    }
    app.managing_favorites = open;
}

pub fn render_app_override_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some((pkg, name, mut ov)) = app.editing_app_override.clone() else {
        return;
    };
    let lang = app.config.language;
    let mut open = true;
    let mut save = false;
    let mut reset = false;

    egui::Window::new(format!("{} · {}", name, t(lang, "专属画面参数", "App Display Params")))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(360.0, 320.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(t(lang, "分辨率 (宽×高)", "Resolution (W × H)"));
                ui.add(egui::DragValue::new(&mut ov.width).range(240..=3840).speed(4));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut ov.height).range(240..=3840).speed(4));
                if ui.small_button(t(lang, "互换", "Swap")).clicked() {
                    std::mem::swap(&mut ov.width, &mut ov.height);
                }
            });
            ui.horizontal(|ui| {
                ui.label("DPI");
                ui.add(egui::DragValue::new(&mut ov.dpi).range(80..=640));
            });
            ui.horizontal(|ui| {
                ui.label(t(lang, "码率 (Mbps)", "Bitrate (Mbps)"));
                ui.add(egui::DragValue::new(&mut ov.video_bit_rate_mbps).range(2..=64));
            });
            ui.checkbox(&mut ov.flex_display, t(lang, "跟随窗口动态缩放", "Follow window size"));
            ui.checkbox(&mut ov.enable_audio, t(lang, "开启声音", "Enable audio"));
            ui.checkbox(&mut ov.always_on_top, t(lang, "窗口置顶", "Always on top"));

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if studio_button(ui, p, t(lang, "恢复默认", "Reset"), None, ButtonVariant::Subtle, true)
                    .clicked()
                {
                    reset = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if studio_button(
                        ui,
                        p,
                        t(lang, "保存", "Save"),
                        Some(Icon::Check),
                        ButtonVariant::Primary,
                        true,
                    )
                    .clicked()
                    {
                        save = true;
                    }
                });
            });
        });

    if save {
        app.config.app_overrides.insert(pkg, ov);
        app.save_config();
        app.push_toast(LogLevel::Success, format!("已保存「{}」专属参数", name), None);
        app.editing_app_override = None;
    } else if reset {
        app.config.app_overrides.remove(&pkg);
        app.save_config();
        app.editing_app_override = None;
    } else if !open {
        app.editing_app_override = None;
    } else {
        app.editing_app_override = Some((pkg, name, ov));
    }
}
