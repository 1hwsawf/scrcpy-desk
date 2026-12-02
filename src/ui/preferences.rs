use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke, Ui, Vec2};

use crate::app::{LogLevel, ScrcpyDeskApp};
use crate::config::{CloseAction, MirrorOptions, MirrorPreset};
use crate::scrcpy;
use crate::ui::icons::Icon;
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    horizontal_divider, segmented_chip, status_pill, studio_button, studio_text_edit,
    studio_toggle, subtle_card_frame, ButtonVariant,
};

/// 3-Step Redesigned Settings Page:
/// 1. One setting per row (Label + description on LEFT, compact control on RIGHT).
/// 2. No outer wrapper frame — centered `820px` reading column directly on `p.canvas`.
/// 3. Clear grouped sections with generous inter-group spacing; destructive/reset actions
///    isolated safely at the bottom (`维护与重置`).
pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let mut dirty = false;
    let mut trigger_clear_cache = false;
    let mut trigger_reset_all = false;

    let avail_w = ui.available_width();
    let col_w = avail_w.min(820.0).max(520.0);
    let side_pad = ((avail_w - col_w) * 0.5).max(0.0);

    egui::ScrollArea::vertical()
        .id_salt("preferences_scroll_v5")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(side_pad);
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(col_w);
                        ui.spacing_mut().item_spacing.y = 0.0;

                        // Page Title directly on canvas (Step 2: no outer card!)
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(
                                    RichText::new("设置与参数")
                                        .size(20.0)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "当前显示器最高刷新率 {} Hz · 默认不限制投屏帧率 · 所有更改即时自动保存",
                                        app.monitor_max_fps
                                    ))
                                    .size(12.0)
                                    .color(p.text_secondary),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                status_pill(
                                    ui,
                                    &format!("显示器 {}Hz", app.monitor_max_fps),
                                    p.success,
                                    p.success_soft,
                                    true,
                                );
                            });
                        });

                        ui.add_space(20.0);

                        // ─── GROUP 1: 画质与渲染 ─────────────────────────────────
                        section_heading(ui, p, "画质与渲染", "视频编码、分辨率上限、码率与帧率控制");
                        section_group_box(ui, p, col_w, false, |ui, inner_w| {
                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "画质预设模式",
                                "一键套用画质组合，修改下方任意项自动切换为自定义",
                                |ui| {
                                    for preset in [
                                        MirrorPreset::Custom,
                                        MirrorPreset::AudioOnly,
                                        MirrorPreset::LowLatency,
                                        MirrorPreset::Balanced,
                                        MirrorPreset::HighQuality,
                                    ] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            preset.label(),
                                            app.config.mirror.preset == preset,
                                        )
                                        .on_hover_text(preset.description())
                                        .clicked()
                                            && app.config.mirror.preset != preset
                                        {
                                            app.config.mirror.apply_preset(preset);
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "帧率上限",
                                "默认不限制，按显示器最高刷新率流畅输出",
                                |ui| {
                                    for &(fps, lbl) in &[(240, "240"), (144, "144"), (120, "120"), (60, "60")] {
                                        if segmented_chip(ui, p, lbl, app.config.mirror.max_fps == fps)
                                            .clicked()
                                        {
                                            app.config.mirror.max_fps = fps;
                                            app.config.mirror.preset = MirrorPreset::Custom;
                                            dirty = true;
                                        }
                                    }
                                    if segmented_chip(ui, p, "不限制", app.config.mirror.max_fps == 0)
                                        .clicked()
                                    {
                                        app.config.mirror.max_fps = 0;
                                        dirty = true;
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "分辨率限制（实体主屏）",
                                "长边像素上限；原始表示按手机原生分辨率直出",
                                |ui| {
                                    for &(val, lbl) in &[
                                        (960, "960"),
                                        (1280, "1280"),
                                        (1600, "1600"),
                                        (1920, "1920"),
                                        (0, "原始"),
                                    ] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.max_size == val,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.max_size = val;
                                            app.config.mirror.preset = MirrorPreset::Custom;
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "视频码率",
                                "码率越高画面越锐利，Wi-Fi 较弱时可调至 8M",
                                |ui| {
                                    for &(mbps, lbl) in &[
                                        (32, "32M"),
                                        (24, "24M"),
                                        (16, "16M"),
                                        (12, "12M"),
                                        (8, "8M"),
                                        (4, "4M"),
                                    ] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.video_bit_rate_mbps == mbps,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.video_bit_rate_mbps = mbps;
                                            app.config.mirror.preset = MirrorPreset::Custom;
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "视频编码器",
                                "H.265 压缩率更高；H.264 兼容性最佳且延迟极低",
                                |ui| {
                                    for &(c, lbl) in &[("av1", "AV1"), ("h265", "H.265"), ("h264", "H.264")]
                                    {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.video_codec == c,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.video_codec = c.to_string();
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "硬件解码与渲染驱动",
                                "Windows 推荐自动硬解 + D3D12 / D3D11",
                                |ui| {
                                    for &(d, lbl) in &[
                                        ("opengl", "OpenGL"),
                                        ("vulkan", "Vulkan"),
                                        ("direct3d11", "D3D11"),
                                        ("direct3d12", "D3D12"),
                                    ] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.render_driver == d,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.render_driver = d.to_string();
                                            dirty = true;
                                        }
                                    }
                                    ui.add_space(6.0);
                                    for &(h, lbl) in &[("none", "软解"), ("d3d11va", "D3D11VA"), ("auto", "自动硬解")] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.hwdec == h,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.hwdec = h.to_string();
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "画面缓冲与旋转方向",
                                "0ms 最低延迟；可锁定横竖屏方向",
                                |ui| {
                                    for &(o, lbl) in &[("270", "270°"), ("90", "90°"), ("0", "0°"), ("auto", "自动")] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.orientation == o,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.orientation = o.to_string();
                                            dirty = true;
                                        }
                                    }
                                    ui.add_space(6.0);
                                    for &(ms, lbl) in &[(50, "50ms"), (20, "20ms"), (0, "0ms")] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.video_buffer_ms == ms,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.video_buffer_ms = ms;
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "仅传输音频（关闭视频流）",
                                "不解码视频，仅将手机声音低延迟转发到电脑",
                                &mut app.config.mirror.no_video,
                                &mut dirty,
                            );
                        });

                        ui.add_space(22.0);

                        // ─── GROUP 2: 音频与系统行为 ─────────────────────────────
                        section_heading(ui, p, "音频与系统行为", "无线连接自动化、多窗音频防重音、通知与窗口行为");
                        section_group_box(ui, p, col_w, false, |ui, inner_w| {
                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "有线连接后自动开启无线调试并连接",
                                "插入 USB 数据线检测到设备后，自动开启 5555 端口并连接无线，连接后即可拔线",
                                &mut app.config.auto_wifi_on_usb,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "启用音频转发（多窗自动防重音）",
                                "同一手机多开虚拟显示器时，副窗口自动静音避免重复声音",
                                &mut app.config.mirror.enable_audio,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            ui.add_enabled_ui(app.config.mirror.enable_audio, |ui| {
                                setting_row(
                                    ui,
                                    p,
                                    inner_w,
                                    "音频源与编码格式",
                                    "默认系统声音 + Opus 192K 低延迟高保真",
                                    |ui| {
                                        for &(kbps, lbl) in &[(256, "256K"), (192, "192K"), (128, "128K")] {
                                            if segmented_chip(
                                                ui,
                                                p,
                                                lbl,
                                                app.config.mirror.audio_bit_rate_kbps == kbps,
                                            )
                                            .clicked()
                                            {
                                                app.config.mirror.audio_bit_rate_kbps = kbps;
                                                dirty = true;
                                            }
                                        }
                                        ui.add_space(4.0);
                                        for &(c, lbl) in &[("flac", "FLAC"), ("aac", "AAC"), ("opus", "Opus")] {
                                            if segmented_chip(
                                                ui,
                                                p,
                                                lbl,
                                                app.config.mirror.audio_codec == c,
                                            )
                                            .clicked()
                                            {
                                                app.config.mirror.audio_codec = c.to_string();
                                                dirty = true;
                                            }
                                        }
                                        ui.add_space(4.0);
                                        for &(s, lbl) in &[("mic", "麦克风"), ("playback", "应用回环"), ("output", "系统声音")] {
                                            if segmented_chip(
                                                ui,
                                                p,
                                                lbl,
                                                app.config.mirror.audio_source == s,
                                            )
                                            .clicked()
                                            {
                                                app.config.mirror.audio_source = s.to_string();
                                                dirty = true;
                                            }
                                        }
                                    },
                                );
                            });
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "点击窗口关闭按钮（×）",
                                "选择关闭主窗口时是询问、最小化到托盘还是直接退出",
                                |ui| {
                                    for &(act, lbl) in &[
                                        (CloseAction::Quit, "直接退出"),
                                        (CloseAction::MinimizeToTray, "最小化托盘"),
                                        (CloseAction::Ask, "每次询问"),
                                    ] {
                                        if segmented_chip(ui, p, lbl, app.config.close_action == act)
                                            .clicked()
                                        {
                                            app.config.close_action = act;
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "电脑接收手机通知（点击直达虚拟屏）",
                                "手机收到消息时自动弹出桌面通知，点击即可在虚拟显示器打开该应用",
                                &mut app.config.notifications_enabled,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "实体主屏实时截屏预览",
                                "每 10 秒静默更新设备预览图；检测到手机黑屏息屏时自动保留上一帧画面",
                                &mut app.config.live_preview_enabled,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "投屏窗口始终置顶",
                                "让投屏或虚拟屏窗口悬浮在其它桌面应用上方",
                                &mut app.config.mirror.always_on_top,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "无边框纯净窗口",
                                "隐藏投屏窗口的系统标题栏，获得更沉浸的观感",
                                &mut app.config.mirror.window_borderless,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "显示屏幕触摸点",
                                "录屏或演示操作时在手机画面上显示点击圆点反馈",
                                &mut app.config.mirror.show_touches,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "录屏格式与自定义窗口标题",
                                "选择 MP4 或 MKV 容器格式，可选填投屏窗口标题",
                                |ui| {
                                    if studio_text_edit(
                                        ui,
                                        p,
                                        &mut app.config.mirror.custom_window_title,
                                        168.0,
                                        "自定义窗口标题（选填）",
                                    )
                                    .changed()
                                    {
                                        dirty = true;
                                    }
                                    ui.add_space(6.0);
                                    for &(fmt, lbl) in &[("mkv", "MKV"), ("mp4", "MP4")] {
                                        if segmented_chip(
                                            ui,
                                            p,
                                            lbl,
                                            app.config.mirror.record_format == fmt,
                                        )
                                        .clicked()
                                        {
                                            app.config.mirror.record_format = fmt.to_string();
                                            dirty = true;
                                        }
                                    }
                                },
                            );
                        });

                        ui.add_space(22.0);

                        // ─── GROUP 3: 电源与防锁屏保护 ───────────────────────────
                        section_heading(ui, p, "电源与防锁屏保护", "防止电脑息屏休眠，并规避部分机型锁屏卡死问题");
                        section_group_box(ui, p, col_w, false, |ui, inner_w| {
                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "使用时强制禁止电脑休眠与关闭屏幕",
                                "调用 Windows 原生 SetThreadExecutionState API 并附加 --disable-screensaver",
                                &mut app.config.mirror.prevent_pc_sleep,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "投屏时关闭手机屏幕（慎用）",
                                "部分小米 / 澎湃OS 机型开启后可能导致锁屏异常，默认保持关闭",
                                &mut app.config.mirror.turn_screen_off,
                                &mut dirty,
                            );
                            horizontal_divider(ui, p);

                            setting_toggle_line(
                                ui,
                                p,
                                inner_w,
                                "保持手机常亮（慎用）",
                                "部分机型无线调试下修改常亮标志可能影响解锁，默认保持关闭",
                                &mut app.config.mirror.stay_awake,
                                &mut dirty,
                            );
                        });

                        ui.add_space(18.0);

                        // Live CLI Preview strip
                        let preview = scrcpy::format_command_preview(
                            app.config.launch_mode,
                            &app.config.mirror,
                            &app.config.virtual_display,
                            &app.config.camera,
                        );
                        subtle_card_frame(p).show(ui, |ui| {
                            ui.set_width(col_w - 30.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("命令预览")
                                        .size(11.5)
                                        .strong()
                                        .color(p.text_muted),
                                );
                                let short: String = if preview.chars().count() > 74 {
                                    format!("{}…", preview.chars().take(73).collect::<String>())
                                } else {
                                    preview.clone()
                                };
                                ui.label(
                                    RichText::new(short)
                                        .monospace()
                                        .size(11.0)
                                        .color(p.text_secondary),
                                )
                                .on_hover_text(&preview);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if studio_button(
                                        ui,
                                        p,
                                        "复制命令",
                                        Some(Icon::Copy),
                                        ButtonVariant::Secondary,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().copy_text(preview.clone());
                                        app.push_toast(LogLevel::Info, "已复制 scrcpy 启动命令", None);
                                    }
                                });
                            });
                        });

                        ui.add_space(26.0);

                        // ─── GROUP 4 (BOTTOM ISOLATED): 维护与重置 ───────────────
                        section_heading(
                            ui,
                            p,
                            "维护与重置",
                            "清理缓存或恢复初始参数（独立置于页面底部以防误触）",
                        );
                        section_group_box(ui, p, col_w, true, |ui, inner_w| {
                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "清理本地应用图标与缩略图缓存",
                                "删除已缓存的 App 图标与图片缩略图文件，并在下次浏览时重新从手机提取",
                                |ui| {
                                    if studio_button(
                                        ui,
                                        p,
                                        "清理缓存",
                                        Some(Icon::Trash),
                                        ButtonVariant::Secondary,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        trigger_clear_cache = true;
                                    }
                                },
                            );
                            horizontal_divider(ui, p);

                            setting_row(
                                ui,
                                p,
                                inner_w,
                                "恢复全部默认设置",
                                "将画质参数、窗口关闭行为与自动转无线选项重置为出厂推荐值",
                                |ui| {
                                    if studio_button(
                                        ui,
                                        p,
                                        "恢复默认设置",
                                        Some(Icon::Refresh),
                                        ButtonVariant::Danger,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        trigger_reset_all = true;
                                    }
                                },
                            );
                        });

                        ui.add_space(18.0);
                    },
                );
            });
        });

    if trigger_clear_cache {
        app.clear_local_caches();
    }
    if trigger_reset_all {
        app.config.mirror = MirrorOptions::default();
        app.config.close_action = CloseAction::Ask;
        app.config.auto_wifi_on_usb = true;
        app.config.live_preview_enabled = true;
        app.config.notifications_enabled = true;
        app.save_config();
        app.push_toast(LogLevel::Info, "已恢复全部默认设置", None);
    } else if dirty {
        app.save_config();
    }
}

fn section_heading(ui: &mut Ui, p: &Palette, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            RichText::new(title)
                .size(13.5)
                .strong()
                .color(p.text_primary),
        );
        ui.label(RichText::new(subtitle).size(11.5).color(p.text_muted));
    });
    ui.add_space(8.0);
}

fn section_group_box(
    ui: &mut Ui,
    p: &Palette,
    width: f32,
    is_danger: bool,
    content: impl FnOnce(&mut Ui, f32),
) {
    let border_col = if is_danger {
        if p.is_dark {
            egui::Color32::from_rgb(0x4C, 0x2B, 0x31)
        } else {
            egui::Color32::from_rgb(0xFE, 0xCA, 0xCA)
        }
    } else {
        p.border
    };
    let inner_w = (width - 34.0).max(320.0);
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(16, 4))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.spacing_mut().item_spacing.y = 0.0;
                content(ui, inner_w);
            });
        });
}

fn setting_row(
    ui: &mut Ui,
    p: &Palette,
    inner_w: f32,
    title: &str,
    description: &str,
    right_controls: impl FnOnce(&mut Ui),
) {
    Frame::new()
        .inner_margin(Margin::symmetric(0, 11))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(title)
                            .size(13.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(RichText::new(description).size(11.5).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    right_controls(ui);
                });
            });
        });
}

fn setting_toggle_line(
    ui: &mut Ui,
    p: &Palette,
    inner_w: f32,
    title: &str,
    description: &str,
    value: &mut bool,
    dirty: &mut bool,
) {
    setting_row(ui, p, inner_w, title, description, |ui| {
        if studio_toggle(ui, p, value).changed() {
            *dirty = true;
        }
    });
}
