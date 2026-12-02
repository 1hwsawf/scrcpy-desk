use eframe::egui::{self, CornerRadius, RichText, Sense, Stroke, Ui, Vec2};

use crate::app::{LogLevel, ScrcpyDeskApp};
use crate::config::{MirrorOptions, MirrorPreset};
use crate::scrcpy;
use crate::ui::icons::Icon;
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, page_header, segmented_chip, setting_toggle_row,
    studio_button, studio_text_edit, subtle_card_frame, ButtonVariant,
};

pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let mut reset_defaults = false;
    page_header(
        ui,
        p,
        "投屏参数",
        "所有参数自动保存，将在下次启动投屏时立即生效（基于 scrcpy v5.0.1 原生参数）",
        |ui| {
            if studio_button(ui, p, "恢复默认", Some(Icon::Refresh), ButtonVariant::Secondary, true).clicked() {
                reset_defaults = true;
            }
        },
    );

    if reset_defaults {
        app.config.mirror = MirrorOptions::default();
        app.save_config();
        app.push_toast(LogLevel::Info, "已恢复默认投屏参数", None);
    }

    let mut dirty = false;

    egui::ScrollArea::vertical()
        .id_salt("preferences_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;

            // Preset Strip (5 clean cards)
            let presets = [
                MirrorPreset::Balanced,
                MirrorPreset::HighQuality,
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
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 58.0), Sense::click());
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
                    let title_fg = if selected { p.accent_text } else { p.text_primary };

                    ui.painter().rect(
                        rect,
                        CornerRadius::same(11),
                        bg,
                        Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        egui::Pos2::new(rect.left() + 12.0, rect.top() + 20.0),
                        egui::Align2::LEFT_CENTER,
                        preset.label(),
                        egui::FontId::proportional(13.0),
                        title_fg,
                    );
                    ui.painter().text(
                        egui::Pos2::new(rect.left() + 12.0, rect.top() + 40.0),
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

            // Two-column settings grid
            let col_gap = 16.0;
            let col_w = ((ui.available_width() - col_gap) * 0.5).max(280.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;

                // Left Column: Video & Audio
                ui.allocate_ui(Vec2::new(col_w, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 14.0;

                        // Video Card
                        card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 12.0;
                                ui.label(RichText::new("视频画质").size(15.0).strong().color(p.text_primary));

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "仅传输音频（关闭视频流）",
                                    "不创建视频解码，适合纯手机音频转发场景",
                                    &mut app.config.mirror.no_video,
                                ) {
                                    app.config.mirror.preset = MirrorPreset::Custom;
                                    dirty = true;
                                }

                                ui.add_enabled_ui(!app.config.mirror.no_video, |ui| {
                                    ui.spacing_mut().item_spacing.y = 10.0;

                                    // Max Resolution
                                    ui.label(RichText::new("最大分辨率限制").size(12.5).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(val, label) in &[
                                            (0, "原始"),
                                            (1920, "1920"),
                                            (1600, "1600"),
                                            (1280, "1280"),
                                            (960, "960"),
                                            (800, "800"),
                                        ] {
                                            if segmented_chip(ui, p, label, app.config.mirror.max_size == val).clicked() {
                                                app.config.mirror.max_size = val;
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                    });

                                    // Video Bitrate
                                    ui.label(RichText::new("视频码率").size(12.5).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(mbps, label) in &[
                                            (2, "2M"),
                                            (4, "4M"),
                                            (8, "8M"),
                                            (12, "12M"),
                                            (16, "16M"),
                                            (20, "20M"),
                                        ] {
                                            if segmented_chip(ui, p, label, app.config.mirror.video_bit_rate_mbps == mbps).clicked() {
                                                app.config.mirror.video_bit_rate_mbps = mbps;
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                    });

                                    // Max FPS
                                    ui.label(RichText::new("最大帧率 (FPS)").size(12.5).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(fps, label) in &[
                                            (0, "默认"),
                                            (30, "30"),
                                            (60, "60"),
                                            (90, "90"),
                                            (120, "120"),
                                        ] {
                                            if segmented_chip(ui, p, label, app.config.mirror.max_fps == fps).clicked() {
                                                app.config.mirror.max_fps = fps;
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                    });

                                    // Video Codec
                                    ui.label(RichText::new("视频编码器").size(12.5).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(codec, label) in &[("h264", "H.264"), ("h265", "H.265"), ("av1", "AV1")] {
                                            if segmented_chip(ui, p, label, app.config.mirror.video_codec == codec).clicked() {
                                                app.config.mirror.video_codec = codec.to_string();
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                    });
                                });
                            });
                        });

                        // Audio Card
                        card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 12.0;
                                ui.label(RichText::new("音频转发").size(15.0).strong().color(p.text_primary));

                                if setting_toggle_row(
                                    ui,
                                    p,
                                    "启用音频传输",
                                    "Android 11 及以上设备支持直接转发系统音频到电脑",
                                    &mut app.config.mirror.enable_audio,
                                ) {
                                    app.config.mirror.preset = MirrorPreset::Custom;
                                    dirty = true;
                                }

                                ui.add_enabled_ui(app.config.mirror.enable_audio, |ui| {
                                    ui.spacing_mut().item_spacing.y = 10.0;
                                    ui.label(RichText::new("音频编码与码率").size(12.5).color(p.text_secondary));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                                        for &(codec, label) in &[("opus", "Opus"), ("aac", "AAC"), ("flac", "FLAC")] {
                                            if segmented_chip(ui, p, label, app.config.mirror.audio_codec == codec).clicked() {
                                                app.config.mirror.audio_codec = codec.to_string();
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                        ui.add_space(6.0);
                                        for &(kbps, label) in &[(128, "128K"), (192, "192K"), (256, "256K")] {
                                            if segmented_chip(ui, p, label, app.config.mirror.audio_bit_rate_kbps == kbps).clicked() {
                                                app.config.mirror.audio_bit_rate_kbps = kbps;
                                                app.config.mirror.preset = MirrorPreset::Custom;
                                                dirty = true;
                                            }
                                        }
                                    });
                                });
                            });
                        });
                    });
                });

                // Right Column: Window, Control & Recording
                ui.allocate_ui(Vec2::new(col_w, 0.0), |ui| {
                    card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.label(RichText::new("窗口与设备行为").size(15.0).strong().color(p.text_primary));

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
                                "投屏时关闭手机屏幕",
                                "电脑端正常显示操作，同时降低手机发热与耗电",
                                &mut app.config.mirror.turn_screen_off,
                            ) {
                                dirty = true;
                            }
                            horizontal_divider(ui, p);

                            if setting_toggle_row(
                                ui,
                                p,
                                "保持设备唤醒",
                                "连接期间阻止手机自动息屏锁定",
                                &mut app.config.mirror.stay_awake,
                            ) {
                                dirty = true;
                            }
                            horizontal_divider(ui, p);

                            if setting_toggle_row(
                                ui,
                                p,
                                "无边框纯净窗口",
                                "隐藏系统标题栏，画面更简洁沉浸",
                                &mut app.config.mirror.window_borderless,
                            ) {
                                dirty = true;
                            }
                            horizontal_divider(ui, p);

                            if setting_toggle_row(
                                ui,
                                p,
                                "全屏模式启动",
                                "启动后直接铺满当前显示器（按 Alt+F 退出）",
                                &mut app.config.mirror.fullscreen,
                            ) {
                                dirty = true;
                            }
                            horizontal_divider(ui, p);

                            if setting_toggle_row(
                                ui,
                                p,
                                "显示屏幕触摸点",
                                "演示录制时在手机画面上显示点击圆点反馈",
                                &mut app.config.mirror.show_touches,
                            ) {
                                dirty = true;
                            }
                            horizontal_divider(ui, p);

                            if setting_toggle_row(
                                ui,
                                p,
                                "关闭窗口时自动息屏",
                                "结束投屏后自动熄灭手机屏幕保护隐私",
                                &mut app.config.mirror.power_off_on_close,
                            ) {
                                dirty = true;
                            }
                            horizontal_divider(ui, p);

                            if setting_toggle_row(
                                ui,
                                p,
                                "只读预览模式",
                                "禁用键鼠控制，仅作为高帧率画面监视器使用",
                                &mut app.config.mirror.no_control,
                            ) {
                                dirty = true;
                            }
                            horizontal_divider(ui, p);

                            // Recording format & custom window title
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("录屏封装格式").size(12.5).color(p.text_secondary));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    for &(fmt, label) in &[("mkv", "MKV"), ("mp4", "MP4")] {
                                        if segmented_chip(ui, p, label, app.config.mirror.record_format == fmt).clicked() {
                                            app.config.mirror.record_format = fmt.to_string();
                                            dirty = true;
                                        }
                                    }
                                });
                            });

                            ui.horizontal(|ui| {
                                ui.label(RichText::new("自定义窗口标题").size(12.5).color(p.text_secondary));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.config.mirror.custom_window_title,
                                        190.0,
                                        "留空则自动使用设备名",
                                    )
                                    .changed()
                                    {
                                        dirty = true;
                                    }
                                });
                            });
                        });
                    });
                });
            });

            // Live CLI Preview bar
            let preview = scrcpy::format_command_preview(
                app.config.launch_mode,
                &app.config.mirror,
                &app.config.virtual_display,
            );
            subtle_card_frame(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("参数预览").size(11.5).strong().color(p.text_muted));
                    ui.label(
                        RichText::new(&preview)
                            .monospace()
                            .size(11.5)
                            .color(p.text_secondary),
                    );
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
