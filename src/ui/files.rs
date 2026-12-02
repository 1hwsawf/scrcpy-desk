use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, RichText, Sense,
    Stroke, Ui, Vec2,
};

use crate::adb::{self, DeviceState, RemoteFileEntry};
use crate::app::{ActiveTab, ScrcpyDeskApp};
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, horizontal_divider, icon_action_button, studio_button, studio_text_edit,
    ButtonVariant,
};

/// Full-viewport File Manager view (bookmarks sidebar + directory browser + drag-and-drop).
/// Clean, dedicated workspace with zero redundant chrome.
pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let sidebar_w = 212.0;
    let gap = 16.0;
    let main_w = (total_w - sidebar_w - gap).max(460.0);

    let selected_online = app
        .selected_device()
        .filter(|d| d.state == DeviceState::Online)
        .cloned();

    let mut navigate_to: Option<String> = None;
    let mut remove_bookmark_idx: Option<usize> = None;
    let mut add_bookmark = false;
    let mut trigger_upload = false;
    let mut trigger_mkdir: Option<String> = None;
    let mut trigger_download: Option<RemoteFileEntry> = None;
    let mut trigger_delete: Option<RemoteFileEntry> = None;
    let mut trigger_back_deck = false;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Left Bookmarks Sidebar
        ui.allocate_ui_with_layout(
            Vec2::new(sidebar_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                card_frame(p).inner_margin(Margin::same(14)).show(ui, |ui| {
                    let inner_w = sidebar_w - 30.0;
                    ui.set_width(inner_w);
                    ui.set_min_height((total_h - 30.0).max(460.0));
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 6.0;

                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            draw_icon(ui.painter(), r, Icon::Bookmark, p.accent);
                            ui.label(
                                RichText::new("目录书签")
                                    .size(13.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                        });

                        ui.add_space(4.0);

                        let bookmarks_snapshot = app.config.file_bookmarks.clone();
                        let bm_scroll_h = (total_h - 148.0).max(200.0);
                        egui::ScrollArea::vertical()
                            .id_salt("fm_bookmarks_scroll")
                            .max_height(bm_scroll_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for (idx, bm) in bookmarks_snapshot.iter().enumerate() {
                                    let active = app.fm_current_dir == bm.path;
                                    ui.horizontal(|ui| {
                                        let btn_w = if idx >= 6 { inner_w - 28.0 } else { inner_w };
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(btn_w, 34.0),
                                            Sense::click(),
                                        );
                                        let bg = if active {
                                            p.accent_soft
                                        } else if resp.hovered() {
                                            p.surface_hover
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let fg = if active { p.accent_text } else { p.text_primary };
                                        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
                                        let ic_rect = Rect::from_center_size(
                                            Pos2::new(rect.left() + 14.0, rect.center().y),
                                            Vec2::splat(14.0),
                                        );
                                        draw_icon(
                                            ui.painter(),
                                            ic_rect,
                                            Icon::Folder,
                                            if active { p.accent } else { p.text_muted },
                                        );
                                        ui.painter().text(
                                            Pos2::new(rect.left() + 28.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            &bm.name,
                                            FontId::proportional(12.5),
                                            fg,
                                        );
                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if resp.on_hover_text(&bm.path).clicked() {
                                            navigate_to = Some(bm.path.clone());
                                        }

                                        if idx >= 6 {
                                            let (xr, xresp) = ui.allocate_exact_size(
                                                Vec2::splat(22.0),
                                                Sense::click(),
                                            );
                                            draw_icon(
                                                ui.painter(),
                                                Rect::from_center_size(xr.center(), Vec2::splat(11.0)),
                                                Icon::Close,
                                                if xresp.hovered() { p.danger } else { p.text_muted },
                                            );
                                            if xresp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if xresp.on_hover_text("删除书签").clicked() {
                                                remove_bookmark_idx = Some(idx);
                                            }
                                        }
                                    });
                                }
                            });

                        ui.add_space(8.0);
                        horizontal_divider(ui, p);
                        ui.add_space(6.0);

                        if studio_button(
                            ui,
                            p,
                            "收藏当前目录",
                            Some(Icon::Bookmark),
                            ButtonVariant::Subtle,
                            true,
                        )
                        .clicked()
                        {
                            add_bookmark = true;
                        }
                        if studio_button(
                            ui,
                            p,
                            "返回控制舱",
                            Some(Icon::Back),
                            ButtonVariant::Secondary,
                            true,
                        )
                        .clicked()
                        {
                            trigger_back_deck = true;
                        }
                    });
                });
            },
        );

        // Right Full File Browser Area
        ui.allocate_ui_with_layout(
            Vec2::new(main_w, total_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                card_frame(p).inner_margin(Margin::same(16)).show(ui, |ui| {
                    let inner_w = main_w - 34.0;
                    ui.set_width(inner_w);
                    ui.set_min_height((total_h - 34.0).max(460.0));
                    ui.vertical(|ui| {
                        ui.set_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 10.0;

                        // Path & Action Bar
                        ui.horizontal(|ui| {
                            if studio_button(
                                ui,
                                p,
                                "上级",
                                Some(Icon::Back),
                                ButtonVariant::Secondary,
                                app.fm_current_dir != "/sdcard" && app.fm_current_dir != "/",
                            )
                            .clicked()
                            {
                                navigate_to = Some(adb::parent_remote_path(&app.fm_current_dir));
                            }

                            let path_w = (inner_w - 505.0).max(150.0);
                            let path_edit = studio_text_edit(
                                ui,
                                p,
                                &mut app.fm_current_dir,
                                path_w,
                                "/sdcard/Download",
                            );
                            if path_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                navigate_to = Some(app.fm_current_dir.clone());
                            }

                            studio_text_edit(ui, p, &mut app.fm_search, 110.0, "筛选文件名…");

                            if icon_action_button(
                                ui,
                                p,
                                Icon::Refresh,
                                "刷新当前目录",
                                false,
                                false,
                                !app.fm_loading,
                            )
                            .clicked()
                            {
                                navigate_to = Some(app.fm_current_dir.clone());
                            }

                            if studio_button(
                                ui,
                                p,
                                "新建目录",
                                Some(Icon::Plus),
                                ButtonVariant::Secondary,
                                selected_online.is_some(),
                            )
                            .clicked()
                            {
                                app.fm_show_new_folder = !app.fm_show_new_folder;
                            }

                            if studio_button(
                                ui,
                                p,
                                "上传文件",
                                Some(Icon::Upload),
                                ButtonVariant::Primary,
                                selected_online.is_some(),
                            )
                            .clicked()
                            {
                                trigger_upload = true;
                            }
                        });

                        // Optional inline new-folder bar
                        if app.fm_show_new_folder {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("新文件夹名称").size(12.5).color(p.text_secondary));
                                let te = studio_text_edit(
                                    ui,
                                    p,
                                    &mut app.fm_new_folder_name,
                                    220.0,
                                    "输入文件夹名…",
                                );
                                if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    trigger_mkdir = Some(app.fm_new_folder_name.clone());
                                }
                                if studio_button(ui, p, "创建", Some(Icon::Check), ButtonVariant::Primary, !app.fm_new_folder_name.trim().is_empty()).clicked() {
                                    trigger_mkdir = Some(app.fm_new_folder_name.clone());
                                }
                                if studio_button(ui, p, "取消", None, ButtonVariant::Subtle, true).clicked() {
                                    app.fm_show_new_folder = false;
                                    app.fm_new_folder_name.clear();
                                }
                            });
                        }

                        horizontal_divider(ui, p);

                        // File List Body
                        let list_h = (total_h - 196.0).max(240.0);
                        if selected_online.is_none() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("请先连接一台已授权的 Android 设备以浏览文件").size(14.0).color(p.text_muted));
                            });
                        } else if app.fm_loading {
                            ui.add_space(24.0);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("正在读取手机目录…").size(13.0).color(p.text_secondary));
                            });
                        } else if let Some(err) = &app.fm_error {
                            ui.label(RichText::new(format!("读取目录失败：{}", err)).size(12.5).color(p.danger));
                        } else {
                            let filter = app.fm_search.trim().to_ascii_lowercase();
                            let entries = app.fm_entries.clone();

                            egui::ScrollArea::vertical()
                                .id_salt("fm_entries_scroll")
                                .max_height(list_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    let mut shown = 0usize;

                                    for entry in &entries {
                                        if !filter.is_empty()
                                            && !entry.name.to_ascii_lowercase().contains(&filter)
                                        {
                                            continue;
                                        }
                                        shown += 1;

                                        Frame::new()
                                            .fill(p.surface_subtle)
                                            .stroke(Stroke::new(1.0_f32, p.border))
                                            .corner_radius(CornerRadius::same(9))
                                            .inner_margin(Margin::symmetric(12, 7))
                                            .show(ui, |ui| {
                                                ui.set_width(inner_w - 30.0);
                                                ui.horizontal(|ui| {
                                                    let ic = if entry.is_dir {
                                                        Icon::Folder
                                                    } else if entry.name.to_ascii_lowercase().ends_with(".apk") {
                                                        Icon::Package
                                                    } else {
                                                        Icon::File
                                                    };
                                                    let ic_col = if entry.is_dir {
                                                        p.accent
                                                    } else if entry.name.to_ascii_lowercase().ends_with(".apk") {
                                                        p.success
                                                    } else {
                                                        p.text_secondary
                                                    };
                                                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                                    draw_icon(ui.painter(), ir, ic, ic_col);

                                                    let name_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&entry.name)
                                                                .size(13.0)
                                                                .strong()
                                                                .color(p.text_primary),
                                                        )
                                                        .sense(Sense::click()),
                                                    );
                                                    if entry.is_dir {
                                                        if name_resp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        if name_resp.clicked() || name_resp.double_clicked() {
                                                            navigate_to = Some(entry.full_path.clone());
                                                        }
                                                    }

                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.spacing_mut().item_spacing.x = 8.0;

                                                        if icon_action_button(ui, p, Icon::Trash, "删除", false, true, true).clicked() {
                                                            trigger_delete = Some(entry.clone());
                                                        }
                                                        if !entry.is_dir
                                                            && icon_action_button(ui, p, Icon::Download, "下载到电脑", false, false, true).clicked()
                                                        {
                                                            trigger_download = Some(entry.clone());
                                                        }
                                                        if entry.is_dir
                                                            && studio_button(ui, p, "打开", None, ButtonVariant::Subtle, true).clicked()
                                                        {
                                                            navigate_to = Some(entry.full_path.clone());
                                                        }

                                                        ui.label(
                                                            RichText::new(&entry.modified)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(p.text_muted),
                                                        );
                                                        let size_txt = if entry.is_dir {
                                                            "文件夹".to_string()
                                                        } else {
                                                            adb::format_file_size(entry.size_bytes)
                                                        };
                                                        ui.label(
                                                            RichText::new(size_txt)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(p.text_secondary),
                                                        );
                                                    });
                                                });
                                            });
                                    }

                                    if shown == 0 {
                                        ui.add_space(24.0);
                                        ui.vertical_centered(|ui| {
                                            ui.label(RichText::new("当前目录为空").size(13.0).color(p.text_muted));
                                        });
                                    }
                                });
                        }

                        // Clean Drag & Drop hint footer
                        Frame::new()
                            .fill(p.accent_soft)
                            .stroke(Stroke::new(1.0_f32, p.accent_border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.set_width(inner_w - 30.0);
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    draw_icon(ui.painter(), r, Icon::Upload, p.accent);
                                    ui.label(
                                        RichText::new(format!(
                                            "拖拽任意文件到窗口 → 自动上传至 {} ｜ 拖拽 .apk 文件 → 默认自动安装到设备",
                                            app.fm_current_dir
                                        ))
                                        .size(12.0)
                                        .color(p.accent_text),
                                    );
                                });
                            });
                    });
                });
            },
        );
    });

    if let Some(dir) = navigate_to {
        app.load_remote_dir(&dir);
    }
    if let Some(idx) = remove_bookmark_idx {
        if idx < app.config.file_bookmarks.len() {
            app.config.file_bookmarks.remove(idx);
            app.save_config();
        }
    }
    if add_bookmark {
        app.add_current_dir_bookmark();
    }
    if trigger_upload {
        if let Some(dev) = selected_online {
            let cur = app.fm_current_dir.clone();
            app.pick_and_push_file_to(&dev.serial, &cur);
        }
    }
    if let Some(name) = trigger_mkdir {
        app.create_remote_folder(&name);
        app.fm_show_new_folder = false;
        app.fm_new_folder_name.clear();
    }
    if let Some(entry) = trigger_download {
        app.download_remote_file(&entry);
    }
    if let Some(entry) = trigger_delete {
        app.delete_remote_entry(&entry);
    }
    if trigger_back_deck {
        app.switch_tab(ActiveTab::Deck);
    }
}
