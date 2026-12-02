use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui, Vec2};

use crate::app::{LogLevel, ScrcpyDeskApp};
use crate::paths;
use crate::ui::icons::Icon;
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, page_header, segmented_chip, status_pill, studio_button, studio_text_edit,
    ButtonVariant,
};

fn form_label(ui: &mut Ui, p: &Palette, text: &str) {
    ui.allocate_ui_with_layout(
        Vec2::new(118.0, 32.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(118.0);
            ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
        },
    );
}

pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let mut trigger_recheck = false;
    let mut trigger_restart_adb = false;

    page_header(
        ui,
        p,
        "日志与设置",
        "管理内置 scrcpy / adb 运行路径、文件保存目录及实时运行日志",
        |ui| {
            if studio_button(ui, p, "重启 ADB 服务", Some(Icon::Refresh), ButtonVariant::Secondary, true).clicked() {
                trigger_restart_adb = true;
            }
            if studio_button(ui, p, "重新检测环境", Some(Icon::Check), ButtonVariant::Primary, true).clicked() {
                trigger_recheck = true;
            }
        },
    );

    if trigger_recheck {
        app.check_environment();
        app.refresh_devices();
    }
    if trigger_restart_adb {
        app.restart_adb_server();
    }

    let mut config_dirty = false;

    // Environment & Paths Card
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;

            ui.horizontal(|ui| {
                ui.label(RichText::new("运行环境状态").size(15.0).strong().color(p.text_primary));
                ui.add_space(6.0);

                let scrcpy_resolved = app.config.resolved_scrcpy_path();
                if let Some(ver) = &app.scrcpy_version {
                    let src = if paths::is_bundled_binary(&scrcpy_resolved) {
                        "内置"
                    } else {
                        "外部"
                    };
                    status_pill(ui, &format!("{} ({})", ver, src), p.success, p.success_soft, true);
                } else {
                    status_pill(ui, "scrcpy 未就绪", p.danger, p.danger_soft, true);
                }

                if let Some(ver) = &app.adb_version {
                    let short = ver.replace("Android Debug Bridge version ", "ADB ");
                    status_pill(ui, &short, p.success, p.success_soft, true);
                } else {
                    status_pill(ui, "ADB 未就绪", p.danger, p.danger_soft, true);
                }
            });

            // Path inputs grid
            let field_w = (ui.available_width() - 320.0).max(200.0);

            ui.horizontal(|ui| {
                form_label(ui, p, "scrcpy 路径");
                if studio_text_edit(
                    ui,
                    p,
                    &mut app.config.custom_scrcpy_path,
                    field_w,
                    "留空自动使用内置 ./scrcpy/scrcpy.exe",
                )
                .changed()
                {
                    config_dirty = true;
                }
                if studio_button(ui, p, "浏览", Some(Icon::Folder), ButtonVariant::Secondary, true).clicked() {
                    if let Some(file) = rfd::FileDialog::new().set_title("选择 scrcpy 可执行文件").pick_file() {
                        app.config.custom_scrcpy_path = file.to_string_lossy().to_string();
                        config_dirty = true;
                        app.check_environment();
                    }
                }
            });

            ui.horizontal(|ui| {
                form_label(ui, p, "adb 路径");
                if studio_text_edit(
                    ui,
                    p,
                    &mut app.config.custom_adb_path,
                    field_w,
                    "留空自动使用内置 ./scrcpy/adb.exe",
                )
                .changed()
                {
                    config_dirty = true;
                }
                if studio_button(ui, p, "浏览", Some(Icon::Folder), ButtonVariant::Secondary, true).clicked() {
                    if let Some(file) = rfd::FileDialog::new().set_title("选择 adb 可执行文件").pick_file() {
                        app.config.custom_adb_path = file.to_string_lossy().to_string();
                        config_dirty = true;
                        app.check_environment();
                    }
                }
            });

            ui.horizontal(|ui| {
                form_label(ui, p, "截图与录屏目录");
                if studio_text_edit(ui, p, &mut app.config.capture_dir, field_w, "默认图片目录").changed() {
                    config_dirty = true;
                }
                if studio_button(ui, p, "选择目录", Some(Icon::Folder), ButtonVariant::Secondary, true).clicked() {
                    if let Some(folder) = rfd::FileDialog::new().set_title("选择截图与录屏保存目录").pick_folder() {
                        app.config.capture_dir = folder.to_string_lossy().to_string();
                        config_dirty = true;
                    }
                }
                if studio_button(ui, p, "打开", None, ButtonVariant::Subtle, true).clicked() {
                    app.open_capture_folder();
                }
            });

            ui.horizontal(|ui| {
                form_label(ui, p, "手机推送目录");
                if studio_text_edit(
                    ui,
                    p,
                    &mut app.config.push_target_dir,
                    240.0,
                    "/sdcard/Download",
                )
                .changed()
                {
                    config_dirty = true;
                }
                ui.add_space(12.0);
                ui.label(RichText::new("自动扫描间隔").size(12.5).color(p.text_secondary));
                for &(secs, label) in &[(2_u64, "2秒"), (3, "3秒"), (5, "5秒"), (10, "10秒")] {
                    if segmented_chip(ui, p, label, app.config.auto_refresh_secs == secs).clicked() {
                        app.config.auto_refresh_secs = secs;
                        config_dirty = true;
                    }
                }
            });
        });
    });

    if config_dirty {
        app.save_config();
    }

    ui.add_space(14.0);

    // Live Activity Log Console Card
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("实时运行日志").size(15.0).strong().color(p.text_primary));
                ui.add_space(8.0);
                if segmented_chip(ui, p, "全部", app.log_filter.is_none()).clicked() {
                    app.log_filter = None;
                }
                if segmented_chip(ui, p, "成功", app.log_filter == Some(LogLevel::Success)).clicked() {
                    app.log_filter = Some(LogLevel::Success);
                }
                if segmented_chip(ui, p, "警告", app.log_filter == Some(LogLevel::Warn)).clicked() {
                    app.log_filter = Some(LogLevel::Warn);
                }
                if segmented_chip(ui, p, "错误", app.log_filter == Some(LogLevel::Error)).clicked() {
                    app.log_filter = Some(LogLevel::Error);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if studio_button(ui, p, "清空", Some(Icon::Trash), ButtonVariant::Subtle, !app.logs.is_empty()).clicked() {
                        app.logs.clear();
                    }
                    if studio_button(ui, p, "复制全部", Some(Icon::Copy), ButtonVariant::Secondary, !app.logs.is_empty()).clicked() {
                        let all: String = app
                            .logs
                            .iter()
                            .map(|l| format!("[{}] [{}] {}", l.timestamp, l.source, l.message))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(all);
                        app.push_toast(LogLevel::Info, "已复制全部运行日志", None);
                    }
                });
            });

            ui.add_space(10.0);

            let log_h = (ui.available_height() - 12.0).max(160.0);
            Frame::new()
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("activity_log_scroll")
                        .max_height(log_h)
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            let mut visible_count = 0usize;
                            for entry in &app.logs {
                                if let Some(filter) = app.log_filter {
                                    if entry.level != filter {
                                        continue;
                                    }
                                }
                                visible_count += 1;
                                let dot_color = match entry.level {
                                    LogLevel::Info => p.text_muted,
                                    LogLevel::Success => p.success,
                                    LogLevel::Warn => p.warning,
                                    LogLevel::Error => p.danger,
                                };
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 3.0, dot_color);
                                    ui.label(
                                        RichText::new(&entry.timestamp)
                                            .monospace()
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                    ui.label(
                                        RichText::new(format!("[{}]", entry.source))
                                            .monospace()
                                            .size(11.5)
                                            .strong()
                                            .color(p.accent_text),
                                    );
                                    ui.label(
                                        RichText::new(&entry.message)
                                            .monospace()
                                            .size(11.5)
                                            .color(if entry.level == LogLevel::Error {
                                                p.danger
                                            } else {
                                                p.text_primary
                                            }),
                                    );
                                });
                            }
                            if visible_count == 0 {
                                ui.label(
                                    RichText::new("暂无匹配的日志记录")
                                        .size(12.0)
                                        .color(p.text_muted),
                                );
                            }
                        });
                });
        });
    });
}
