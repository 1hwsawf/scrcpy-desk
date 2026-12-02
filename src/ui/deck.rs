use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::adb::{ConnectionKind, DeviceInfo, DeviceState, KeyAction};
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::config::{LaunchMode, VirtualDisplayPreset};
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, remote_key_button, sliding_mode_switch, status_pill,
    studio_button, studio_button_sized, studio_text_edit, studio_toggle, tool_tile_button,
    ButtonVariant,
};

pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    // Missing binary warning banner
    if app.adb_error.is_some() || app.scrcpy_error.is_some() {
        Frame::new()
            .fill(p.warning_soft)
            .stroke(Stroke::new(1.0_f32, p.warning))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    draw_icon(ui.painter(), r, Icon::Warning, p.warning);
                    ui.label(
                        RichText::new("未检测到完整的 scrcpy / adb 组件，请保持便携包同级 scrcpy 文件夹完整，或在「运行日志」页指定路径。")
                            .size(12.5)
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_button(ui, p, "检查环境", None, ButtonVariant::Secondary, true).clicked() {
                            app.switch_tab(ActiveTab::Logs);
                        }
                    });
                });
            });
        ui.add_space(12.0);
    }

    // Active background operation indicator
    if let Some(busy) = &app.busy_label {
        Frame::new()
            .fill(p.accent_soft)
            .stroke(Stroke::new(1.0_f32, p.accent_border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(busy).size(12.5).strong().color(p.accent_text));
                });
            });
        ui.add_space(12.0);
    }

    let Some(device) = app.selected_device().cloned() else {
        render_empty_state(app, ui, p);
        return;
    };

    // Main 2-column Focus Deck Stage: Left Visual Hero (374px) + Right Control Deck (fluid)
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let gap = 20.0;
    let hero_w = 376.0_f32.min((total_w * 0.35).max(336.0));
    let deck_w = (total_w - hero_w - gap).max(480.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Left Column: Hero Preview & Launch Stage (explicit top-down layout!)
        ui.allocate_ui_with_layout(
            Vec2::new(hero_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(hero_w);
                render_hero_stage(app, ui, p, &device, hero_w, total_h);
            },
        );

        // Right Column: Scrollable Control Deck (explicit top-down layout!)
        ui.allocate_ui_with_layout(
            Vec2::new(deck_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(deck_w);
                egui::ScrollArea::vertical()
                    .id_salt("focus_deck_right_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(deck_w - 8.0);
                            ui.spacing_mut().item_spacing.y = 14.0;
                            render_virtual_display_panel(app, ui, p, &device, deck_w - 8.0);
                            render_tools_panel(app, ui, p, &device, deck_w - 8.0);
                            render_remote_and_serial_panel(app, ui, p, &device, deck_w - 8.0);
                        });
                    });
            },
        );
    });

    // Optional installed app picker modal for Virtual Display --start-app
    if app.show_app_picker {
        render_app_picker_modal(app, ui.ctx(), p, &device.serial);
    }
}

fn render_hero_stage(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    hero_w: f32,
    hero_h: f32,
) {
    let display_name = app.device_display_name(dev);
    let is_online = dev.state == DeviceState::Online;
    let is_running = app.is_device_mirroring(&dev.serial);
    let running_mode = app.device_running_mode(&dev.serial);
    let is_recording = app.scrcpy.is_recording(&dev.serial);
    let duration = app.scrcpy.session_duration_secs(&dev.serial);
    let is_editing = app.editing_alias_serial.as_deref() == Some(dev.serial.as_str());

    let mut trigger_launch: Option<(LaunchMode, bool)> = None;
    let mut trigger_stop = false;

    card_frame(p).inner_margin(Margin::same(22)).show(ui, |ui| {
        let inner_w = hero_w - 46.0;
        ui.set_width(inner_w);
        ui.set_min_height((hero_h - 46.0).max(520.0));
        ui.vertical(|ui| {
            ui.set_width(inner_w);

        // Top Title + Status Pill
        ui.horizontal(|ui| {
            if is_editing {
                let te = studio_text_edit(ui, p, &mut app.alias_draft, 160.0, "自定义设备备注");
                if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save_alias(app, &dev.serial);
                }
                if studio_button(ui, p, "保存", None, ButtonVariant::Primary, true).clicked() {
                    save_alias(app, &dev.serial);
                }
            } else {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&display_name)
                                .size(19.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        let (er, eresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        let ec = if eresp.hovered() { p.accent } else { p.text_muted };
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(er.center(), Vec2::splat(13.0)),
                            Icon::Edit,
                            ec,
                        );
                        if eresp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if eresp.on_hover_text("修改设备备注名").clicked() {
                            app.editing_alias_serial = Some(dev.serial.clone());
                            app.alias_draft = display_name.clone();
                        }
                    });
                    let conn_sub = match dev.connection {
                        ConnectionKind::Wifi => "无线调试已连接 · scrcpy v5.0.1",
                        ConnectionKind::Usb => "USB 高速连接 · scrcpy v5.0.1",
                    };
                    ui.label(RichText::new(conn_sub).size(12.0).color(p.text_muted));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if is_recording {
                        status_pill(ui, "录制中", p.danger, p.danger_soft, true);
                    } else if let Some(rm) = running_mode {
                        let lbl = if rm == LaunchMode::VirtualDisplay {
                            "虚拟屏运行中"
                        } else {
                            "主屏投屏中"
                        };
                        status_pill(ui, lbl, p.success, p.success_soft, true);
                    } else if dev.state == DeviceState::Unauthorized {
                        status_pill(ui, "等待授权", p.warning, p.warning_soft, true);
                    } else if app.config.launch_mode == LaunchMode::VirtualDisplay {
                        status_pill(ui, "虚拟屏模式", p.accent_text, p.accent_soft, false);
                    } else {
                        status_pill(ui, "主屏模式", p.success, p.success_soft, true);
                    }
                });
            }
        });

        ui.add_space(16.0);

        // Animated Morphing Device Preview Well (Smartphone <-> Virtual Desktop Monitor!)
        let well_w = ui.available_width();
        let well_h = 250.0;
        let (well_rect, _) = ui.allocate_exact_size(Vec2::new(well_w, well_h), Sense::hover());
        paint_animated_hero_preview(
            ui,
            p,
            well_rect,
            app.config.launch_mode,
            is_running,
            duration,
            dev,
            &app.config.virtual_display,
        );

        ui.add_space(16.0);

        // Sliding 2-way Mode Switcher (实体主屏 <-> 虚拟显示器)
        if sliding_mode_switch(ui, p, &mut app.config.launch_mode, ui.available_width()) {
            app.save_config();
        }

        ui.add_space(12.0);

        // Primary Giant CTA Button (Start / Stop)
        if is_running {
            let stop_lbl = if let Some(sec) = duration {
                format!("停止当前会话  ({:02}:{:02})", sec / 60, sec % 60)
            } else {
                "停止当前会话".to_string()
            };
            if studio_button_sized(
                ui,
                p,
                &stop_lbl,
                Some(Icon::Stop),
                ButtonVariant::Danger,
                true,
                Some(ui.available_width()),
                46.0,
            )
            .clicked()
            {
                trigger_stop = true;
            }
        } else {
            let cta_label = if app.config.launch_mode == LaunchMode::VirtualDisplay {
                "启动虚拟显示器投屏"
            } else {
                "启动实体主屏投屏"
            };
            let cta_icon = if app.config.launch_mode == LaunchMode::VirtualDisplay {
                Icon::Monitor
            } else {
                Icon::Play
            };
            if studio_button_sized(
                ui,
                p,
                cta_label,
                Some(cta_icon),
                ButtonVariant::Primary,
                is_online,
                Some(ui.available_width()),
                46.0,
            )
            .clicked()
            {
                trigger_launch = Some((app.config.launch_mode, false));
            }
        }

        if dev.state == DeviceState::Unauthorized {
            ui.add_space(8.0);
            ui.label(
                RichText::new("请在手机屏幕上勾选「一律允许 USB 调试」并点击确定")
                    .size(12.0)
                    .color(p.warning),
            );
        }

        ui.add_space(16.0);
        horizontal_divider(ui, p);
        ui.add_space(12.0);

        // Clean 3-column Spec Footer (System / Resolution / Battery — zero overlap!)
        let col_w = ui.available_width() / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            spec_metric_cell(
                ui,
                p,
                col_w,
                "系统版本",
                if dev.android_version.is_empty() {
                    "—"
                } else {
                    &dev.android_version
                },
                p.text_primary,
            );
            spec_metric_cell(
                ui,
                p,
                col_w,
                "设备分辨率",
                if dev.resolution.is_empty() {
                    "—"
                } else {
                    &dev.resolution
                },
                p.text_primary,
            );
            let (bat_txt, bat_color) = match dev.battery_level {
                Some(lvl) => {
                    let s = if dev.is_charging {
                        format!("{}% 充电", lvl)
                    } else {
                        format!("{}%", lvl)
                    };
                    let c = if lvl <= 20 { p.danger } else { p.success };
                    (s, c)
                }
                None => ("—".to_string(), p.text_muted),
            };
            spec_metric_cell(ui, p, col_w, "当前电量", &bat_txt, bat_color);
        });
        });
    });

    if let Some((mode, rec)) = trigger_launch {
        app.start_session(&dev.serial, mode, rec);
    }
    if trigger_stop {
        app.stop_mirror(&dev.serial);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_animated_hero_preview(
    ui: &mut Ui,
    p: &Palette,
    well_rect: Rect,
    mode: LaunchMode,
    is_running: bool,
    duration: Option<u64>,
    dev: &DeviceInfo,
    vd: &crate::config::VirtualDisplayOptions,
) {
    let painter = ui.painter();

    // Soft preview well background
    painter.rect(
        well_rect,
        CornerRadius::same(14),
        p.surface_subtle,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    // Smooth morph factor: 0.0 = vertical Smartphone, 1.0 = widescreen Virtual Monitor
    let target = if mode == LaunchMode::VirtualDisplay { 1.0 } else { 0.0 };
    let t = ui
        .ctx()
        .animate_value_with_time(ui.id().with("hero_morph_t"), target, 0.28);

    // Subtle breathing halo when live mirroring is active
    let time = ui.input(|i| i.time) as f32;
    let pulse = if is_running {
        0.5 + 0.5 * (time * 3.0).sin()
    } else {
        0.0
    };

    // Interpolated frame size
    let frame_w = egui::lerp(110.0..=258.0, t);
    let frame_h = egui::lerp(186.0..=148.0, t);
    let frame_y_offset = egui::lerp(-8.0..=-14.0, t);
    let frame_center = Pos2::new(well_rect.center().x, well_rect.center().y + frame_y_offset);
    let device_rect = Rect::from_center_size(frame_center, Vec2::new(frame_w, frame_h));

    // Ambient glow ring if running
    if is_running {
        let halo_rect = device_rect.expand(4.0 + pulse * 4.0);
        let alpha = (35.0 + pulse * 45.0) as u8;
        let halo_color = Color32::from_rgba_unmultiplied(
            p.accent.r(),
            p.accent.g(),
            p.accent.b(),
            alpha,
        );
        painter.rect_stroke(
            halo_rect,
            CornerRadius::same(18),
            Stroke::new(2.0_f32, halo_color),
            StrokeKind::Outside,
        );
    }

    // Device chassis & dark glass screen
    let bezel_color = if p.is_dark {
        Color32::from_rgb(0x33, 0x41, 0x55)
    } else {
        Color32::from_rgb(0x1E, 0x29, 0x3B)
    };
    let screen_bg = Color32::from_rgb(0x0F, 0x17, 0x2A);
    let corner_r = egui::lerp(18.0..=12.0, t) as u8;

    painter.rect(
        device_rect,
        CornerRadius::same(corner_r),
        screen_bg,
        Stroke::new(3.5_f32, bezel_color),
        StrokeKind::Inside,
    );

    // Monitor stand smoothly fades in as t -> 1.0
    if t > 0.15 {
        let stand_alpha = (((t - 0.15) / 0.85).clamp(0.0, 1.0) * 255.0) as u8;
        let stand_color = if p.is_dark {
            Color32::from_rgba_unmultiplied(71, 85, 105, stand_alpha)
        } else {
            Color32::from_rgba_unmultiplied(148, 163, 184, stand_alpha)
        };
        let neck = Rect::from_center_size(
            Pos2::new(frame_center.x, device_rect.bottom() + 7.0),
            Vec2::new(14.0, 12.0),
        );
        painter.rect_filled(neck, CornerRadius::same(2), stand_color);
        let base = Rect::from_center_size(
            Pos2::new(frame_center.x, device_rect.bottom() + 14.0),
            Vec2::new(62.0 * t, 6.0),
        );
        painter.rect_filled(base, CornerRadius::same(3), stand_color);
    }

    // Inside screen graphics
    let inner = device_rect.shrink(9.0);
    if t < 0.5 {
        // Smartphone interior
        let alpha = ((1.0 - t * 2.0).clamp(0.0, 1.0) * 255.0) as u8;
        let fg = Color32::from_rgba_unmultiplied(226, 232, 240, alpha);
        let muted = Color32::from_rgba_unmultiplied(148, 163, 184, alpha);
        let tile_bg = Color32::from_rgba_unmultiplied(59, 130, 246, (alpha as f32 * 0.24) as u8);

        // Camera punch-hole
        painter.circle_filled(Pos2::new(inner.center().x, inner.top() + 5.0), 2.8, bezel_color);

        // Minimalist status card inside phone screen
        let card = Rect::from_center_size(
            Pos2::new(inner.center().x, inner.center().y - 6.0),
            Vec2::new(inner.width() - 12.0, 52.0),
        );
        painter.rect_filled(card, CornerRadius::same(8), tile_bg);
        let mid_txt = if is_running { "主屏镜像中" } else { "实体主屏" };
        painter.text(
            Pos2::new(card.center().x, card.center().y - 8.0),
            Align2::CENTER_CENTER,
            mid_txt,
            FontId::proportional(11.5),
            fg,
        );
        let sub_txt = if !dev.resolution.is_empty() {
            dev.resolution.as_str()
        } else {
            "低延迟投屏"
        };
        painter.text(
            Pos2::new(card.center().x, card.center().y + 10.0),
            Align2::CENTER_CENTER,
            sub_txt,
            FontId::monospace(9.5),
            muted,
        );

        // Home gesture pill
        let bar = Rect::from_center_size(
            Pos2::new(inner.center().x, inner.bottom() - 4.0),
            Vec2::new(34.0, 3.0),
        );
        painter.rect_filled(bar, CornerRadius::same(2), muted);
    } else {
        // Virtual Desktop Monitor interior
        let alpha = (((t - 0.5) * 2.0).clamp(0.0, 1.0) * 255.0) as u8;
        let fg = Color32::from_rgba_unmultiplied(226, 232, 240, alpha);
        let muted = Color32::from_rgba_unmultiplied(148, 163, 184, alpha);
        let accent_tile = Color32::from_rgba_unmultiplied(59, 130, 246, (alpha as f32 * 0.24) as u8);
        let accent_stroke = Color32::from_rgba_unmultiplied(96, 165, 250, (alpha as f32 * 0.55) as u8);

        // Top virtual status bar
        let spec_str = vd
            .preset
            .scrcpy_spec(vd.custom_width, vd.custom_height, vd.custom_dpi)
            .unwrap_or_else(|| "Native".to_string());
        painter.text(
            Pos2::new(inner.left() + 4.0, inner.top() + 7.0),
            Align2::LEFT_CENTER,
            format!("Virtual Display · {}", spec_str),
            FontId::monospace(9.5),
            muted,
        );
        let flex_tag = if vd.flex_display { "Flex" } else { "Fixed" };
        painter.text(
            Pos2::new(inner.right() - 4.0, inner.top() + 7.0),
            Align2::RIGHT_CENTER,
            flex_tag,
            FontId::monospace(9.5),
            Color32::from_rgba_unmultiplied(147, 197, 253, alpha),
        );

        // 3 Crisp floating desktop tiles
        let labels = ["独立桌面", "自由多窗", "本地输入法"];
        let tile_w = 64.0;
        let tile_h = 46.0;
        let spacing = 10.0;
        let total_tiles_w = tile_w * 3.0 + spacing * 2.0;
        let start_x = inner.center().x - total_tiles_w * 0.5;
        for (idx, lbl) in labels.iter().enumerate() {
            let tr = Rect::from_min_size(
                Pos2::new(start_x + idx as f32 * (tile_w + spacing), inner.center().y - 20.0),
                Vec2::new(tile_w, tile_h),
            );
            painter.rect(
                tr,
                CornerRadius::same(9),
                accent_tile,
                Stroke::new(1.0_f32, accent_stroke),
                StrokeKind::Inside,
            );
            painter.text(tr.center(), Align2::CENTER_CENTER, *lbl, FontId::proportional(10.5), fg);
        }

        // Bottom virtual status bar
        let app_hint = if vd.start_app.trim().is_empty() {
            "启动默认桌面"
        } else {
            vd.start_app.trim()
        };
        painter.text(
            Pos2::new(inner.left() + 4.0, inner.bottom() - 6.0),
            Align2::LEFT_CENTER,
            app_hint,
            FontId::proportional(9.5),
            muted,
        );
        if let Some(sec) = duration {
            painter.text(
                Pos2::new(inner.right() - 4.0, inner.bottom() - 6.0),
                Align2::RIGHT_CENTER,
                format!("LIVE {:02}:{:02}", sec / 60, sec % 60),
                FontId::monospace(9.5),
                Color32::from_rgba_unmultiplied(52, 211, 153, alpha),
            );
        }
    }

    // Bottom caption inside well
    let caption = if mode == LaunchMode::VirtualDisplay {
        "独立虚拟副屏 · 可独立运行应用而不打扰手机主屏"
    } else {
        "直接镜像手机当前画面 · 键鼠低延迟双向控制"
    };
    painter.text(
        Pos2::new(well_rect.center().x, well_rect.bottom() - 16.0),
        Align2::CENTER_CENTER,
        caption,
        FontId::proportional(11.5),
        p.text_muted,
    );
}

fn render_virtual_display_panel(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    deck_w: f32,
) {
    let mut dirty = false;
    let is_vd_mode = app.config.launch_mode == LaunchMode::VirtualDisplay;

    card_frame(p).show(ui, |ui| {
        ui.set_width(deck_w - 38.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 12.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("虚拟显示器参数")
                        .size(15.0)
                        .strong()
                        .color(p.text_primary),
                );
                if is_vd_mode {
                    status_pill(ui, "已启用", p.accent_text, p.accent_soft, true);
                } else {
                    status_pill(ui, "切至虚拟显示器模式生效", p.text_muted, p.surface_subtle, false);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !is_vd_mode
                        && studio_button(ui, p, "切换为虚拟屏", Some(Icon::Monitor), ButtonVariant::Subtle, true).clicked()
                    {
                        app.config.launch_mode = LaunchMode::VirtualDisplay;
                        dirty = true;
                    }
                });
            });

            // 4 Preset Cards (zero-overlap clean grid, each button has independent Sense::click())
            let presets = [
                VirtualDisplayPreset::Desktop1080p,
                VirtualDisplayPreset::Compact1280,
                VirtualDisplayPreset::Portrait1080,
                VirtualDisplayPreset::NativeMatch,
            ];
            let gap = 9.0;
            let tile_w = ((ui.available_width() - gap * 3.0) / 4.0).max(115.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for preset in presets {
                    let selected = app.config.virtual_display.preset == preset;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tile_w, 54.0), Sense::click());
                    let hover_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("hov"), resp.hovered());
                    let lerp_c = |a: Color32, b: Color32, t: f32| -> Color32 {
                        egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t).into()
                    };

                    let (bg, border, title_fg) = if selected {
                        (p.accent_soft, p.accent_border, p.accent_text)
                    } else {
                        (
                            lerp_c(p.surface_subtle, p.surface_hover, hover_t),
                            lerp_c(p.border, p.border_strong, hover_t),
                            p.text_primary,
                        )
                    };
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(11),
                        bg,
                        Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 12.0, rect.top() + 18.0),
                        Align2::LEFT_CENTER,
                        preset.title(),
                        FontId::proportional(13.0),
                        title_fg,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 12.0, rect.top() + 37.0),
                        Align2::LEFT_CENTER,
                        preset.spec_label(),
                        FontId::proportional(11.0),
                        p.text_muted,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        app.config.virtual_display.preset = preset;
                        app.config.launch_mode = LaunchMode::VirtualDisplay;
                        dirty = true;
                    }
                }
            });

            // 2-column behavior toggles
            let half_gap = 10.0;
            let half_w = ((ui.available_width() - half_gap) * 0.5).max(200.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = half_gap;
                if option_pill_toggle(
                    ui,
                    p,
                    half_w,
                    "窗口拖拽自适应拉伸 (--flex-display)",
                    &mut app.config.virtual_display.flex_display,
                ) {
                    dirty = true;
                }
                if option_pill_toggle(
                    ui,
                    p,
                    half_w,
                    "输入法在虚拟屏内显示 (IME local)",
                    &mut app.config.virtual_display.ime_local,
                ) {
                    dirty = true;
                }
            });

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = half_gap;
                if option_pill_toggle(
                    ui,
                    p,
                    half_w,
                    "关闭后将应用保留回手机主屏",
                    &mut app.config.virtual_display.keep_content_on_close,
                ) {
                    dirty = true;
                }
                if option_pill_toggle(
                    ui,
                    p,
                    half_w,
                    "隐藏虚拟屏系统装饰栏 (适配异常桌面)",
                    &mut app.config.virtual_display.no_system_decorations,
                ) {
                    dirty = true;
                }
            });

            // Optional Start App selector row
            ui.horizontal(|ui| {
                ui.label(RichText::new("启动应用 (--start-app)").size(12.5).color(p.text_secondary));
                let input_w = (ui.available_width() - 235.0).max(150.0);
                if studio_text_edit(
                    ui,
                    p,
                    &mut app.config.virtual_display.start_app,
                    input_w,
                    "留空打开虚拟桌面，或填包名如 com.android.settings",
                )
                .changed()
                {
                    dirty = true;
                }
                if !app.config.virtual_display.start_app.is_empty()
                    && studio_button(ui, p, "清空", None, ButtonVariant::Subtle, true).clicked()
                {
                    app.config.virtual_display.start_app.clear();
                    dirty = true;
                }
                if studio_button(
                    ui,
                    p,
                    "选择应用",
                    Some(Icon::Package),
                    ButtonVariant::Secondary,
                    dev.state == DeviceState::Online,
                )
                .clicked()
                {
                    app.show_app_picker = true;
                    if !app.device_packages.contains_key(&dev.serial) {
                        app.fetch_installed_packages(&dev.serial);
                    }
                }
            });
        });
    });

    if dirty {
        app.save_config();
    }
}

fn option_pill_toggle(ui: &mut Ui, p: &Palette, width: f32, label: &str, value: &mut bool) -> bool {
    let mut changed = false;
    Frame::new()
        .fill(p.surface_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(12.0).color(p.text_primary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if studio_toggle(ui, p, value).changed() {
                        changed = true;
                    }
                });
            });
        });
    changed
}

fn render_tools_panel(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    deck_w: f32,
) {
    let is_online = dev.state == DeviceState::Online;
    let is_running = app.is_device_mirroring(&dev.serial);
    let display_name = app.device_display_name(dev);

    enum ToolAct {
        RecordLaunch,
        Screenshot,
        InstallApk,
        PushFile,
        OpenFolder,
        UsbToWifi,
    }
    let mut action = None;

    card_frame(p).show(ui, |ui| {
        ui.set_width(deck_w - 38.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("常用操作与文件传输")
                        .size(15.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("支持直接拖拽 .apk 或任意文件到主窗口")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });
            });

            let cols = if dev.connection == ConnectionKind::Usb { 6 } else { 5 };
            let gap = 9.0;
            let tile_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).max(88.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                if tool_tile_button(ui, p, Icon::Record, "录屏启动", tile_w, is_online && !is_running).clicked() {
                    action = Some(ToolAct::RecordLaunch);
                }
                if tool_tile_button(ui, p, Icon::Camera, "快速截屏", tile_w, is_online).clicked() {
                    action = Some(ToolAct::Screenshot);
                }
                if tool_tile_button(ui, p, Icon::Package, "安装 APK", tile_w, is_online).clicked() {
                    action = Some(ToolAct::InstallApk);
                }
                if tool_tile_button(ui, p, Icon::Upload, "推送文件", tile_w, is_online).clicked() {
                    action = Some(ToolAct::PushFile);
                }
                if tool_tile_button(ui, p, Icon::Folder, "截图目录", tile_w, true).clicked() {
                    action = Some(ToolAct::OpenFolder);
                }
                if dev.connection == ConnectionKind::Usb
                    && tool_tile_button(ui, p, Icon::Wifi, "USB转无线", tile_w, is_online).clicked()
                {
                    action = Some(ToolAct::UsbToWifi);
                }
            });
        });
    });

    if let Some(act) = action {
        match act {
            ToolAct::RecordLaunch => app.start_session(&dev.serial, app.config.launch_mode, true),
            ToolAct::Screenshot => app.take_screenshot(&dev.serial),
            ToolAct::InstallApk => app.pick_and_install_apk(&dev.serial),
            ToolAct::PushFile => app.pick_and_push_file(&dev.serial),
            ToolAct::OpenFolder => app.open_capture_folder(),
            ToolAct::UsbToWifi => app.switch_usb_to_wifi(&dev.serial, &display_name),
        }
    }
}

fn render_remote_and_serial_panel(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    dev: &DeviceInfo,
    deck_w: f32,
) {
    let is_online = dev.state == DeviceState::Online;
    let mut key_act: Option<(KeyAction, &'static str)> = None;
    let mut trigger_disconnect = false;
    let mut trigger_copy_serial = false;

    card_frame(p).show(ui, |ui| {
        ui.set_width(deck_w - 38.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 12.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("硬件按键遥控")
                        .size(15.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("点击即生效，无需打开投屏窗口也可操控")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                });
            });

            let keys = [
                (Icon::Back, "返回", KeyAction::Back),
                (Icon::Home, "主页", KeyAction::Home),
                (Icon::Recents, "任务", KeyAction::Recents),
                (Icon::Power, "电源", KeyAction::Power),
                (Icon::VolDown, "音量-", KeyAction::VolumeDown),
                (Icon::VolUp, "音量+", KeyAction::VolumeUp),
                (Icon::Bell, "通知", KeyAction::ExpandNotifications),
                (Icon::Rotate, "横屏", KeyAction::RotateLandscape),
            ];
            let gap = 8.0;
            let key_w = ((ui.available_width() - gap * 7.0) / 8.0).max(58.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (ic, label, act) in keys {
                    if remote_key_button(ui, p, ic, label, key_w, is_online).clicked() {
                        key_act = Some((act, label));
                    }
                }
            });

            // Dedicated full-width Serial Footer (Zero truncation for 41-char wireless mDNS serials!)
            Frame::new()
                .fill(p.surface_subtle)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("完整序列号").size(11.5).color(p.text_muted));
                        ui.label(
                            RichText::new(&dev.serial)
                                .monospace()
                                .size(11.5)
                                .color(p.text_primary),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if dev.connection == ConnectionKind::Wifi
                                && studio_button(ui, p, "断开无线", Some(Icon::Unplug), ButtonVariant::Danger, true).clicked()
                            {
                                trigger_disconnect = true;
                            }
                            if studio_button(ui, p, "复制", Some(Icon::Copy), ButtonVariant::Secondary, true).clicked() {
                                trigger_copy_serial = true;
                            }
                        });
                    });
                });
        });
    });

    if let Some((act, label)) = key_act {
        app.send_key_action(&dev.serial, act, label);
    }
    if trigger_copy_serial {
        ui.ctx().copy_text(dev.serial.clone());
        app.push_toast(LogLevel::Info, "已复制完整设备序列号", None);
    }
    if trigger_disconnect {
        app.disconnect_wireless(&dev.serial);
    }
}

fn render_app_picker_modal(
    app: &mut ScrcpyDeskApp,
    ctx: &egui::Context,
    p: &Palette,
    serial: &str,
) {
    let mut open = app.show_app_picker;
    let mut chosen_pkg: Option<String> = None;
    let mut trigger_reload = false;

    egui::Window::new("选择虚拟显示器启动应用 (--start-app)")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(480.0, 420.0))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;

                ui.horizontal(|ui| {
                    studio_text_edit(ui, p, &mut app.app_search_filter, 320.0, "搜索包名，如 settings / tencent / bili");
                    if studio_button(
                        ui,
                        p,
                        if app.loading_packages { "读取中…" } else { "重新读取" },
                        Some(Icon::Refresh),
                        ButtonVariant::Secondary,
                        !app.loading_packages,
                    )
                    .clicked()
                    {
                        trigger_reload = true;
                    }
                });

                // Quick common presets
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for &(label, pkg) in &[
                        ("默认桌面（留空）", ""),
                        ("系统设置", "com.android.settings"),
                        ("微信", "com.tencent.mm"),
                        ("哔哩哔哩", "tv.danmaku.bili"),
                        ("Chrome", "com.android.chrome"),
                    ] {
                        if studio_button(ui, p, label, None, ButtonVariant::Subtle, true).clicked() {
                            chosen_pkg = Some(pkg.to_string());
                        }
                    }
                });

                horizontal_divider(ui, p);

                let filter = app.app_search_filter.trim().to_ascii_lowercase();
                let pkgs = app
                    .device_packages
                    .get(serial)
                    .cloned()
                    .unwrap_or_default();

                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if app.loading_packages {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("正在从手机读取已安装应用列表…").color(p.text_secondary));
                            });
                        } else if pkgs.is_empty() {
                            ui.label(
                                RichText::new("暂未读取到第三方应用列表，可点击上方「重新读取」或直接选择常用应用。")
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
                        } else {
                            for pkg in pkgs {
                                if !filter.is_empty() && !pkg.to_ascii_lowercase().contains(&filter) {
                                    continue;
                                }
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 30.0),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.painter().rect_filled(rect, CornerRadius::same(7), p.accent_soft);
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                ui.painter().text(
                                    Pos2::new(rect.left() + 10.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &pkg,
                                    FontId::monospace(12.0),
                                    if resp.hovered() { p.accent_text } else { p.text_primary },
                                );
                                if resp.clicked() {
                                    chosen_pkg = Some(pkg);
                                }
                            }
                        }
                    });
            });
        });

    app.show_app_picker = open;
    if trigger_reload {
        app.fetch_installed_packages(serial);
    }
    if let Some(pkg) = chosen_pkg {
        app.config.virtual_display.start_app = pkg;
        app.config.launch_mode = LaunchMode::VirtualDisplay;
        app.save_config();
        app.show_app_picker = false;
    }
}

fn save_alias(app: &mut ScrcpyDeskApp, serial: &str) {
    let draft = app.alias_draft.trim().to_string();
    if draft.is_empty() {
        app.config.device_aliases.remove(serial);
    } else {
        app.config.device_aliases.insert(serial.to_string(), draft);
    }
    app.editing_alias_serial = None;
    app.save_config();
}

fn spec_metric_cell(ui: &mut Ui, p: &Palette, width: f32, key: &str, value: &str, val_color: Color32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 40.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(key).size(11.0).color(p.text_muted));
            ui.label(RichText::new(value).size(13.0).strong().color(val_color));
        },
    );
}

fn render_empty_state(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    ui.add_space(34.0);
    let max_w = 560.0_f32.min(ui.available_width());
    let side_pad = ((ui.available_width() - max_w) * 0.5).max(0.0);

    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.allocate_ui(Vec2::new(max_w, 0.0), |ui| {
            card_frame(p).inner_margin(Margin::same(30)).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let (ic_rect, _) = ui.allocate_exact_size(Vec2::splat(58.0), Sense::hover());
                    ui.painter().rect_filled(ic_rect, CornerRadius::same(16), p.accent_soft);
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(ic_rect.center(), Vec2::splat(28.0)),
                        Icon::Smartphone,
                        p.accent,
                    );

                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("暂未检测到已连接的 Android 设备")
                            .size(18.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("插上 USB 数据线或通过顶栏「+ 无线连接」配对后，设备将自动出现")
                            .size(12.5)
                            .color(p.text_secondary),
                    );
                });

                ui.add_space(18.0);
                horizontal_divider(ui, p);
                ui.add_space(16.0);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 9.0;
                    step_item(ui, p, "1", "手机进入「设置 → 关于手机」连续点击版本号 7 次开启开发者选项");
                    step_item(ui, p, "2", "在「开发者选项」中开启「USB 调试」或「无线调试」（小米需开安全设置）");
                    step_item(ui, p, "3", "支持镜像实体主屏，或一键创建独立虚拟显示器（Virtual Display）");
                });

                ui.add_space(22.0);
                ui.horizontal(|ui| {
                    let inner_w = ui.available_width();
                    ui.add_space(((inner_w - 246.0) * 0.5).max(0.0));
                    if studio_button(ui, p, "无线连接设备", Some(Icon::Wifi), ButtonVariant::Primary, true).clicked() {
                        app.switch_tab(ActiveTab::Wireless);
                    }
                    if studio_button(ui, p, "立即重新扫描", Some(Icon::Refresh), ButtonVariant::Secondary, !app.is_refreshing).clicked() {
                        app.refresh_devices();
                    }
                });
            });
        });
    });
}

fn step_item(ui: &mut Ui, p: &Palette, num: &str, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 10.0, p.accent_soft);
        let galley = ui
            .painter()
            .layout_no_wrap(num.to_string(), FontId::proportional(11.5), p.accent_text);
        ui.painter()
            .galley(rect.center() - galley.size() * 0.5, galley, p.accent_text);
        ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
    });
}
