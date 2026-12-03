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
use crate::ui::icons::{draw_android_settings_app_icon, draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, studio_checkbox, ButtonVariant};

pub fn render_immersive_deck(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    if app.settings_open || app.active_tab != ActiveTab::Deck {
        return;
    }
    let screen = ctx.screen_rect();
    let is_wide = screen.width() >= 680.0;

    let glass_sheet_bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(0x19, 0x1C, 0x24, 226)
    } else {
        Color32::from_rgba_unmultiplied(248, 250, 255, 226)
    };
    let glass_stroke = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 28)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 230)
    };

    if is_wide {
        // Large-screen Dual-Pane Workspace (328px left + 16px gap + spacious right):
        let ctrl_h = 228.0_f32;
        let left_rect = Rect::from_min_max(
            Pos2::new(screen.left() + 16.0, (screen.bottom() - 16.0 - ctrl_h).max(screen.top() + 80.0)),
            Pos2::new(screen.left() + 344.0, screen.bottom() - 16.0),
        );
        egui::Area::new(egui::Id::new("wide_left_deck_v10"))
            .order(Order::Middle)
            .fixed_pos(left_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(left_rect.size());
                ui.set_max_size(left_rect.size());
                Frame::new()
                    .fill(glass_sheet_bg)
                    .stroke(Stroke::new(1.0_f32, glass_stroke))
                    .corner_radius(CornerRadius::same(20))
                    .shadow(p.toast_shadow)
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        let inner_sz = left_rect.size() - Vec2::splat(28.0);
                        ui.set_min_size(inner_sz);
                        ui.set_max_size(inner_sz);
                        render_collapsed_controls(app, ctx, ui, p);
                    });
            });

        // Right Pane: Spacious Expanded App Launcher Workspace (guaranteed 16px gap from left pane)
        let right_rect = Rect::from_min_max(
            Pos2::new(screen.left() + 360.0, screen.top() + 16.0),
            Pos2::new(screen.right() - 16.0, screen.bottom() - 16.0),
        );
        if right_rect.width() >= 260.0 {
            let right_bg = if p.is_dark {
                Color32::from_rgba_unmultiplied(0x19, 0x1C, 0x24, 224)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 226)
            };
            egui::Area::new(egui::Id::new("wide_right_workspace_v10"))
                .order(Order::Middle)
                .fixed_pos(right_rect.min)
                .show(ctx, |ui| {
                    ui.set_clip_rect(right_rect);
                    ui.set_min_size(right_rect.size());
                    ui.set_max_size(right_rect.size());
                    Frame::new()
                        .fill(right_bg)
                        .stroke(Stroke::new(1.0_f32, glass_stroke))
                        .corner_radius(CornerRadius::same(22))
                        .shadow(p.toast_shadow)
                        .inner_margin(Margin::same(18))
                        .show(ui, |ui| {
                            ui.set_min_size(right_rect.size() - Vec2::splat(36.0));
                            ui.set_max_size(right_rect.size() - Vec2::splat(36.0));
                            render_expanded_app_drawer(app, ctx, ui, p);
                        });
                });
        }
        return;
    }

    let anim = app.app_drawer_anim.clamp(0.0, 1.0);
    let collapsed_h = 248.0_f32;
    let expanded_h = (screen.height() - 74.0).max(420.0);
    let sheet_h = collapsed_h + (expanded_h - collapsed_h) * anim;

    let sheet_rect = Rect::from_min_max(
        Pos2::new(screen.left(), screen.bottom() - sheet_h),
        Pos2::new(screen.right(), screen.bottom()),
    );

    // Compact per-window session pills floating right above the collapsed sheet
    if anim < 0.25 && !app.settings_open {
        if let Some(serial) = app.selected_serial.clone() {
            let sessions = app.scrcpy.active_sessions_for(&serial);
            if !sessions.is_empty() {
                let pill_y = (sheet_rect.top() - 36.0).max(screen.top() + 58.0);
                let mut close_key: Option<String> = None;
                egui::Area::new(egui::Id::new("active_session_pills_v8"))
                    .order(Order::Middle)
                    .fixed_pos(Pos2::new(screen.left() + 14.0, pill_y))
                    .show(ctx, |ui| {
                        ui.set_max_width(screen.width() - 28.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            for (key, label, _mode) in &sessions {
                                let glass = Color32::from_rgba_unmultiplied(15, 23, 42, 168);
                                let stroke = Color32::from_rgba_unmultiplied(255, 255, 255, 58);
                                Frame::new()
                                    .fill(glass)
                                    .stroke(Stroke::new(1.0_f32, stroke))
                                    .corner_radius(CornerRadius::same(14))
                                    .inner_margin(Margin::symmetric(9, 4))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (dot_r, _) = ui.allocate_exact_size(
                                                Vec2::splat(6.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().circle_filled(
                                                dot_r.center(),
                                                3.0,
                                                p.success,
                                            );
                                            ui.label(
                                                RichText::new(label)
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            );
                                            let (xr, xresp) = ui.allocate_exact_size(
                                                Vec2::splat(14.0),
                                                Sense::click(),
                                            );
                                            draw_icon(
                                                ui.painter(),
                                                Rect::from_center_size(
                                                    xr.center(),
                                                    Vec2::splat(10.0),
                                                ),
                                                Icon::Close,
                                                if xresp.hovered() {
                                                    p.danger
                                                } else {
                                                    Color32::from_rgba_unmultiplied(
                                                        255, 255, 255, 200,
                                                    )
                                                },
                                            );
                                            if xresp.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if xresp.clicked() {
                                                close_key = Some(key.clone());
                                            }
                                        });
                                    });
                            }
                        });
                    });
                if let Some(k) = close_key {
                    app.stop_session_by_key(&k);
                }
            }
        }
    }

    egui::Area::new(egui::Id::new("immersive_bottom_sheet_v7"))
        .order(Order::Middle)
        .fixed_pos(sheet_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            Frame::new()
                .fill(glass_sheet_bg)
                .stroke(Stroke::new(1.0_f32, glass_stroke))
                .corner_radius(CornerRadius {
                    nw: 28,
                    ne: 28,
                    sw: 0,
                    se: 0,
                })
                .shadow(p.toast_shadow)
                .inner_margin(Margin::symmetric(18, 10))
                .show(ui, |ui| {
                    ui.set_min_size(sheet_rect.size() - Vec2::new(36.0, 20.0));
                    ui.set_max_size(sheet_rect.size() - Vec2::new(36.0, 20.0));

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
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 16.0),
        Sense::click_and_drag(),
    );

    // Clean drag pill indicator (no text labels)
    let pill = Rect::from_center_size(
        rect.center(),
        Vec2::new(38.0, 4.0),
    );
    ui.painter().rect_filled(
        pill,
        CornerRadius::same(2),
        if resp.hovered() { p.text_secondary } else { p.border_strong },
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

    // 1. Segmented Mode Switch with Smooth Sliding Active Indicator (260ms ease + scale 0.96 on press)
    let seg_w = ui.available_width();
    let (seg_rect, _) = ui.allocate_exact_size(Vec2::new(seg_w, 40.0), Sense::hover());
    let (track_bg, track_border) = if p.is_dark {
        (Color32::from_rgb(0x16, 0x1A, 0x24), Color32::from_rgb(0x2E, 0x36, 0x48))
    } else {
        (Color32::from_rgb(0xE6, 0xEA, 0xF2), Color32::from_rgb(0xD0, 0xD7, 0xE5))
    };
    ui.painter().rect(
        seg_rect,
        CornerRadius::same(14),
        track_bg,
        Stroke::new(1.0_f32, track_border),
        StrokeKind::Inside,
    );

    let modes = [
        (LaunchMode::Physical, t(lang, "实体主屏", "Mirror")),
        (LaunchMode::VirtualDisplay, t(lang, "虚拟屏", "Virtual")),
        (LaunchMode::Camera, t(lang, "摄像头", "Camera")),
    ];
    let target_idx = match app.config.launch_mode {
        LaunchMode::Physical => 0.0_f32,
        LaunchMode::VirtualDisplay => 1.0_f32,
        LaunchMode::Camera => 2.0_f32,
    };
    let anim_pos = ctx.animate_value_with_time(ui.id().with("mode_slider_pos_v14"), target_idx, 0.26);

    let item_w = (seg_rect.width() - 8.0) / 3.0;
    let mut item_rects = [Rect::NOTHING; 3];
    let mut any_down_idx: Option<usize> = None;
    let mut next_mode = None;

    for (idx, (mode, _)) in modes.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(seg_rect.left() + 4.0 + idx as f32 * item_w, seg_rect.top() + 4.0),
            Vec2::new(item_w, seg_rect.height() - 8.0),
        );
        item_rects[idx] = r;
        let resp = ui.interact(r, ui.id().with(("seg_mode", idx)), Sense::click());
        if resp.is_pointer_button_down_on() {
            any_down_idx = Some(idx);
        }
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && app.config.launch_mode != *mode {
            next_mode = Some(*mode);
        }
    }

    // Single sliding Active Indicator pill underneath the text
    let slider_x = seg_rect.left() + 4.0 + anim_pos * item_w;
    let mut slider_rect = Rect::from_min_size(
        Pos2::new(slider_x, seg_rect.top() + 4.0),
        Vec2::new(item_w, seg_rect.height() - 8.0),
    );
    if any_down_idx.is_some() {
        // Subtle press scale(0.96)
        slider_rect = slider_rect.shrink2(Vec2::new(
            slider_rect.width() * 0.02,
            slider_rect.height() * 0.02,
        ));
    }
    let (pill_bg, pill_border) = if p.is_dark {
        (Color32::from_rgb(0x2D, 0x37, 0x48), Color32::from_rgb(0x47, 0x55, 0x69))
    } else {
        (Color32::WHITE, Color32::from_rgb(0xCB, 0xD5, 0xE1))
    };
    if !p.is_dark {
        ui.painter().rect_filled(
            slider_rect.translate(Vec2::new(0.0, 1.0)),
            CornerRadius::same(11),
            Color32::from_rgba_unmultiplied(15, 23, 42, 24),
        );
    }
    ui.painter().rect(
        slider_rect,
        CornerRadius::same(11),
        pill_bg,
        Stroke::new(1.0_f32, pill_border),
        StrokeKind::Inside,
    );

    // Smoothly interpolate label colors as the slider glides across
    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };
    let active_ink = if p.is_dark {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x1D, 0x4E, 0xD8)
    };
    for (idx, (_, label)) in modes.iter().enumerate() {
        let weight = (1.0 - (anim_pos - idx as f32).abs()).clamp(0.0, 1.0);
        let text_col = lerp_c(p.text_secondary, active_ink, weight);
        ui.painter().text(
            item_rects[idx].center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(super::theme::type_scale::BODY),
            text_col,
        );
    }

    if let Some(m) = next_mode {
        app.config.launch_mode = m;
        app.save_config();
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("cta_mode_changed_at"), Instant::now());
        });
    }

    ui.add_space(10.0);

    // 2. Full-width Primary CTA Row with smooth fade + 4px vertical micro-slide on mode switch
    let cta_anim = ctx
        .data(|d| d.get_temp::<Instant>(egui::Id::new("cta_mode_changed_at")))
        .map(|t| (t.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    if cta_anim < 1.0 {
        ctx.request_repaint();
    }
    let cta_ease = 1.0 - (1.0 - cta_anim).powi(3);
    let cta_dy = (1.0 - cta_ease) * 4.0;
    let cta_alpha = (0.35 + 0.65 * cta_ease).clamp(0.0, 1.0);

    let row_w = ui.available_width();
    let btn_h = 48.0_f32;
    let gear_gap = 8.0_f32;
    let cta_w = (row_w - btn_h - gear_gap).max(140.0);
    let cta_cobalt = if p.is_dark {
        Color32::from_rgb(0x3B, 0x82, 0xF6)
    } else {
        Color32::from_rgb(0x25, 0x63, 0xEB)
    };
    let cta_cobalt_hover = if p.is_dark {
        Color32::from_rgb(0x60, 0xA5, 0xFA)
    } else {
        Color32::from_rgb(0x1D, 0x4E, 0xD8)
    };

    let (cta_row_r, _) = ui.allocate_exact_size(Vec2::new(row_w, btn_h), Sense::hover());
    let pr = Rect::from_min_size(cta_row_r.min, Vec2::new(cta_w, btn_h));
    let presp = ui.interact(pr, ui.id().with("primary_cta_btn"), Sense::click());
    let gear_r = Rect::from_min_size(
        Pos2::new(pr.right() + gear_gap, cta_row_r.top()),
        Vec2::splat(btn_h),
    );
    let gear_resp = ui.interact(gear_r, ui.id().with("mode_settings_gear_btn"), Sense::click());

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
            p.surface_hover
        } else if presp.hovered() {
            cta_cobalt_hover
        } else {
            cta_cobalt
        };
        (
            bg_c,
            if is_online { cta_cobalt } else { p.border },
            if is_online {
                Color32::WHITE
            } else {
                p.text_muted
            },
            Icon::Play,
            lbl,
        )
    };
    ui.painter().rect(
        pr,
        CornerRadius::same(24),
        bg,
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let ink_anim = Color32::from_rgba_unmultiplied(
        ink.r(),
        ink.g(),
        ink.b(),
        ((ink.a() as f32) * cta_alpha).round() as u8,
    );
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), FontId::proportional(super::theme::type_scale::TITLE_MD), ink_anim);
    let total_w = 16.0 + 7.0 + galley.size().x;
    let sx = pr.center().x - total_w * 0.5;
    let cy = pr.center().y + cta_dy;
    draw_icon(
        ui.painter(),
        Rect::from_center_size(Pos2::new(sx + 8.0, cy), Vec2::splat(15.0)),
        icon,
        ink_anim,
    );
    ui.painter().text(
        Pos2::new(sx + 23.0, cy),
        Align2::LEFT_CENTER,
        &label,
        FontId::proportional(super::theme::type_scale::TITLE_MD),
        ink_anim,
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

    // Mode-specific Settings Gear button to the right of CTA
    let gear_bg = if gear_resp.hovered() {
        p.surface_hover
    } else {
        p.surface_subtle
    };
    ui.painter().rect(
        gear_r,
        CornerRadius::same(24),
        gear_bg,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(gear_r.center(), Vec2::splat(19.0)),
        Icon::AndroidGear,
        if gear_resp.hovered() { p.accent } else { p.text_primary },
    );
    if gear_resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let gear_tip = match app.config.launch_mode {
        LaunchMode::Camera => t(lang, "摄像头参数设置（分辨率 / 码率 / 帧率）", "Camera Settings (Resolution / Bitrate / FPS)"),
        LaunchMode::VirtualDisplay => t(lang, "虚拟显示器设置（分辨率 / DPI / 缩放）", "Virtual Display Settings (Size / DPI)"),
        LaunchMode::Physical => t(lang, "实体投屏画质设置（码率 / 帧率 / 编码）", "Mirror Video Settings (Bitrate / FPS / Codec)"),
    };
    let gear_clicked = gear_resp.clicked();
    gear_resp.on_hover_text(gear_tip);
    if gear_clicked {
        let target_sub = match app.config.launch_mode {
            LaunchMode::Physical => 2,
            LaunchMode::VirtualDisplay => 1,
            LaunchMode::Camera => 4,
        };
        app.open_settings();
        app.settings_subpage = Some(target_sub);
        app.settings_direct_subpage = true;
        app.settings_subpage_anim = 0.0;
    }

    ui.add_space(10.0);

    // 3. Favorite Apps Row (strictly constrained to available_width so left pane NEVER overflows!)
    let fav_cell_w = ((ui.available_width() - 3.0 * 8.0) / 4.0).floor().max(58.0);
    render_favorites_only_row(app, ctx, ui, p, &serial, is_online, fav_cell_w);
}

#[allow(dead_code)]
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

        for fav in favs.iter().take(3) {
            if is_online && !serial.is_empty() {
                app.request_app_icon(serial, &fav.package);
            }
            let icon_tex = app.app_icons.get(&fav.package).cloned();
            let has_ov = app.config.app_overrides.contains_key(&fav.package);
            let resp = draw_app_tile(
                ui,
                p,
                &fav.name,
                &fav.package,
                icon_tex.as_ref(),
                cell_w,
                has_ov,
            );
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

    // 1. Tall Android Pixel Launcher Pill Search Bar (matching image_4.png)
    let search_bg = if p.is_dark {
        Color32::from_rgb(0x28, 0x2C, 0x37)
    } else {
        p.surface
    };
    let search_frame = Frame::new()
        .fill(search_bg)
        .stroke(if app.app_search_focused {
            Stroke::new(1.5_f32, p.accent)
        } else {
            Stroke::NONE
        })
        .corner_radius(CornerRadius::same(24))
        .inner_margin(Margin::symmetric(16, 12));

    let mut clear_search = false;
    let mut record_term: Option<String> = None;

    search_frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
            draw_icon(ui.painter(), ir, Icon::Search, p.text_secondary);

            let te = ui.add(
                egui::TextEdit::singleline(&mut app.app_search_filter)
                    .frame(false)
                    .font(FontId::proportional(super::theme::type_scale::TITLE_MD))
                    .desired_width((ui.available_width() - 32.0).max(80.0))
                    .hint_text(
                        RichText::new(t(lang, "搜索应用", "Search apps"))
                            .size(super::theme::type_scale::TITLE_MD)
                            .color(p.text_muted),
                    ),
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
    let mut open_settings_app = false;
    let mut open_files_app = false;
    let mut fav_drop_rect: Option<Rect> = None;

    let pointer_down = ctx.input(|i| i.pointer.primary_down());
    let pointer_pos = ctx.input(|i| i.pointer.latest_pos());
    let is_dragging_fav = app.dragging_fav_app.is_some();

    egui::ScrollArea::vertical()
        .id_salt("app_drawer_scroll_v7")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let (cols, cell_w) = compute_grid_metrics(avail_w);

            // Scheme 2: Unified `常用应用` (+ inline or stacked `最近打开` on portrait!) on exact grid baseline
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
                    let heading = if is_dragging_fav {
                        t(lang, "松开添加到常用应用", "Drop here to pin to Favorites")
                    } else if recents.is_empty() || cols <= 4 {
                        t(lang, "常用应用", "Favorites")
                    } else {
                        t(lang, "常用 & 最近打开", "Favorites & Recent")
                    };
                    ui.label(
                        RichText::new(heading)
                            .size(12.0)
                            .strong()
                            .color(if is_dragging_fav { p.accent_text } else { p.text_secondary }),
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

                // Drop target highlight frame when dragging an app from `全部应用`
                let hovering_drop = is_dragging_fav
                    && pointer_pos.is_some_and(|pos| pos.y < ui.cursor().top() + 100.0);
                let fav_frame = if is_dragging_fav {
                    Frame::new()
                        .fill(if hovering_drop {
                            p.accent_soft
                        } else {
                            p.surface_subtle
                        })
                        .stroke(Stroke::new(
                            if hovering_drop { 1.8_f32 } else { 1.2_f32 },
                            if hovering_drop { p.accent } else { p.accent_border },
                        ))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::same(4))
                } else {
                    Frame::NONE
                };

                let mut showed_recents_inline = false;
                let fav_resp = fav_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mut slots_used = 0usize;

                        let max_favs = if recents.is_empty() || cols <= 4 {
                            cols.saturating_sub(1).max(1)
                        } else {
                            (cols / 2).max(1)
                        };

                        for fav in favs.iter().take(max_favs) {
                            if is_online && !serial.is_empty() {
                                app.request_app_icon(&serial, &fav.package);
                            }
                            let tex = app.app_icons.get(&fav.package).cloned();
                            let has_ov = app.config.app_overrides.contains_key(&fav.package);
                            let resp = draw_app_tile(
                                ui,
                                p,
                                &fav.name,
                                &fav.package,
                                tex.as_ref(),
                                cell_w,
                                has_ov,
                            );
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
                            showed_recents_inline = true;
                            let (dr, _) =
                                ui.allocate_exact_size(Vec2::new(10.0, 74.0), Sense::hover());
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
                                let has_ov = app.config.app_overrides.contains_key(&rec.package);
                                let resp = draw_app_tile(
                                    ui,
                                    p,
                                    &rec.name,
                                    &rec.package,
                                    tex.as_ref(),
                                    cell_w,
                                    has_ov,
                                );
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
                });
                fav_drop_rect = Some(fav_resp.response.rect.expand(10.0));

                // Dedicated `Scrcpy` category in App List (`文件管理` + `投屏设置`)
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Scrcpy")
                        .size(super::theme::type_scale::LABEL)
                        .strong()
                        .color(p.accent),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if draw_files_app_tile(ui, p, t(lang, "文件管理", "Files"), cell_w).clicked() {
                        open_files_app = true;
                    }
                    if draw_settings_app_tile(
                        ui,
                        p,
                        t(lang, "投屏设置", "Desk Settings"),
                        cell_w,
                    )
                    .clicked()
                    {
                        open_settings_app = true;
                    }
                });

                // Audit #5: On 420px portrait width, render `最近打开` cleanly in a compact row right below Favorites!
                if !recents.is_empty() && !showed_recents_inline {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t(lang, "最近打开", "Recently Opened"))
                            .size(11.5)
                            .strong()
                            .color(p.text_muted),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for rec in recents.iter().take(cols) {
                            if is_online && !serial.is_empty() {
                                app.request_app_icon(&serial, &rec.package);
                            }
                            let tex = app.app_icons.get(&rec.package).cloned();
                            let has_ov = app.config.app_overrides.contains_key(&rec.package);
                            let resp = draw_app_tile(
                                ui,
                                p,
                                &rec.name,
                                &rec.package,
                                tex.as_ref(),
                                cell_w,
                                has_ov,
                            );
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
                    });
                }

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

            // All Apps header + hint for long-press drag-to-favorite
            ui.horizontal(|ui| {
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
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(t(lang, "长按拖动可添加到常用", "Hold & drag to pin"))
                            .size(10.5)
                            .color(p.text_muted),
                    );
                });
            });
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
                            let tex = app.app_icons.get(&info.package).cloned();
                            let has_ov = app.config.app_overrides.contains_key(&info.package);
                            let resp = draw_app_tile(
                                ui,
                                p,
                                &info.name,
                                &info.package,
                                tex.as_ref(),
                                cell_w,
                                has_ov,
                            );

                            // Audit #4: Viewport-culled icon requests (only fetch icons currently on screen!)
                            if is_online && !serial.is_empty() && ui.is_rect_visible(resp.rect) {
                                app.request_app_icon(&serial, &info.package);
                            }

                            // Long-press (~280ms) & drag to pin to `常用应用` (native mobile launcher UX!)
                            if resp.is_pointer_button_down_on() && app.dragging_fav_app.is_none() {
                                if let Some(pos) = pointer_pos {
                                    match &app.drag_hold_candidate {
                                        Some((pkg, _, started, start_pos)) if pkg == &info.package => {
                                            if started.elapsed().as_millis() >= 280
                                                && pos.distance(*start_pos) < 36.0
                                            {
                                                app.dragging_fav_app =
                                                    Some((info.package.clone(), info.name.clone()));
                                                app.drag_hold_candidate = None;
                                            }
                                        }
                                        _ => {
                                            app.drag_hold_candidate = Some((
                                                info.package.clone(),
                                                info.name.clone(),
                                                Instant::now(),
                                                pos,
                                            ));
                                        }
                                    }
                                }
                            }

                            if (resp.clicked() || resp.double_clicked())
                                && is_online
                                && app.dragging_fav_app.is_none()
                            {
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

    // Floating lifted ghost preview while dragging an app icon to `常用应用`
    if let Some((ref pkg, ref name)) = app.dragging_fav_app.clone() {
        if let Some(pos) = pointer_pos {
            let tex = app.app_icons.get(pkg).cloned();
            egui::Area::new(egui::Id::new("dragging_fav_ghost_v8"))
                .order(Order::Tooltip)
                .interactable(false)
                .fixed_pos(pos - Vec2::new(28.0, 28.0))
                .show(ctx, |ui| {
                    let (gr, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                    ui.painter().rect_filled(
                        gr.translate(Vec2::new(0.0, 4.0)),
                        CornerRadius::same(16),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 75),
                    );
                    if let Some(t_handle) = tex {
                        ui.painter().rect_filled(gr, CornerRadius::same(16), Color32::WHITE);
                        ui.painter().image(
                            t_handle.id(),
                            gr.shrink(2.0),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(
                            gr,
                            CornerRadius::same(16),
                            app_fallback_color(pkg),
                        );
                        let ch = name.chars().next().unwrap_or('A').to_string();
                        ui.painter().text(
                            gr.center(),
                            Align2::CENTER_CENTER,
                            &ch,
                            FontId::proportional(20.0),
                            Color32::WHITE,
                        );
                    }
                    ui.painter().rect_stroke(
                        gr,
                        CornerRadius::same(16),
                        Stroke::new(2.0_f32, p.accent),
                        StrokeKind::Outside,
                    );
                });
        }
        if !pointer_down {
            if let (Some(pos), Some(drop_r)) = (pointer_pos, fav_drop_rect) {
                if drop_r.contains(pos) {
                    if !app.config.pinned_tray_apps.iter().any(|x| &x.package == pkg) {
                        app.config.pinned_tray_apps.push(crate::config::PinnedTrayApp {
                            package: pkg.clone(),
                            name: name.clone(),
                        });
                        app.save_config();
                        let msg = if lang.is_en() {
                            format!("Pinned \"{}\" to Favorites", name)
                        } else {
                            format!("已将「{}」添加到常用应用", name)
                        };
                        app.push_toast(LogLevel::Success, msg, None);
                    } else {
                        let msg = if lang.is_en() {
                            format!("\"{}\" is already in Favorites", name)
                        } else {
                            format!("「{}」已在常用应用中", name)
                        };
                        app.push_toast(LogLevel::Info, msg, None);
                    }
                }
            }
            app.dragging_fav_app = None;
            app.drag_hold_candidate = None;
        }
    } else if !pointer_down {
        app.drag_hold_candidate = None;
    }

    if open_files_app {
        app.switch_tab(ActiveTab::Files);
    }
    if open_settings_app {
        app.open_settings();
    }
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

/// Draws the built-in `文件管理` (File Manager) app icon tile to the left of `投屏设置`.
fn draw_files_app_tile(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 82.0), Sense::click());
    if resp.hovered() {
        let hover_bg = if p.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 12)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 27.0),
        Vec2::splat(44.0),
    );
    let shadow_col = if p.is_dark {
        Color32::from_rgba_unmultiplied(0, 0, 0, 75)
    } else {
        Color32::from_rgba_unmultiplied(217, 119, 6, 36)
    };
    ui.painter().rect_filled(
        icon_rect.translate(Vec2::new(0.0, 1.5)),
        CornerRadius::same(13),
        shadow_col,
    );
    ui.painter().rect_filled(
        icon_rect,
        CornerRadius::same(13),
        Color32::from_rgb(0xEA, 0x8C, 0x00),
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(icon_rect.center(), Vec2::splat(22.0)),
        Icon::Folder,
        Color32::WHITE,
    );

    let mut job = egui::text::LayoutJob::simple(
        label.to_string(),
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
    resp
}

/// Draws the built-in native Android `投屏设置` (Desk Settings) app icon tile inside `常用应用`.
fn draw_settings_app_tile(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 82.0), Sense::click());
    if resp.hovered() {
        let hover_bg = if p.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 12)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 27.0),
        Vec2::splat(44.0),
    );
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
    draw_android_settings_app_icon(ui.painter(), icon_rect);
    let icon_border = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 26)
    };
    ui.painter().rect_stroke(
        icon_rect,
        CornerRadius::same(13),
        Stroke::new(1.0_f32, icon_border),
        StrokeKind::Inside,
    );

    let mut job = egui::text::LayoutJob::simple(
        label.to_string(),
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
    resp.on_hover_text(label)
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
            if p.is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 18)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 12)
            }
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
/// - Audit #11: Subtle accent dot badge at top-right when `has_override` is true
/// - Full 2-line wrapped label using actual pixel width
fn draw_app_tile(
    ui: &mut egui::Ui,
    p: &Palette,
    name: &str,
    package: &str,
    tex: Option<&egui::TextureHandle>,
    width: f32,
    has_override: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 82.0), Sense::click_and_drag());
    if resp.hovered() {
        let hover_bg = if p.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 12)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Compute label galley first so icon + label are visually centered vertically inside hover rect
    let mut job = egui::text::LayoutJob::simple(
        name.to_string(),
        FontId::proportional(super::theme::type_scale::CAPTION),
        p.text_primary,
        (width - 4.0).max(52.0),
    );
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let content_h = 44.0 + 5.0 + galley.size().y;
    let top_y = rect.center().y - content_h * 0.5;

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, top_y + 22.0),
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

    // Subtle 1px border around every icon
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

    // Audit #11: Crisp subtle accent dot badge at top-right if app has custom display params
    if has_override {
        let badge_pos = Pos2::new(icon_rect.right() - 2.0, icon_rect.top() + 2.0);
        ui.painter().circle_filled(badge_pos, 4.8, p.canvas);
        ui.painter().circle_filled(badge_pos, 3.2, p.accent);
    }

    ui.painter()
        .galley(Pos2::new(rect.center().x, icon_rect.bottom() + 5.0), galley, p.text_primary);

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
    let screen = ctx.screen_rect();
    let mut open = app.managing_favorites;
    let serial = app.selected_serial.clone().unwrap_or_default();
    let apps = app.device_apps.get(&serial).cloned().unwrap_or_default();

    let mut remove_idx: Option<usize> = None;
    let mut add_or_replace: Option<(String, String)> = None;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }

    // Soft scrim
    egui::Area::new(egui::Id::new("manage_favs_scrim"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (sr, sresp) = ui.allocate_exact_size(screen.size(), Sense::click());
            let scrim = if p.is_dark {
                Color32::from_rgba_unmultiplied(0, 0, 0, 140)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 68)
            };
            ui.painter().rect_filled(sr, CornerRadius::ZERO, scrim);
            if sresp.clicked() {
                open = false;
            }
        });

    let modal_w = (screen.width() - 32.0).clamp(300.0, 380.0);
    egui::Area::new(egui::Id::new("manage_favs_card_v13"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(20))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(modal_w - 32.0);
                    let inner_w = modal_w - 32.0;

                    // Header row
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t(lang, "管理常用应用", "Manage Favorite Apps"))
                                .size(17.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                            if cresp.hovered() {
                                ui.painter().circle_filled(cr.center(), 15.0, p.surface_hover);
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(cr.center(), Vec2::splat(14.0)),
                                Icon::Close,
                                p.text_secondary,
                            );
                            if cresp.clicked() {
                                open = false;
                            }
                        });
                    });

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(t(lang, "已添加的常用应用", "Pinned Favorites"))
                            .size(12.0)
                            .strong()
                            .color(p.text_secondary),
                    );
                    ui.add_space(4.0);

                    let pinned = app.config.pinned_tray_apps.clone();
                    if pinned.is_empty() {
                        ui.label(
                            RichText::new(t(lang, "暂无常用应用", "No pinned apps"))
                                .size(12.0)
                                .color(p.text_muted),
                        );
                    } else {
                        for (idx, fav) in pinned.iter().enumerate() {
                            Frame::new()
                                .fill(p.surface_subtle)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 20.0).max(120.0));
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&fav.name)
                                                .size(13.0)
                                                .color(p.text_primary),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if studio_button(
                                                    ui,
                                                    p,
                                                    t(lang, "移除", "Remove"),
                                                    None,
                                                    ButtonVariant::Danger,
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    remove_idx = Some(idx);
                                                }
                                                if studio_button(
                                                    ui,
                                                    p,
                                                    t(lang, "替换", "Replace"),
                                                    None,
                                                    ButtonVariant::Secondary,
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    app.replacing_favorite_slot = Some(idx);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    }

                    ui.add_space(6.0);
                    let prompt = match app.replacing_favorite_slot {
                        Some(slot) => format!("选择应用替换第 {} 个位置：", slot + 1),
                        None => t(lang, "搜索并添加手机应用", "Search & add app").to_string(),
                    };
                    ui.label(RichText::new(prompt).size(12.0).strong().color(p.accent_text));
                    ui.add_space(4.0);

                    Frame::new()
                        .fill(p.surface_subtle)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.fav_search_filter)
                                    .frame(false)
                                    .desired_width((inner_w - 24.0).max(120.0))
                                    .hint_text(t(lang, "输入应用名或包名...", "App name or package...")),
                            );
                        });
                    ui.add_space(8.0);

                    let q = app.fav_search_filter.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("manage_favs_scroll_v13")
                        .max_height(210.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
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
                                    ui.label(
                                        RichText::new(&a.name)
                                            .size(13.0)
                                            .color(p.text_primary),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if studio_button(
                                                ui,
                                                p,
                                                "+",
                                                None,
                                                ButtonVariant::Subtle,
                                                true,
                                            )
                                            .clicked()
                                            {
                                                add_or_replace =
                                                    Some((a.package.clone(), a.name.clone()));
                                            }
                                        },
                                    );
                                });
                                ui.add_space(2.0);
                            }
                        });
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
    let mut save = false;
    let mut reset = false;
    let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("app_override_scrim"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, if p.is_dark { 140 } else { 85 }),
            );
            if resp.clicked() {
                cancel = true;
            }
        });

    egui::Window::new("app_override_dialog")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(28))
                .shadow(p.toast_shadow)
                .inner_margin(Margin::same(22)),
        )
        .fixed_size(Vec2::new(360.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(
                RichText::new(format!("{} · {}", name, t(lang, "专属画面参数", "Display Params")))
                    .size(super::theme::type_scale::TITLE_LG)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    RichText::new(t(lang, "分辨率", "Resolution"))
                        .size(super::theme::type_scale::BODY)
                        .color(p.text_primary),
                );
                ui.add(egui::DragValue::new(&mut ov.width).range(240..=3840).speed(4));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut ov.height).range(240..=3840).speed(4));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if studio_button(ui, p, t(lang, "互换", "Swap"), None, ButtonVariant::Secondary, true)
                        .clicked()
                    {
                        std::mem::swap(&mut ov.width, &mut ov.height);
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("DPI")
                        .size(super::theme::type_scale::BODY)
                        .color(p.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::DragValue::new(&mut ov.dpi).range(80..=640));
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t(lang, "码率 (Mbps)", "Bitrate (Mbps)"))
                        .size(super::theme::type_scale::BODY)
                        .color(p.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::DragValue::new(&mut ov.video_bit_rate_mbps).range(2..=64));
                });
            });
            ui.add_space(10.0);
            studio_checkbox(ui, p, &mut ov.flex_display, t(lang, "跟随窗口动态缩放", "Follow window size"));
            studio_checkbox(ui, p, &mut ov.enable_audio, t(lang, "开启声音", "Enable audio"));
            studio_checkbox(ui, p, &mut ov.always_on_top, t(lang, "窗口置顶", "Always on top"));

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if studio_button(ui, p, t(lang, "恢复默认", "Reset"), None, ButtonVariant::Subtle, true)
                    .clicked()
                {
                    reset = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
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
                    if studio_button(ui, p, t(lang, "取消", "Cancel"), None, ButtonVariant::Subtle, true)
                        .clicked()
                    {
                        cancel = true;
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
    } else if cancel {
        app.editing_app_override = None;
    } else {
        app.editing_app_override = Some((pkg, name, ov));
    }
}
