use eframe::egui::{
    self, Align, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui,
    Vec2,
};

use crate::app::{LogLevel, ScrcpyDeskApp, GITHUB_REPO_URL};
use crate::config::{CloseAction, LaunchMode, MirrorPreset, ThemeMode};
use crate::i18n::{t, Language};
use crate::paths;
use crate::scrcpy;
use crate::system;
use crate::ui::icons::Icon;
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, studio_toggle, ButtonVariant};

/// Standalone pop-out native OS Settings window (3-step clean layout: no outer box, 1 setting/row, grouped titles).
pub fn render_settings_window(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;

    // Left Navigation Rail
    egui::SidePanel::left("settings_nav_rail_v6")
        .exact_width(168.0)
        .resizable(false)
        .frame(
            Frame::new()
                .fill(p.canvas)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::symmetric(10, 14)),
        )
        .show(ctx, |ui| {
            let nav_items = [
                (0usize, t(lang, "常规", "General")),
                (1, t(lang, "视频与音频", "Video & Audio")),
                (2, t(lang, "虚拟显示器", "Virtual Display")),
                (3, t(lang, "摄像头", "Camera")),
                (4, t(lang, "日志与环境", "Logs & Paths")),
                (5, t(lang, "关于", "About")),
            ];
            ui.spacing_mut().item_spacing.y = 4.0;
            for (idx, label) in nav_items {
                let active = app.settings_section == idx;
                let (r, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                if active {
                    ui.painter()
                        .rect_filled(r, CornerRadius::same(8), p.surface_subtle);
                    let bar = Rect::from_min_max(
                        Pos2::new(r.left() + 2.0, r.top() + 8.0),
                        Pos2::new(r.left() + 5.0, r.bottom() - 8.0),
                    );
                    ui.painter().rect_filled(bar, CornerRadius::same(2), p.accent);
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(r, CornerRadius::same(8), p.surface_hover);
                }
                ui.painter().text(
                    Pos2::new(r.left() + 14.0, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(13.0),
                    if active { p.text_primary } else { p.text_secondary },
                );
                if resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    app.settings_section = idx;
                }
            }
        });

    // Bottom Footer Bar
    egui::TopBottomPanel::bottom("settings_footer_v6")
        .exact_height(56.0)
        .frame(
            Frame::new()
                .fill(p.canvas)
                .stroke(Stroke::new(1.0_f32, p.border))
                .inner_margin(Margin::symmetric(20, 10)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new(t(lang, "所有修改均自动保存", "All changes save automatically"))
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if studio_button(
                        ui,
                        p,
                        t(lang, "完成", "Done"),
                        Some(Icon::Check),
                        ButtonVariant::Primary,
                        true,
                    )
                    .clicked()
                    {
                        app.settings_window_open = false;
                    }
                });
            });
        });

    // Main Content Area (no outer card box!)
    let mut changed = false;
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(p.canvas)
                .inner_margin(Margin::symmetric(26, 20)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("settings_content_scroll_v6")
                .auto_shrink([false, false])
                .show(ui, |ui| match app.settings_section {
                    0 => changed |= render_general_section(app, ui, p),
                    1 => changed |= render_video_audio_section(app, ui, p),
                    2 => changed |= render_vd_section(app, ui, p),
                    3 => changed |= render_camera_section(app, ui, p),
                    4 => changed |= render_logs_env_section(app, ui, p),
                    _ => render_about_section(app, ui, p),
                });
        });

    if changed {
        app.save_config();
    }
}

fn section_title(ui: &mut Ui, p: &Palette, title: &str) {
    ui.add_space(6.0);
    ui.label(
        RichText::new(title)
            .size(13.0)
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(4.0);
}

fn setting_row(
    ui: &mut Ui,
    p: &Palette,
    title: &str,
    subtitle: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width((ui.available_width() - 220.0).max(160.0));
            ui.label(RichText::new(title).size(13.5).color(p.text_primary));
            if let Some(sub) = subtitle {
                ui.label(RichText::new(sub).size(11.5).color(p.text_muted));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            control(ui);
        });
    });
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(r.left(), r.center().y), Pos2::new(r.right(), r.center().y)],
        Stroke::new(1.0_f32, p.border),
    );
    ui.add_space(6.0);
}

fn render_general_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "界面与语言", "Appearance & Language"));
    setting_row(ui, p, t(lang, "界面语言", "Language"), None, |ui| {
        egui::ComboBox::from_id_salt("set_lang_cb")
            .selected_text(match app.config.language {
                Language::Zh => "简体中文",
                Language::En => "English",
            })
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut app.config.language, Language::Zh, "简体中文")
                    .changed();
                changed |= ui
                    .selectable_value(&mut app.config.language, Language::En, "English")
                    .changed();
            });
    });
    setting_row(ui, p, t(lang, "主题外观", "Theme"), None, |ui| {
        egui::ComboBox::from_id_salt("set_theme_cb")
            .selected_text(match app.config.theme {
                ThemeMode::Dark => t(lang, "深色", "Dark"),
                ThemeMode::Light => t(lang, "浅色", "Light"),
            })
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut app.config.theme, ThemeMode::Dark, t(lang, "深色", "Dark"))
                    .changed();
                changed |= ui
                    .selectable_value(&mut app.config.theme, ThemeMode::Light, t(lang, "浅色", "Light"))
                    .changed();
            });
    });

    section_title(ui, p, t(lang, "窗口与连接行为", "Window & Connection"));
    setting_row(
        ui,
        p,
        t(lang, "点击关闭按钮时", "Close button behavior"),
        Some(t(lang, "最小化到系统托盘后支持右键原生菜单与左键直连", "Minimize to Windows system tray")),
        |ui| {
            egui::ComboBox::from_id_salt("set_close_cb")
                .selected_text(match app.config.close_action {
                    CloseAction::Ask => t(lang, "每次询问", "Ask every time"),
                    CloseAction::MinimizeToTray => t(lang, "最小化到托盘", "Minimize to tray"),
                    CloseAction::Quit => t(lang, "直接退出", "Quit directly"),
                })
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut app.config.close_action,
                            CloseAction::Ask,
                            t(lang, "每次询问", "Ask every time"),
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(
                            &mut app.config.close_action,
                            CloseAction::MinimizeToTray,
                            t(lang, "最小化到托盘", "Minimize to tray"),
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(
                            &mut app.config.close_action,
                            CloseAction::Quit,
                            t(lang, "直接退出", "Quit directly"),
                        )
                        .changed();
                });
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "有线接入自动转无线", "Auto-enable Wi-Fi on USB"),
        Some(t(lang, "插上数据线自动执行 tcpip:5555 并建立无线连接", "Automatically enable tcpip:5555 and connect over Wi-Fi")),
        |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.auto_wifi_on_usb).changed();
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "转发手机通知到桌面", "Forward phone notifications"),
        Some(t(lang, "点击 Windows 通知直接以虚拟屏打开对应应用", "Click Windows toast to open app in Virtual Display")),
        |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.notifications_enabled).changed();
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "投屏时禁止电脑休眠", "Prevent PC sleep while active"),
        None,
        |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.mirror.prevent_pc_sleep).changed();
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "背景实时截屏预览 (10s)", "Live background preview (10s)"),
        Some(t(lang, "手机黑屏时自动保留上一帧", "Automatically preserves previous frame when screen is off")),
        |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.live_preview_enabled).changed();
        },
    );

    changed
}

fn render_video_audio_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "画质与帧率", "Video & Frame Rate"));
    setting_row(ui, p, t(lang, "画质预设", "Quality Preset"), None, |ui| {
        let mut preset = app.config.mirror.preset;
        egui::ComboBox::from_id_salt("set_preset_cb")
            .selected_text(preset.label())
            .show_ui(ui, |ui| {
                for cand in [
                    MirrorPreset::HighQuality,
                    MirrorPreset::Balanced,
                    MirrorPreset::LowLatency,
                    MirrorPreset::AudioOnly,
                    MirrorPreset::Custom,
                ] {
                    if ui.selectable_value(&mut preset, cand, cand.label()).changed() {
                        app.config.mirror.apply_preset(cand);
                        changed = true;
                    }
                }
            });
    });
    setting_row(
        ui,
        p,
        t(lang, "视频码率 (Mbps)", "Video Bitrate (Mbps)"),
        None,
        |ui| {
            if ui
                .add(egui::Slider::new(&mut app.config.mirror.video_bit_rate_mbps, 2..=40))
                .changed()
            {
                app.config.mirror.preset = MirrorPreset::Custom;
                changed = true;
            }
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "最大帧率 (0 = 跟随显示器)", "Max FPS (0 = Monitor Max)"),
        Some(&format!("当前显示器刷新率：{} Hz", app.monitor_max_fps)),
        |ui| {
            egui::ComboBox::from_id_salt("set_fps_cb")
                .selected_text(if app.config.mirror.max_fps == 0 {
                    format!("不限 ({} Hz)", app.monitor_max_fps)
                } else {
                    format!("{} FPS", app.config.mirror.max_fps)
                })
                .show_ui(ui, |ui| {
                    for val in [0u32, 60, 90, 120, 144, 165, 240] {
                        let lbl = if val == 0 {
                            format!("不限 ({} Hz)", app.monitor_max_fps)
                        } else {
                            format!("{} FPS", val)
                        };
                        changed |= ui
                            .selectable_value(&mut app.config.mirror.max_fps, val, lbl)
                            .changed();
                    }
                });
        },
    );
    setting_row(ui, p, t(lang, "视频编码格式", "Video Codec"), None, |ui| {
        egui::ComboBox::from_id_salt("set_vcodec_cb")
            .selected_text(app.config.mirror.video_codec.to_uppercase())
            .show_ui(ui, |ui| {
                for c in ["h264", "h265", "av1"] {
                    changed |= ui
                        .selectable_value(&mut app.config.mirror.video_codec, c.to_string(), c.to_uppercase())
                        .changed();
                }
            });
    });
    setting_row(ui, p, t(lang, "渲染后端", "Render Driver"), None, |ui| {
        egui::ComboBox::from_id_salt("set_render_cb")
            .selected_text(&app.config.mirror.render_driver)
            .show_ui(ui, |ui| {
                for r in ["direct3d12", "direct3d11", "vulkan", "opengl", "auto"] {
                    changed |= ui
                        .selectable_value(&mut app.config.mirror.render_driver, r.to_string(), r)
                        .changed();
                }
            });
    });

    section_title(ui, p, t(lang, "音频与窗口", "Audio & Window"));
    setting_row(
        ui,
        p,
        t(lang, "启用音频传输", "Enable Audio"),
        Some(t(lang, "多开虚拟屏时自动仅主窗发声，防止重音", "Automatically mutes secondary windows to prevent echo")),
        |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.mirror.enable_audio).changed();
        },
    );
    setting_row(ui, p, t(lang, "窗口置顶", "Always on top"), None, |ui| {
        changed |= studio_toggle(ui, p, &mut app.config.mirror.always_on_top).changed();
    });
    setting_row(ui, p, t(lang, "显示实时帧率", "Show live FPS"), None, |ui| {
        changed |= studio_toggle(ui, p, &mut app.config.virtual_display.show_live_fps).changed();
    });

    changed
}

fn render_vd_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "默认虚拟显示器参数", "Default Virtual Display"));
    setting_row(
        ui,
        p,
        t(lang, "跟随窗口动态缩放", "Follow window size (--flex-display)"),
        Some(t(lang, "拖动窗口边缘自动调整分辨率与横竖屏比例", "Dynamically adapts resolution & orientation to window size")),
        |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.virtual_display.flex_display).changed();
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "默认分辨率 (宽 × 高)", "Default Resolution (W × H)"),
        Some(t(lang, "默认 460 × 960（手机竖屏比例），点「互换」可切横屏", "Default 460 × 960 portrait phone ratio")),
        |ui| {
            ui.horizontal(|ui| {
                if ui.small_button(t(lang, "互换", "Swap")).clicked() {
                    std::mem::swap(
                        &mut app.config.virtual_display.default_width,
                        &mut app.config.virtual_display.default_height,
                    );
                    changed = true;
                }
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut app.config.virtual_display.default_height)
                            .range(240..=3840)
                            .speed(4),
                    )
                    .changed();
                ui.label("×");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut app.config.virtual_display.default_width)
                            .range(240..=3840)
                            .speed(4),
                    )
                    .changed();
            });
        },
    );
    setting_row(
        ui,
        p,
        "DPI",
        Some(t(lang, "默认 190 DPI，数值越大界面元素越大", "Default 190 DPI")),
        |ui| {
            changed |= ui
                .add(egui::Slider::new(
                    &mut app.config.virtual_display.default_dpi,
                    80..=640,
                ))
                .changed();
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "隐藏系统装饰栏", "Hide system decorations"),
        None,
        |ui| {
            changed |=
                studio_toggle(ui, p, &mut app.config.virtual_display.no_system_decorations)
                    .changed();
        },
    );

    section_title(ui, p, t(lang, "窗口大小与位置记忆", "Window Position & Size Memory"));
    setting_row(
        ui,
        p,
        t(lang, "记住每个应用的窗口大小和位置", "Remember per-app window size & position"),
        Some(t(lang, "按应用包名分别保存，下次打开自动还原", "Saved per package name and restored on next launch")),
        |ui| {
            changed |=
                studio_toggle(ui, p, &mut app.config.virtual_display.remember_app_windows)
                    .changed();
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "记住通用虚拟屏窗口大小和位置", "Remember default VD window"),
        None,
        |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.virtual_display.remember_vd_window)
                .changed();
        },
    );

    // Destructive maintenance isolated at bottom
    section_title(ui, p, t(lang, "维护", "Maintenance"));
    let saved_count = app.config.app_window_rects.len()
        + usize::from(app.config.vd_window_rect.is_some());
    setting_row(
        ui,
        p,
        &format!(
            "{} {} {}",
            t(lang, "已保存", "Saved"),
            saved_count,
            t(lang, "条窗口位置记录", "window layout records")
        ),
        None,
        |ui| {
            if studio_button(
                ui,
                p,
                t(lang, "清除窗口记录", "Clear Saved Rects"),
                Some(Icon::Trash),
                ButtonVariant::Danger,
                saved_count > 0,
            )
            .clicked()
            {
                app.config.app_window_rects.clear();
                app.config.vd_window_rect = None;
                changed = true;
                app.push_toast(LogLevel::Info, "已清除全部窗口大小与位置记录", None);
            }
        },
    );

    changed
}

fn render_camera_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "摄像头参数 (Android 12+)", "Camera Settings (Android 12+)"));
    setting_row(ui, p, t(lang, "摄像头镜头", "Camera Facing"), None, |ui| {
        egui::ComboBox::from_id_salt("set_cam_face_cb")
            .selected_text(app.config.camera.facing_label())
            .show_ui(ui, |ui| {
                for (val, lbl) in [
                    ("back", "后置摄像头"),
                    ("front", "前置摄像头"),
                    ("external", "外置摄像头"),
                ] {
                    changed |= ui
                        .selectable_value(&mut app.config.camera.facing, val.to_string(), lbl)
                        .changed();
                }
            });
    });
    setting_row(ui, p, t(lang, "摄像头分辨率", "Camera Resolution"), None, |ui| {
        egui::ComboBox::from_id_salt("set_cam_size_cb")
            .selected_text(if app.config.camera.size.is_empty() {
                "默认最高"
            } else {
                &app.config.camera.size
            })
            .show_ui(ui, |ui| {
                for s in ["", "1280x720", "1920x1080", "2560x1440", "3840x2160"] {
                    let lbl = if s.is_empty() { "默认最高" } else { s };
                    changed |= ui
                        .selectable_value(&mut app.config.camera.size, s.to_string(), lbl)
                        .changed();
                }
            });
    });
    setting_row(ui, p, t(lang, "摄像头帧率", "Camera FPS"), None, |ui| {
        egui::ComboBox::from_id_salt("set_cam_fps_cb")
            .selected_text(format!("{} FPS", app.config.camera.fps))
            .show_ui(ui, |ui| {
                for f in [30u32, 60, 120] {
                    changed |= ui
                        .selectable_value(&mut app.config.camera.fps, f, format!("{} FPS", f))
                        .changed();
                }
            });
    });
    setting_row(ui, p, t(lang, "码率 (Mbps)", "Bitrate (Mbps)"), None, |ui| {
        changed |= ui
            .add(egui::Slider::new(&mut app.config.camera.bit_rate_mbps, 2..=32))
            .changed();
    });
    setting_row(ui, p, t(lang, "采集麦克风声音", "Capture Microphone"), None, |ui| {
        changed |= studio_toggle(ui, p, &mut app.config.camera.enable_mic).changed();
    });

    changed
}

fn render_logs_env_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "运行环境与命令预览", "Runtime & Command Preview"));
    let scrcpy_p = app.config.resolved_scrcpy_path();
        ui.label(
        RichText::new(format!(
            "scrcpy: {} ({})",
            app.scrcpy_version.as_deref().unwrap_or("未检测"),
            if paths::is_bundled_binary(&scrcpy_p) {
                "内置单文件运行库"
            } else {
                "系统/自定义"
            }
        ))
        .size(12.0)
        .color(p.text_secondary),
    );
    ui.label(
        RichText::new(format!(
            "ADB: {}",
            app.adb_version.as_deref().unwrap_or("未检测")
        ))
        .size(12.0)
        .color(p.text_secondary),
    );
    let preview = scrcpy::format_command_preview(
        LaunchMode::VirtualDisplay,
        &app.config.mirror,
        &app.config.virtual_display,
        &app.config.camera,
    );
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.label(RichText::new(preview).monospace().size(11.0).color(p.text_secondary));
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if studio_button(ui, p, t(lang, "刷新设备", "Refresh Devices"), Some(Icon::Refresh), ButtonVariant::Secondary, true).clicked() {
            app.refresh_devices();
        }
        if studio_button(ui, p, t(lang, "重启 ADB", "Restart ADB"), None, ButtonVariant::Subtle, true).clicked() {
            app.restart_adb_server();
        }
        if studio_button(ui, p, t(lang, "清空日志", "Clear Logs"), Some(Icon::Trash), ButtonVariant::Subtle, true).clicked() {
            app.logs.clear();
        }
    });

    section_title(ui, p, t(lang, "运行日志", "Runtime Logs"));
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for entry in app.logs.iter().rev().take(120) {
                    let col = match entry.level {
                        LogLevel::Error => p.danger,
                        LogLevel::Warn => p.warning,
                        LogLevel::Success => p.success,
                        LogLevel::Info => p.text_secondary,
                    };
                    ui.label(
                        RichText::new(format!(
                            "[{}] [{}] {}",
                            entry.timestamp, entry.source, entry.message
                        ))
                        .monospace()
                        .size(11.0)
                        .color(col),
                    );
                }
            });
        });

    let _ = &mut changed;
    changed
}

fn render_about_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let lang = app.config.language;
    section_title(ui, p, "Scrcpy Desk v0.0.6");
    ui.label(
        RichText::new(t(
            lang,
            "纯 Rust 原生打造的极简 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具。单文件运行、无 WebView2、无 AI、无付费项。",
            "Pure Rust native Windows GUI for scrcpy — Mirroring, Virtual Display, Camera & File Manager. Single-EXE, zero WebView2.",
        ))
        .size(12.5)
        .color(p.text_secondary),
    );
    ui.add_space(10.0);
    if studio_button(
        ui,
        p,
        "GitHub (1hwsawf/scrcpy-desk)",
        Some(Icon::GitHub),
        ButtonVariant::Secondary,
        true,
    )
    .clicked()
    {
        system::open_url(GITHUB_REPO_URL);
    }

    ui.add_space(20.0);
    section_title(ui, p, t(lang, "重置与缓存", "Cache & Reset"));
    setting_row(
        ui,
        p,
        t(lang, "清理图标与缩略图缓存", "Clear icon & thumbnail caches"),
        None,
        |ui| {
            if studio_button(ui, p, t(lang, "清理缓存", "Clear Caches"), Some(Icon::Trash), ButtonVariant::Subtle, true).clicked() {
                app.clear_local_caches();
            }
        },
    );
    setting_row(
        ui,
        p,
        t(lang, "恢复全部默认设置", "Reset all settings to defaults"),
        None,
        |ui| {
            if studio_button(ui, p, t(lang, "恢复默认", "Reset Defaults"), None, ButtonVariant::Danger, true).clicked() {
                let keep_lang = app.config.language;
                let keep_theme = app.config.theme;
                app.config = crate::config::AppConfig::default();
                app.config.language = keep_lang;
                app.config.theme = keep_theme;
                app.save_config();
                app.push_toast(LogLevel::Success, "已恢复全部默认设置", None);
            }
        },
    );
}
