use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui, Vec2};

use crate::app::{LogLevel, ScrcpyDeskApp};
use crate::config::{FrameGenMode, MirrorOptions, MirrorPreset};
use crate::scrcpy;
use crate::ui::icons::Icon;
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, page_header, segmented_chip, setting_toggle_row, status_pill,
    studio_button, studio_text_edit, subtle_card_frame, ButtonVariant,
};

pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let mut reset_defaults = false;
    let subtitle = format!(
        "当前显示器最高刷新率：{} Hz · 默认不限制投屏帧率 · 所有修改自动保存",
        app.monitor_max_fps
    );
    page_header(ui, p, "高级画质与帧生成参数", &subtitle, |ui| {
        if studio_button(ui, p, "恢复默认", Some(Icon::Refresh), ButtonVariant::Secondary, true).clicked() {
            reset_defaults = true;
        }
    });

    if reset_defaults {
        app.config.mirror = MirrorOptions::default();
        app.save_config();
        app.push_toast(LogLevel::Info, "已恢复默认画质参数（不限帧率 + 安全防锁屏配置）", None);
    }

    let mut dirty = false;

    egui::ScrollArea::vertical()
        .id_salt("preferences_scroll_v3")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;

            // Preset Strip
            let presets = [
                MirrorPreset::HighQuality,
                MirrorPreset::Balanced,
                MirrorPreset::LowLatency,
                MirrorPreset::AudioOnly,
                MirrorPreset::Custom,
            ];
            let gap = 10.0;
            let card_w = ((ui.available_width() - gap * 4.0) / 5.0).max(115.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for preset in presets {
                    let selected = app.config.mirror.preset == preset;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 56.0), Sense::click());
                    let bg = if selected {
                        p.accent_soft
                    } else if resp.hovered() {
                        p.surface_hover
                    } else {
                        p.surface
                    };
                    let border = if selected {
                        p.accent_border
                    } else if resp.hovered() {
                        p.border_strong
                    } else {
                        p.border
                    };
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(11),
                        bg,
                        Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        egui::Pos2::new(rect.left() + 12.0, rect.top() + 19.0),
                        egui::Align2::LEFT_CENTER,
                        preset.label(),
                        egui::FontId::proportional(13.0),
                        if selected { p.accent_text } else { p.text_primary },
                    );
                    ui.painter().text(
                        egui::Pos2::new(rect.left() + 12.0, rect.top() + 39.0),
                        egui::Align2::LEFT_CENTER,
                        preset.description(),
                        egui::FontId::proportional(11.0),
                        p.text_muted,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !selected {
                        app.config.mirror.apply_preset(preset);
                        dirty = true;
                    }
                }
            });

            // Highlighted Frame Rate & Frame Generation Card
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.4_f32, p.accent_border))
                .corner_radius(CornerRadius::same(15))
                .inner_margin(Margin::same(16))
                .shadow(p.card_shadow)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("刷新率与帧生成（Frame Generation）")
                                    .size(15.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            status_pill(
                                ui,
                                &format!("显示器最大 {}Hz", app.monitor_max_fps),
                                p.success,
                                p.success_soft,
                                true,
                            );
                            status_pill(ui, "默认不限制帧率", p.accent_text, p.accent_soft, false);
                        });

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                            ui.label(RichText::new("帧率上限").size(12.5).color(p.text_secondary));
                            let max_lbl = format!("不限制（显示器最大 {}Hz）", app.monitor_max_fps);
                            if segmented_chip(ui, p, &max_lbl, app.config.mirror.max_fps == 0).clicked() {
                                app.config.mirror.max_fps = 0;
                                dirty = true;
                            }
                            for &(fps, lbl) in &[
                                (60, "60 FPS"),
                                (90, "90 FPS"),
                                (120, "120 FPS"),
                                (144, "144 FPS"),
                                (240, "240 FPS"),
                            ] {
                                if segmented_chip(ui, p, lbl, app.config.mirror.max_fps == fps).clicked() {
                                    app.config.mirror.max_fps = fps;
                                    app.config.mirror.preset = MirrorPreset::Custom;
                                    dirty = true;
                                }
                            }
                        });

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                            ui.label(RichText::new("帧生成 / 平滑补帧模式").size(12.5).color(p.text_secondary));
                            for mode in [
                                FrameGenMode::Off,
                                FrameGenMode::Double2x,
                                FrameGenMode::MatchDisplay,
                                FrameGenMode::ZeroLatency,
                            ] {
                                if segmented_chip(ui, p, mode.label(), app.config.mirror.frame_gen_mode == mode).clicked() {
                                    app.config.mirror.frame_gen_mode = mode;
                                    dirty = true;
                                }
                            }
                        });

                        ui.label(
                            RichText::new("开启后自动使用 D3D12 低延迟硬件管线与 0ms 零缓冲，适配显卡驱动倍帧（AFMF / Smooth Motion）及高刷显示器原生满帧输出。")
                                .size(11.5)
                                .color(p.text_muted),
                        );
                    });
                });

            // 2-Column Detailed Video/Render & System/Window Cards
            let col_gap = 16.0;
            let col_w = ((ui.available_width() - col_gap) * 0.5).max(300.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;

                // Left Column: Detailed Video Encoding, Rendering & Audio
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(col_w);
                        ui.spacing_mut().item_spacing.y = 14.0;

                        card_frame(p).show(ui, |ui| {
                            ui.set_width(col_w - 38.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 10.0;
                                ui.label(RichText::new("视频编解码与渲染管线").size(15.0).strong().color(p.text_primary));

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "仅传输音频（关闭视频流）",
                                    "不解码视频，仅将手机声音转发到电脑",
                                    &mut app.config.mirror.no_video,
                                ) {
                                    app.config.mirror.preset = MirrorPreset::Custom;
                                    dirty = true;
                                }

                                ui.add_enabled_ui(!app.config.mirror.no_video, |ui| {
                                    ui.spacing_mut().item_spacing.y = 9.0;

                                    ui.label(RichText::new("分辨率限制").size(12.0).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(val, lbl) in &[(0, "原始"), (2160, "2160"), (1920, "1920"), (1600, "1600"), (1280, "1280"), (960, "960")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.max_size == val).clicked() {
                                                app.config.mirror.max_size = val;
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                    });

                                    ui.label(RichText::new("视频码率").size(12.0).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(mbps, lbl) in &[(4, "4M"), (8, "8M"), (12, "12M"), (16, "16M"), (24, "24M"), (32, "32M")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.video_bit_rate_mbps == mbps).clicked() {
                                                app.config.mirror.video_bit_rate_mbps = mbps;
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                    });

                                    ui.label(RichText::new("视频编码器 / 硬件解码 (--hwdec)").size(12.0).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(c, lbl) in &[("h264", "H.264"), ("h265", "H.265"), ("av1", "AV1")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.video_codec == c).clicked() {
                                                app.config.mirror.video_codec = c.to_string();
                                                dirty = true;
                                            }
                                        }
                                        ui.add_space(4.0);
                                        for &(h, lbl) in &[("auto", "自动硬解"), ("d3d11va", "D3D11VA"), ("dxva2", "DXVA2"), ("none", "软解")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.hwdec == h).clicked() {
                                                app.config.mirror.hwdec = h.to_string();
                                                dirty = true;
                                            }
                                        }
                                    });

                                    ui.label(RichText::new("渲染驱动 (--render-driver) 与缓冲").size(12.0).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(d, lbl) in &[("direct3d12", "D3D12"), ("direct3d11", "D3D11"), ("vulkan", "Vulkan"), ("opengl", "OpenGL"), ("auto", "自动")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.render_driver == d).clicked() {
                                                app.config.mirror.render_driver = d.to_string();
                                                dirty = true;
                                            }
                                        }
                                        ui.add_space(4.0);
                                        for &(ms, lbl) in &[(0, "0ms"), (20, "20ms"), (50, "50ms")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.video_buffer_ms == ms).clicked() {
                                                app.config.mirror.video_buffer_ms = ms;
                                                dirty = true;
                                            }
                                        }
                                    });

                                    ui.label(RichText::new("画面旋转方向 (--orientation)").size(12.0).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(o, lbl) in &[("auto", "自动"), ("0", "0°"), ("90", "90°"), ("180", "180°"), ("270", "270°")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.orientation == o).clicked() {
                                                app.config.mirror.orientation = o.to_string();
                                                dirty = true;
                                            }
                                        }
                                    });
                                });
                            });
                        });

                        // Audio Card
                        card_frame(p).show(ui, |ui| {
                            ui.set_width(col_w - 38.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 10.0;
                                ui.label(RichText::new("音频源与编码").size(15.0).strong().color(p.text_primary));
                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "启用音频转发",
                                    "Android 11 及以上设备支持低延迟系统音频转发",
                                    &mut app.config.mirror.enable_audio,
                                ) {
                                    dirty = true;
                                }
                                ui.add_enabled_ui(app.config.mirror.enable_audio, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(s, lbl) in &[("output", "系统声音"), ("playback", "应用回环"), ("mic", "麦克风")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.audio_source == s).clicked() {
                                                app.config.mirror.audio_source = s.to_string();
                                                dirty = true;
                                            }
                                        }
                                        ui.add_space(4.0);
                                        for &(c, lbl) in &[("opus", "Opus"), ("aac", "AAC"), ("flac", "FLAC")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.audio_codec == c).clicked() {
                                                app.config.mirror.audio_codec = c.to_string();
                                                dirty = true;
                                            }
                                        }
                                        for &(kbps, lbl) in &[(128, "128K"), (192, "192K"), (256, "256K")] {
                                            if segmented_chip(ui, p, lbl, app.config.mirror.audio_bit_rate_kbps == kbps).clicked() {
                                                app.config.mirror.audio_bit_rate_kbps = kbps;
                                                dirty = true;
                                            }
                                        }
                                    });
                                });
                            });
                        });
                    },
                );

                // Right Column: Power/Anti-Sleep, Notifications, Preview & Window Behavior
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(col_w);
                        card_frame(p).show(ui, |ui| {
                            ui.set_width(col_w - 38.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 9.0;
                                ui.label(RichText::new("防休眠、通知与窗口行为").size(15.0).strong().color(p.text_primary));

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "使用时强制禁止电脑休眠与关闭屏幕",
                                    "调用 Windows 原生 SetThreadExecutionState API + --disable-screensaver",
                                    &mut app.config.mirror.prevent_pc_sleep,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "电脑接收手机通知（点击直达虚拟屏）",
                                    "收到新消息时弹出系统通知，点击后直接用虚拟显示器打开对应 App",
                                    &mut app.config.notifications_enabled,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "实体主屏 10 秒实时截屏预览",
                                    "主界面每 10 秒后台刷新一次当前手机画面（投屏运行时自动暂停）",
                                    &mut app.config.live_preview_enabled,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "窗口始终置顶",
                                    "保持投屏窗口悬浮在其它桌面窗口之上",
                                    &mut app.config.mirror.always_on_top,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "无边框纯净窗口 / 全屏模式",
                                    "隐藏系统标题栏获得沉浸视野",
                                    &mut app.config.mirror.window_borderless,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "显示屏幕触摸点",
                                    "录制演示时在画面上显示点击圆点反馈",
                                    &mut app.config.mirror.show_touches,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "投屏时关闭手机屏幕（慎用）",
                                    "部分小米/澎湃OS机型开启后可能引起锁屏异常，默认已关闭",
                                    &mut app.config.mirror.turn_screen_off,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "保持手机常亮（慎用）",
                                    "部分机型无线调试下修改常亮标志可能影响锁屏解锁，默认已关闭",
                                    &mut app.config.mirror.stay_awake,
                                ) {
                                    dirty = true;
                                }
                                horizontal_divider(ui, p);

                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("录屏格式").size(12.5).color(p.text_secondary));
                                    for &(fmt, lbl) in &[("mp4", "MP4"), ("mkv", "MKV")] {
                                        if segmented_chip(ui, p, lbl, app.config.mirror.record_format == fmt).clicked() {
                                            app.config.mirror.record_format = fmt.to_string();
                                            dirty = true;
                                        }
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if studio_text_edit(
                                            ui,
                                            p,
                                            &mut app.config.mirror.custom_window_title,
                                            160.0,
                                            "自定义窗口标题（选填）",
                                        )
                                        .changed()
                                        {
                                            dirty = true;
                                        }
                                    });
                                });
                            });
                        });
                    },
                );
            });

            // Live CLI Preview
            let preview = scrcpy::format_command_preview(
                app.config.launch_mode,
                &app.config.mirror,
                &app.config.virtual_display,
            );
            subtle_card_frame(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("参数预览").size(11.5).strong().color(p.text_muted));
                    ui.label(RichText::new(&preview).monospace().size(11.5).color(p.text_secondary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_button(ui, p, "复制命令", Some(Icon::Copy), ButtonVariant::Secondary, true).clicked() {
                            ui.ctx().copy_text(preview.clone());
                            app.push_toast(LogLevel::Info, "已复制 scrcpy 启动命令", None);
                        }
                    });
                });
            });
        });

    if dirty {
        app.save_config();
    }
}
