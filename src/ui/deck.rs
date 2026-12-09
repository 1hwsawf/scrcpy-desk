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
        Color32::from_rgba_unmultiplied(255, 255, 255, 226)
    };
    let glass_stroke = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 28)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 246)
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
                    .corner_radius(CornerRadius::same(22))
                    .shadow(p.card_shadow)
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
                Color32::from_rgb(0x15, 0x18, 0x20)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 214)
            };
            let right_stroke = if p.is_dark {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, glass_stroke)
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
                        .stroke(right_stroke)
                        .corner_radius(CornerRadius::same(24))
                        .shadow(p.card_shadow)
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
    // (In VirtualDisplay mode, active VD apps are prominently shown on the central preview stage)
    if anim < 0.25 && !app.settings_open {
        if let Some(serial) = app.selected_serial.clone() {
            let sessions: Vec<_> = app
                .scrcpy
                .active_sessions_for(&serial)
                .into_iter()
                .filter(|(_, _, mode, _)| {
                    !(app.config.launch_mode == LaunchMode::VirtualDisplay
                        && *mode == LaunchMode::VirtualDisplay)
                })
                .collect();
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
                            for (key, label, _mode, _pkg) in &sessions {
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

    let travel = (expanded_h - collapsed_h).max(120.0);

    egui::Area::new(egui::Id::new("immersive_bottom_sheet_v7"))
        .order(Order::Middle)
        .fixed_pos(sheet_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            // High-density frosted white glass in Light Mode (rgba(255,255,255,0.88)) + subtle top highlight separator
            let sheet_fill = if anim < 0.35 {
                if p.is_dark {
                    p.surface
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 226)
                }
            } else if p.is_dark {
                p.canvas
            } else {
                Color32::from_rgba_unmultiplied(248, 250, 252, 246)
            };
            let sheet_stroke = if p.is_dark {
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 16))
            } else {
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 248))
            };
            let sheet_cr = CornerRadius {
                nw: 28,
                ne: 28,
                sw: 0,
                se: 0,
            };
            // Subtle upward ambient edge separation above the frosted bottom sheet in Light Mode
            if !p.is_dark {
                ui.painter().rect_filled(
                    sheet_rect.translate(Vec2::new(0.0, -4.0)),
                    sheet_cr,
                    Color32::from_rgba_unmultiplied(15, 23, 42, 12),
                );
            }
            Frame::new()
                .fill(sheet_fill)
                .stroke(sheet_stroke)
                .corner_radius(sheet_cr)
                .shadow(p.toast_shadow)
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_min_size(sheet_rect.size() - Vec2::new(32.0, 20.0));
                    ui.set_max_size(sheet_rect.size() - Vec2::new(32.0, 20.0));

                    render_sheet_handle(app, ui, p, travel);
                    ui.add_space(6.0);

                    if anim < 0.35 {
                        render_collapsed_controls(app, ctx, ui, p);
                    } else {
                        render_expanded_app_drawer(app, ctx, ui, p);
                    }
                });
        });
}

fn render_sheet_handle(app: &mut ScrcpyDeskApp, ui: &mut egui::Ui, p: &Palette, travel: f32) {
    let lang = app.config.language;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 28.0),
        Sense::click_and_drag(),
    );

    let pointer_down = ui.ctx().input(|i| i.pointer.primary_down());
    let dt = ui.ctx().input(|i| i.stable_dt).clamp(0.001, 0.05);

    if resp.drag_started() {
        app.drawer_dragging = true;
        app.drawer_drag_moved = false;
        app.drawer_drag_accum_y = 0.0;
        app.drawer_drag_velocity = 0.0;
    }

    if app.drawer_dragging && resp.dragged() {
        let dy = resp.drag_delta().y;
        app.drawer_drag_accum_y += dy;
        if !app.drawer_drag_moved && app.drawer_drag_accum_y.abs() >= 6.0 {
            app.drawer_drag_moved = true;
            let delta_anim = -app.drawer_drag_accum_y / travel;
            app.app_drawer_anim = (app.app_drawer_anim + delta_anim).clamp(0.0, 1.0);
        } else if app.drawer_drag_moved && dy.abs() > 0.01 {
            let delta_anim = -dy / travel;
            app.app_drawer_anim = (app.app_drawer_anim + delta_anim).clamp(0.0, 1.0);
            let inst_vel = delta_anim / dt;
            app.drawer_drag_velocity = app.drawer_drag_velocity * 0.55 + inst_vel * 0.45;
        }
    }

    let mut toggled_on_release = false;
    if app.drawer_dragging && (!pointer_down || resp.drag_stopped()) {
        app.drawer_dragging = false;
        if app.drawer_drag_moved {
            let v = app.drawer_drag_velocity;
            app.app_drawer_open = if v > 0.45 {
                true
            } else if v < -0.45 {
                false
            } else {
                app.app_drawer_anim >= 0.42
            };
        } else {
            app.app_drawer_open = !app.app_drawer_open;
            toggled_on_release = true;
        }
        app.drawer_drag_accum_y = 0.0;
        app.drawer_drag_velocity = 0.0;
        app.drawer_drag_moved = false;
    }

    if resp.clicked() && !toggled_on_release && !app.drawer_drag_moved {
        app.app_drawer_open = !app.app_drawer_open;
    }

    // M3 Drag pill indicator (widens & highlights in accent while dragging or hovering)
    let is_actively_dragging = app.drawer_dragging && app.drawer_drag_moved;
    let pill_w = if is_actively_dragging {
        52.0
    } else if resp.hovered() {
        46.0
    } else {
        38.0
    };
    let pill_col = if is_actively_dragging {
        p.accent
    } else if resp.hovered() {
        p.accent_text
    } else {
        p.border_strong
    };
    let pill = Rect::from_center_size(rect.center(), Vec2::new(pill_w, 4.5));
    ui.painter()
        .rect_filled(pill, CornerRadius::same(3), pill_col);

    if is_actively_dragging {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(if app.app_drawer_open {
        t(lang, "点击或下滑收起应用列表", "Click or drag down to collapse")
    } else {
        t(lang, "点击或上滑展开应用列表", "Click or drag up to expand apps")
    });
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

    // 1. Native System-Grade Segmented Mode Switch:
    //    Light Mode: recessed track rgba(15,23,42,0.06), pure white sliding pill + shadow, bold deep charcoal #0F172A text.
    //    Dark Mode: preserves OLED track & sliding pill.
    let seg_w = ui.available_width();
    let (seg_rect, _) = ui.allocate_exact_size(Vec2::new(seg_w, 40.0), Sense::hover());
    let seg_track_bg = if p.is_dark {
        p.surface_subtle
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 15)
    };
    ui.painter()
        .rect_filled(seg_rect, CornerRadius::same(20), seg_track_bg);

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

    // Single sliding Active Indicator pill underneath the text (optical nested radius: 20 - 4 = 16)
    let slider_x = seg_rect.left() + 4.0 + anim_pos * item_w;
    let mut slider_rect = Rect::from_min_size(
        Pos2::new(slider_x, seg_rect.top() + 4.0),
        Vec2::new(item_w, seg_rect.height() - 8.0),
    );
    if any_down_idx.is_some() {
        slider_rect = slider_rect.shrink2(Vec2::new(
            slider_rect.width() * 0.02,
            slider_rect.height() * 0.02,
        ));
    }
    let pill_bg = if p.is_dark {
        Color32::from_rgb(0x32, 0x39, 0x46)
    } else {
        Color32::WHITE
    };
    if !p.is_dark {
        // Crisp 0 2px 8px rgba(0, 0, 0, 0.08) layered elevation shadow under active white pill
        ui.painter().rect_filled(
            slider_rect.translate(Vec2::new(0.0, 2.5)).expand(0.8),
            CornerRadius::same(16),
            Color32::from_rgba_unmultiplied(15, 23, 42, 16),
        );
        ui.painter().rect_filled(
            slider_rect.translate(Vec2::new(0.0, 1.0)),
            CornerRadius::same(16),
            Color32::from_rgba_unmultiplied(15, 23, 42, 14),
        );
    }
    ui.painter()
        .rect_filled(slider_rect, CornerRadius::same(16), pill_bg);

    // Smoothly interpolate label colors as the slider glides across
    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
    };
    let active_ink = if p.is_dark {
        p.accent_text
    } else {
        Color32::from_rgb(0x0F, 0x17, 0x2A)
    };
    for (idx, (_, label)) in modes.iter().enumerate() {
        let weight = (1.0 - (anim_pos - idx as f32).abs()).clamp(0.0, 1.0);
        let text_col = lerp_c(p.text_secondary, active_ink, weight);
        let pos = item_rects[idx].center();
        let font = FontId::proportional(super::theme::type_scale::BODY);
        ui.painter()
            .text(pos, Align2::CENTER_CENTER, *label, font.clone(), text_col);
        // Subtle optical boldening for active Light Mode charcoal label
        if !p.is_dark && weight > 0.6 {
            let bold_a = ((weight - 0.6) / 0.4 * 120.0).round() as u8;
            let bold_col = Color32::from_rgba_unmultiplied(
                text_col.r(),
                text_col.g(),
                text_col.b(),
                bold_a,
            );
            ui.painter().text(
                Pos2::new(pos.x + 0.35, pos.y),
                Align2::CENTER_CENTER,
                *label,
                font,
                bold_col,
            );
        }
    }

    if let Some(m) = next_mode {
        app.config.launch_mode = m;
        app.save_config();
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("cta_mode_changed_at"), Instant::now());
        });
    }

    ui.add_space(12.0);

    // 2. Full-width Primary CTA Pill + Circular Settings Button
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
    let gear_gap = 10.0_f32;
    let cta_w = (row_w - btn_h - gear_gap).max(140.0);

    let (cta_row_r, _) = ui.allocate_exact_size(Vec2::new(row_w, btn_h), Sense::hover());
    let pr = Rect::from_min_size(cta_row_r.min, Vec2::new(cta_w, btn_h));
    let presp = ui.interact(pr, ui.id().with("primary_cta_btn"), Sense::click());
    let gear_r = Rect::from_min_size(
        Pos2::new(pr.right() + gear_gap, cta_row_r.top()),
        Vec2::splat(btn_h),
    );
    let gear_resp = ui.interact(gear_r, ui.id().with("mode_settings_gear_btn"), Sense::click());

    let (bg, border_stroke, ink, icon, label) = if is_running {
        let lbl = match fps {
            Some(v) => format!("{} · {} FPS", t(lang, "停止投屏", "Stop"), v),
            None => t(lang, "停止投屏", "Stop Mirror").to_string(),
        };
        if p.is_dark {
            (
                if presp.hovered() {
                    p.danger_hover
                } else {
                    p.danger_soft
                },
                Stroke::NONE,
                if presp.hovered() {
                    Color32::WHITE
                } else {
                    p.danger
                },
                Icon::Stop,
                lbl,
            )
        } else {
            // Refined Coral-Red Frosted Glass Stop CTA in Light Mode
            let (fill, bd, fg) = if presp.hovered() {
                (
                    Color32::from_rgba_unmultiplied(239, 68, 68, 52),
                    Color32::from_rgba_unmultiplied(220, 38, 38, 120),
                    p.danger_hover,
                )
            } else {
                (
                    p.danger_soft,
                    Color32::from_rgba_unmultiplied(220, 38, 38, 66),
                    p.danger,
                )
            };
            (fill, Stroke::new(1.0_f32, bd), fg, Icon::Stop, lbl)
        }
    } else {
        let lbl = match app.config.launch_mode {
            LaunchMode::Camera => t(lang, "打开摄像头", "Open Camera").to_string(),
            _ => t(lang, "启动投屏", "Start Mirror").to_string(),
        };
        let bg_c = if !is_online {
            p.surface_hover
        } else if presp.hovered() {
            p.accent_hover
        } else {
            p.accent
        };
        (
            bg_c,
            Stroke::NONE,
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
        CornerRadius::same(24),
        bg,
        border_stroke,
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

    // Mode-specific Settings Gear button (clean frosted circular icon button)
    let gear_bg = if p.is_dark {
        if gear_resp.hovered() {
            p.surface_hover
        } else {
            p.accent_soft
        }
    } else if gear_resp.hovered() {
        p.accent_soft
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 13)
    };
    let gear_fg = if p.is_dark {
        p.accent_text
    } else if gear_resp.hovered() {
        p.accent
    } else {
        p.text_primary
    };
    ui.painter().rect_filled(gear_r, CornerRadius::same(24), gear_bg);
    draw_icon(
        ui.painter(),
        Rect::from_center_size(gear_r.center(), Vec2::splat(20.0)),
        Icon::AndroidGear,
        gear_fg,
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
        app.open_settings_subpage(target_sub, true);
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
    _ctx: &egui::Context,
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
    let mut open_drawer = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        for fav in favs.iter().take(4) {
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
                let pos = Pos2::new(resp.rect.center().x, resp.rect.top() + 4.0);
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

        if favs.len() < 4 {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(cell_w, 74.0), Sense::click());
            if resp.hovered() {
                let hover_bg = if p.is_dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 16)
                } else {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 10)
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(14), hover_bg);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let icon_rect = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.top() + 26.0),
                Vec2::splat(44.0),
            );
            ui.painter().rect(
                icon_rect,
                CornerRadius::same(13),
                if resp.hovered() {
                    p.accent_soft
                } else {
                    p.surface_subtle
                },
                Stroke::new(
                    1.0_f32,
                    if resp.hovered() {
                        p.accent_border
                    } else {
                        p.border
                    },
                ),
                StrokeKind::Inside,
            );
            draw_icon(
                ui.painter(),
                Rect::from_center_size(icon_rect.center(), Vec2::splat(18.0)),
                Icon::Plus,
                if resp.hovered() {
                    p.accent_text
                } else {
                    p.text_muted
                },
            );
            ui.painter().text(
                Pos2::new(rect.center().x, icon_rect.bottom() + 12.0),
                Align2::CENTER_CENTER,
                t(lang, "全部应用", "All Apps"),
                FontId::proportional(super::theme::type_scale::CAPTION),
                p.text_muted,
            );
            let clicked = resp.clicked();
            resp.on_hover_text(t(
                lang,
                "展开应用抽屉（右键任意应用可固定到常用）",
                "Open app drawer (right-click any app to pin)",
            ));
            if clicked {
                open_drawer = true;
            }
        }
    });

    if open_drawer {
        app.app_drawer_open = true;
    }
    if let Some((pkg, name)) = launch_app {
        app.start_app_session(serial, LaunchMode::VirtualDisplay, Some((&pkg, &name)), false);
    }
    if let Some((pos, info)) = open_ctx {
        app.close_all_context_menus();
        app.app_context_menu = Some((pos, serial.to_string(), info));
        app.context_menu_opened_at = Instant::now();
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
        && !app.show_close_dialog
        && app.editing_alias_serial.is_none()
        && !app.device_dropdown_open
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
        } else if !p.is_dark {
            Stroke::new(1.0_f32, p.border)
        } else {
            Stroke::NONE
        })
        .corner_radius(CornerRadius::same(25))
        .shadow(p.card_shadow)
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

    ui.add_space(12.0);

    // 2. Scrollable Pixel 9 Grouped White Cards Layout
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
    let mut open_settings_app = false;
    let mut open_files_app = false;

    egui::ScrollArea::vertical()
        .id_salt("app_drawer_scroll_v7")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let card_inner_w = (avail_w - 24.0).max(200.0);
            let (cols, cell_w) = compute_grid_metrics(card_inner_w);

            if query.is_empty() {
                let favs = app.config.pinned_tray_apps.clone();
                let recents: Vec<_> = app
                    .config
                    .recent_apps
                    .iter()
                    .filter(|r| !favs.iter().any(|f| f.package == r.package))
                    .cloned()
                    .collect();

                // Compact side-by-side M3 quick-tool pills (`文件极客` + `投屏设置`) saving ~80px vertical space
                let tool_gap = 8.0_f32;
                let tool_w = ((avail_w - tool_gap) * 0.5).max(110.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tool_gap;
                    if draw_compact_tool_pill(
                        ui,
                        p,
                        tool_w,
                        t(lang, "文件极客", "Files"),
                        true,
                    )
                    .clicked()
                    {
                        open_files_app = true;
                    }
                    if draw_compact_tool_pill(
                        ui,
                        p,
                        tool_w,
                        t(lang, "投屏设置", "Desk Settings"),
                        false,
                    )
                    .clicked()
                    {
                        open_settings_app = true;
                    }
                });
                ui.add_space(10.0);

                ui.label(
                    RichText::new(t(lang, "常用应用", "Favorites"))
                        .size(12.0)
                        .strong()
                        .color(p.text_secondary),
                );
                ui.add_space(5.0);

                Frame::new()
                    .fill(p.surface)
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(card_inner_w);
                        if favs.is_empty() {
                            ui.label(
                                RichText::new(t(
                                    lang,
                                    "右键任意应用图标可添加到常用应用",
                                    "Right-click any app to add to Favorites",
                                ))
                                .size(12.0)
                                .color(p.text_muted),
                            );
                        } else {
                            for chunk in favs.chunks(cols.max(1)) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    for fav in chunk {
                                        if is_online && !serial.is_empty() {
                                            app.request_app_icon(&serial, &fav.package);
                                        }
                                        let tex = app.app_icons.get(&fav.package).cloned();
                                        let has_ov =
                                            app.config.app_overrides.contains_key(&fav.package);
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
                                            launch_app =
                                                Some((fav.package.clone(), fav.name.clone()));
                                        }
                                        if resp.secondary_clicked() {
                                            let pos = Pos2::new(
                                                resp.rect.center().x,
                                                resp.rect.top() + 4.0,
                                            );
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
                                });
                            }
                        }
                    });

                // Compact `最近打开` row when available
                if !recents.is_empty() {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(t(lang, "最近打开", "Recently Opened"))
                            .size(12.0)
                            .strong()
                            .color(p.text_secondary),
                    );
                    ui.add_space(5.0);
                    Frame::new()
                        .fill(p.surface)
                        .corner_radius(CornerRadius::same(22))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(card_inner_w);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                for rec in recents.iter().take(cols) {
                                    if is_online && !serial.is_empty() {
                                        app.request_app_icon(&serial, &rec.package);
                                    }
                                    let tex = app.app_icons.get(&rec.package).cloned();
                                    let has_ov =
                                        app.config.app_overrides.contains_key(&rec.package);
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
                                        let pos =
                                            Pos2::new(resp.rect.center().x, resp.rect.top() + 4.0);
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
                        });
                }

                ui.add_space(10.0);
            }

            // All Apps header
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
            });
            ui.add_space(6.0);

            Frame::new()
                .fill(p.surface)
                .corner_radius(CornerRadius::same(24))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(card_inner_w);
                    if app.loading_apps && filtered.is_empty() {
                        ui.label(
                            RichText::new(t(
                                lang,
                                "正在读取手机应用列表...",
                                "Loading apps from device...",
                            ))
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
                                    let has_ov =
                                        app.config.app_overrides.contains_key(&info.package);
                                    let resp = draw_app_tile(
                                        ui,
                                        p,
                                        &info.name,
                                        &info.package,
                                        tex.as_ref(),
                                        cell_w,
                                        has_ov,
                                    );

                                    // Viewport-culled icon requests (only fetch icons currently on screen)
                                    if is_online
                                        && !serial.is_empty()
                                        && ui.is_rect_visible(resp.rect)
                                    {
                                        app.request_app_icon(&serial, &info.package);
                                    }

                                    if resp.clicked() && is_online {
                                        if !query.is_empty() {
                                            app.config.record_search_term(&app.app_search_filter);
                                        }
                                        launch_app =
                                            Some((info.package.clone(), info.name.clone()));
                                    }
                                    if resp.secondary_clicked() {
                                        let pos =
                                            Pos2::new(resp.rect.center().x, resp.rect.top() + 4.0);
                                        open_ctx = Some((pos, info.clone()));
                                    }
                                }
                            });
                            ui.add_space(8.0);
                        }
                    }
                });
            ui.add_space(16.0);
        });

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
}

/// Compact horizontal M3 quick-tool pill (`文件极客` / `投屏设置`) saving ~80px vertical space.
fn draw_compact_tool_pill(
    ui: &mut egui::Ui,
    p: &Palette,
    width: f32,
    label: &str,
    is_files: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::click());
    let bg = if resp.hovered() {
        p.surface_subtle
    } else {
        p.surface
    };
    ui.painter().rect_filled(rect, CornerRadius::same(18), bg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let icon_r = Rect::from_center_size(
        Pos2::new(rect.left() + 25.0, rect.center().y),
        Vec2::splat(28.0),
    );
    if is_files {
        ui.painter().rect_filled(
            icon_r,
            CornerRadius::same(9),
            Color32::from_rgb(0xEA, 0x8C, 0x00),
        );
        draw_icon(
            ui.painter(),
            Rect::from_center_size(icon_r.center(), Vec2::splat(15.0)),
            Icon::Folder,
            Color32::WHITE,
        );
    } else {
        draw_android_settings_app_icon(ui.painter(), icon_r);
    }

    ui.painter().text(
        Pos2::new(icon_r.right() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        p.text_primary,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.right() - 16.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        Icon::ChevronRight,
        p.text_muted,
    );

    resp
}

fn draw_app_tile(
    ui: &mut egui::Ui,
    p: &Palette,
    name: &str,
    package: &str,
    tex: Option<&egui::TextureHandle>,
    width: f32,
    has_override: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 74.0), Sense::click());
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

    // Crisp single-line label with pixel-accurate ellipsis so every icon row aligns uniformly
    let mut job = egui::text::LayoutJob::simple(
        name.to_string(),
        FontId::proportional(super::theme::type_scale::CAPTION),
        p.text_primary,
        (width - 6.0).max(50.0),
    );
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = ui.painter().layout_job(job);

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 26.0),
        Vec2::splat(44.0),
    );

    // Subtle soft shadow underneath every icon so white icons pop cleanly on Light backgrounds
    let shadow_col = if p.is_dark {
        Color32::from_rgba_unmultiplied(0, 0, 0, 75)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 22)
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
        let inner = icon_rect.shrink(1.0);
        // True GPU rounded-corner clipping so square PNG icons never bleed sharp corners!
        egui::Image::from_texture((t_handle.id(), inner.size()))
            .corner_radius(CornerRadius::same(12))
            .paint_at(ui, inner);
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
        Color32::from_rgba_unmultiplied(15, 23, 42, 24)
    };
    ui.painter().rect_stroke(
        icon_rect,
        CornerRadius::same(13),
        Stroke::new(1.0_f32, icon_border),
        StrokeKind::Inside,
    );

    // Crisp subtle accent dot badge at top-right if app has custom display params
    if has_override {
        let badge_pos = Pos2::new(icon_rect.right() - 2.0, icon_rect.top() + 2.0);
        ui.painter().circle_filled(badge_pos, 4.5, p.surface);
        ui.painter().circle_filled(badge_pos, 3.0, p.accent);
    }

    ui.painter()
        .galley(Pos2::new(rect.center().x, icon_rect.bottom() + 6.0), galley, p.text_primary);

    resp.on_hover_text(format!("{}\n{}", name, package))
}

pub(crate) fn app_fallback_color(pkg: &str) -> Color32 {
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

pub fn render_app_override_modal(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some((pkg, name, mut ov)) = app.editing_app_override.clone() else {
        return;
    };
    let lang = app.config.language;
    let mut save = false;
    let mut reset = false;
    let mut cancel = !app.show_close_dialog && ctx.input(|i| i.key_pressed(egui::Key::Escape));

    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("app_override_scrim"))
        .order(Order::Tooltip)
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
        .order(Order::Tooltip)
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
