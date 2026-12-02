use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::adb::{self, DeviceState, RemoteFileEntry};
use crate::app::{ActiveTab, LogLevel, ScrcpyDeskApp};
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    card_frame, fluent_menu_frame, fluent_menu_item, fluent_menu_separator, horizontal_divider,
    icon_action_button, studio_button, studio_text_edit, ButtonVariant,
};

/// Full-viewport File Manager (Left Bookmarks + Windows-Style Thumbnail Grid / List View + Full CRUD).
/// Images & screenshots render real small thumbnails right on each tile (no extra side preview panel!).
pub fn render(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let sidebar_w = 208.0;
    let gap = 16.0;
    let main_w = (total_w - sidebar_w - gap).max(480.0);

    let selected_online = app
        .selected_device()
        .filter(|d| d.state == DeviceState::Online)
        .cloned();

    let mut navigate_to: Option<String> = None;
    let mut remove_bookmark_idx: Option<usize> = None;
    let mut add_bookmark = false;
    let mut trigger_upload = false;
    let mut trigger_mkdir: Option<String> = None;
    let mut trigger_open: Option<RemoteFileEntry> = None;
    let mut trigger_download: Option<RemoteFileEntry> = None;
    let mut trigger_delete: Option<RemoteFileEntry> = None;
    let mut trigger_rename_start: Option<RemoteFileEntry> = None;
    let mut trigger_rename_commit: Option<(RemoteFileEntry, String)> = None;
    let mut open_file_ctx: Option<(Pos2, RemoteFileEntry)> = None;
    let mut trigger_back_deck = false;
    let mut view_mode_changed = false;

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
                                RichText::new("快捷书签")
                                    .size(13.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                        });

                        ui.add_space(4.0);

                        let bookmarks_snapshot = app.config.file_bookmarks.clone();
                        let bm_scroll_h = (total_h - 148.0).max(200.0);
                        egui::ScrollArea::vertical()
                            .id_salt("fm_bookmarks_scroll_v4")
                            .max_height(bm_scroll_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for (idx, bm) in bookmarks_snapshot.iter().enumerate() {
                                    let active = app.fm_current_dir == bm.path;
                                    ui.horizontal(|ui| {
                                        let btn_w = if idx >= 6 { inner_w - 26.0 } else { inner_w };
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
                            "返回主界面",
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

        // Main Full-Width File Explorer Area (Windows Thumbnail Grid / List View)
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

                        // Top Action & Path Bar
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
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

                            let path_w = (inner_w - 590.0).max(160.0);
                            let path_edit = studio_text_edit(
                                ui,
                                p,
                                &mut app.fm_current_dir,
                                path_w,
                                "/sdcard/Pictures/Screenshots",
                            );
                            if path_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                navigate_to = Some(app.fm_current_dir.clone());
                            }

                            studio_text_edit(ui, p, &mut app.fm_search, 128.0, "搜索文件名…");

                            // Grid (Thumbnails) vs List View Toggle
                            if icon_action_button(
                                ui,
                                p,
                                Icon::GridView,
                                "缩略图网格视图（图片显示小图）",
                                app.config.fm_grid_view,
                                false,
                                true,
                            )
                            .clicked()
                            {
                                if !app.config.fm_grid_view {
                                    app.config.fm_grid_view = true;
                                    view_mode_changed = true;
                                }
                            }
                            if icon_action_button(
                                ui,
                                p,
                                Icon::ListView,
                                "详细信息列表视图",
                                !app.config.fm_grid_view,
                                false,
                                true,
                            )
                            .clicked()
                            {
                                if app.config.fm_grid_view {
                                    app.config.fm_grid_view = false;
                                    view_mode_changed = true;
                                }
                            }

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

                        // Optional inline New Folder bar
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
                                if studio_button(
                                    ui,
                                    p,
                                    "创建",
                                    Some(Icon::Check),
                                    ButtonVariant::Primary,
                                    !app.fm_new_folder_name.trim().is_empty(),
                                )
                                .clicked()
                                {
                                    trigger_mkdir = Some(app.fm_new_folder_name.clone());
                                }
                                if studio_button(ui, p, "取消", None, ButtonVariant::Subtle, true).clicked() {
                                    app.fm_show_new_folder = false;
                                    app.fm_new_folder_name.clear();
                                }
                            });
                        }

                        // Optional inline Rename bar (CRUD Update!)
                        if let Some((entry, mut draft)) = app.fm_renaming.clone() {
                            let mut cancel_rename = false;
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("重命名「{}」→", entry.name))
                                        .size(12.5)
                                        .color(p.accent_text),
                                );
                                let te = studio_text_edit(ui, p, &mut draft, 240.0, "输入新名称…");
                                if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    trigger_rename_commit = Some((entry.clone(), draft.clone()));
                                }
                                if studio_button(
                                    ui,
                                    p,
                                    "确认改名",
                                    Some(Icon::Check),
                                    ButtonVariant::Primary,
                                    !draft.trim().is_empty() && draft.trim() != entry.name,
                                )
                                .clicked()
                                {
                                    trigger_rename_commit = Some((entry.clone(), draft.clone()));
                                }
                                if studio_button(ui, p, "取消", None, ButtonVariant::Subtle, true).clicked() {
                                    cancel_rename = true;
                                }
                            });
                            if cancel_rename {
                                app.fm_renaming = None;
                            } else if trigger_rename_commit.is_none() {
                                app.fm_renaming = Some((entry, draft));
                            }
                        }

                        horizontal_divider(ui, p);

                        // File Explorer Body
                        let extra_bar_h = if app.fm_show_new_folder { 40.0 } else { 0.0 }
                            + if app.fm_renaming.is_some() { 40.0 } else { 0.0 };
                        let body_h = (total_h - 196.0 - extra_bar_h).max(220.0);

                        if selected_online.is_none() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("请先连接一台已授权的 Android 设备以浏览文件")
                                        .size(14.0)
                                        .color(p.text_muted),
                                );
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
                            let entries: Vec<RemoteFileEntry> = app
                                .fm_entries
                                .iter()
                                .filter(|e| {
                                    filter.is_empty() || e.name.to_ascii_lowercase().contains(&filter)
                                })
                                .cloned()
                                .collect();
                            let serial = selected_online
                                .as_ref()
                                .map(|d| d.serial.clone())
                                .unwrap_or_default();

                            egui::ScrollArea::vertical()
                                .id_salt("fm_entries_scroll_v4")
                                .max_height(body_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if entries.is_empty() {
                                        ui.add_space(28.0);
                                        ui.vertical_centered(|ui| {
                                            ui.label(RichText::new("当前目录为空").size(13.0).color(p.text_muted));
                                        });
                                    } else if app.config.fm_grid_view {
                                        // Windows-Explorer Large-Thumbnail Grid View!
                                        let cols = ((inner_w / 152.0).floor() as usize).clamp(4, 7);
                                        let col_gap = 12.0;
                                        let tile_w = ((inner_w - 14.0 - col_gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
                                        let tile_h = 154.0;

                                        ui.spacing_mut().item_spacing = Vec2::splat(col_gap);
                                        for chunk in entries.chunks(cols) {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = col_gap;
                                                for entry in chunk {
                                                    if !entry.is_dir && adb::is_image_filename(&entry.name) {
                                                        app.request_file_thumbnail(&serial, entry);
                                                    }

                                                    let is_sel = app.fm_selected_path.as_deref()
                                                        == Some(entry.full_path.as_str());
                                                    let (rect, resp) = ui.allocate_exact_size(
                                                        Vec2::new(tile_w, tile_h),
                                                        Sense::click(),
                                                    );
                                                    let bg = if is_sel {
                                                        p.accent_soft
                                                    } else if resp.hovered() {
                                                        p.surface_hover
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    };
                                                    let border = if is_sel {
                                                        p.accent_border
                                                    } else if resp.hovered() {
                                                        p.border
                                                    } else {
                                                        Color32::TRANSPARENT
                                                    };
                                                    ui.painter().rect(
                                                        rect,
                                                        CornerRadius::same(12),
                                                        bg,
                                                        Stroke::new(1.0_f32, border),
                                                        StrokeKind::Inside,
                                                    );

                                                    // Thumbnail Well (104px tall)
                                                    let well = Rect::from_min_size(
                                                        Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
                                                        Vec2::new(rect.width() - 16.0, 102.0),
                                                    );
                                                    ui.painter().rect(
                                                        well,
                                                        CornerRadius::same(10),
                                                        p.surface_subtle,
                                                        Stroke::new(1.0_f32, if is_sel { p.accent_border } else { p.border }),
                                                        StrokeKind::Inside,
                                                    );

                                                    if let Some(tex) = app.fm_thumbnails.get(&entry.full_path) {
                                                        // Render real image thumbnail aspect-fitted inside `well`!
                                                        let ts = tex.size_vec2();
                                                        let avail = well.size() - Vec2::splat(10.0);
                                                        let scale = (avail.x / ts.x.max(1.0))
                                                            .min(avail.y / ts.y.max(1.0))
                                                            .min(1.0);
                                                        let img_rect = Rect::from_center_size(
                                                            well.center(),
                                                            ts * scale,
                                                        );
                                                        ui.painter().image(
                                                            tex.id(),
                                                            img_rect,
                                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                            Color32::WHITE,
                                                        );
                                                        draw_ext_badge(ui.painter(), well, &entry.name, Color32::from_rgba_unmultiplied(15, 23, 42, 185));
                                                    } else if entry.is_dir {
                                                        draw_icon(
                                                            ui.painter(),
                                                            Rect::from_center_size(well.center(), Vec2::splat(38.0)),
                                                            Icon::Folder,
                                                            Color32::from_rgb(0xF5, 0x9E, 0x0B),
                                                        );
                                                    } else if entry.name.to_ascii_lowercase().ends_with(".apk") {
                                                        draw_icon(
                                                            ui.painter(),
                                                            Rect::from_center_size(well.center(), Vec2::splat(34.0)),
                                                            Icon::Package,
                                                            p.success,
                                                        );
                                                        draw_ext_badge(ui.painter(), well, "APK", p.success);
                                                    } else {
                                                        draw_icon(
                                                            ui.painter(),
                                                            Rect::from_center_size(well.center(), Vec2::splat(32.0)),
                                                            Icon::File,
                                                            p.text_muted,
                                                        );
                                                        if adb::is_image_filename(&entry.name) {
                                                            draw_ext_badge(ui.painter(), well, &entry.name, p.accent);
                                                        }
                                                    }

                                                    // File name & size below well
                                                    let short: String = if entry.name.chars().count() > 15 {
                                                        format!("{}…", entry.name.chars().take(14).collect::<String>())
                                                    } else {
                                                        entry.name.clone()
                                                    };
                                                    ui.painter().text(
                                                        Pos2::new(rect.center().x, well.bottom() + 14.0),
                                                        Align2::CENTER_CENTER,
                                                        &short,
                                                        FontId::proportional(11.5),
                                                        p.text_primary,
                                                    );
                                                    let meta = if entry.is_dir {
                                                        "文件夹".to_string()
                                                    } else {
                                                        adb::format_file_size(entry.size_bytes)
                                                    };
                                                    ui.painter().text(
                                                        Pos2::new(rect.center().x, well.bottom() + 30.0),
                                                        Align2::CENTER_CENTER,
                                                        meta,
                                                        FontId::proportional(10.0),
                                                        p.text_muted,
                                                    );

                                                    if resp.hovered() {
                                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if resp.clicked() {
                                                        app.fm_selected_path = Some(entry.full_path.clone());
                                                    }
                                                    if resp.double_clicked() {
                                                        if entry.is_dir {
                                                            navigate_to = Some(entry.full_path.clone());
                                                        } else {
                                                            trigger_open = Some(entry.clone());
                                                        }
                                                    }
                                                    if resp.secondary_clicked() {
                                                        app.fm_selected_path = Some(entry.full_path.clone());
                                                        let pos = ui
                                                            .ctx()
                                                            .pointer_interact_pos()
                                                            .unwrap_or(rect.center());
                                                        open_file_ctx = Some((pos, entry.clone()));
                                                    }
                                                    resp.on_hover_text(format!("{}\n{}", entry.name, entry.modified));
                                                }
                                            });
                                        }
                                    } else {
                                        // Compact List View (with small 26×26 inline thumbnail for images!)
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        for entry in &entries {
                                            if !entry.is_dir && adb::is_image_filename(&entry.name) {
                                                app.request_file_thumbnail(&serial, entry);
                                            }
                                            let is_sel = app.fm_selected_path.as_deref()
                                                == Some(entry.full_path.as_str());
                                            Frame::new()
                                                .fill(if is_sel { p.accent_soft } else { p.surface_subtle })
                                                .stroke(Stroke::new(1.0_f32, if is_sel { p.accent_border } else { p.border }))
                                                .corner_radius(CornerRadius::same(9))
                                                .inner_margin(Margin::symmetric(12, 6))
                                                .show(ui, |ui| {
                                                    ui.set_width(inner_w - 30.0);
                                                    ui.horizontal(|ui| {
                                                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                                                        if let Some(tex) = app.fm_thumbnails.get(&entry.full_path) {
                                                            ui.painter().image(
                                                                tex.id(),
                                                                ir,
                                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                                Color32::WHITE,
                                                            );
                                                        } else {
                                                            let (ic, col) = if entry.is_dir {
                                                                (Icon::Folder, Color32::from_rgb(0xF5, 0x9E, 0x0B))
                                                            } else if entry.name.to_ascii_lowercase().ends_with(".apk") {
                                                                (Icon::Package, p.success)
                                                            } else {
                                                                (Icon::File, p.text_secondary)
                                                            };
                                                            draw_icon(ui.painter(), Rect::from_center_size(ir.center(), Vec2::splat(16.0)), ic, col);
                                                        }

                                                        let name_resp = ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&entry.name)
                                                                    .size(12.5)
                                                                    .strong()
                                                                    .color(p.text_primary),
                                                            )
                                                            .sense(Sense::click()),
                                                        );
                                                        if name_resp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        if name_resp.clicked() {
                                                            app.fm_selected_path = Some(entry.full_path.clone());
                                                        }
                                                        if name_resp.double_clicked() {
                                                            if entry.is_dir {
                                                                navigate_to = Some(entry.full_path.clone());
                                                            } else {
                                                                trigger_open = Some(entry.clone());
                                                            }
                                                        }
                                                        if name_resp.secondary_clicked() {
                                                            let pos = ui.ctx().pointer_interact_pos().unwrap_or(name_resp.rect.center());
                                                            open_file_ctx = Some((pos, entry.clone()));
                                                        }

                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            ui.spacing_mut().item_spacing.x = 6.0;
                                                            if icon_action_button(ui, p, Icon::Trash, "删除", false, true, true).clicked() {
                                                                trigger_delete = Some(entry.clone());
                                                            }
                                                            if icon_action_button(ui, p, Icon::Edit, "重命名", false, false, true).clicked() {
                                                                trigger_rename_start = Some(entry.clone());
                                                            }
                                                            if !entry.is_dir
                                                                && icon_action_button(ui, p, Icon::Download, "下载到电脑", false, false, true).clicked()
                                                            {
                                                                trigger_download = Some(entry.clone());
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
                                    }
                                });
                        }

                        // Clean Bottom Hint Strip
                        Frame::new()
                            .fill(p.accent_soft)
                            .stroke(Stroke::new(1.0_f32, p.accent_border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.set_width(inner_w - 30.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("图片/截图自动加载小图缩略图 · 双击打开查看 · 右键增删改查")
                                            .size(11.5)
                                            .color(p.accent_text),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new("拖入文件上传到当前目录 · 拖入 .apk 自动安装")
                                                .size(11.5)
                                                .strong()
                                                .color(p.accent_text),
                                        );
                                    });
                                });
                            });
                    });
                });
            },
        );
    });

    // Keyboard shortcuts (F2 rename, Delete remove) when no text input is focused
    if !ui.ctx().wants_keyboard_input() && app.fm_renaming.is_none() {
        if let Some(sel_path) = app.fm_selected_path.clone() {
            if let Some(sel_entry) = app
                .fm_entries
                .iter()
                .find(|e| e.full_path == sel_path)
                .cloned()
            {
                if ui.ctx().input(|i| i.key_pressed(egui::Key::F2)) {
                    trigger_rename_start = Some(sel_entry);
                } else if ui.ctx().input(|i| i.key_pressed(egui::Key::Delete)) {
                    trigger_delete = Some(sel_entry);
                }
            }
        }
    }

    // Theme-Adapted Fluent File Context Menu
    if app.file_context_menu.is_some() {
        render_file_fluent_context_menu(app, ui.ctx(), p);
    }

    if view_mode_changed {
        app.save_config();
    }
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
    if let Some(entry) = trigger_open {
        app.open_remote_file_in_os(&entry);
    }
    if let Some(entry) = trigger_download {
        app.download_remote_file(&entry);
    }
    if let Some(entry) = trigger_delete {
        app.delete_remote_entry(&entry);
    }
    if let Some(entry) = trigger_rename_start {
        let name = entry.name.clone();
        app.fm_renaming = Some((entry, name));
    }
    if let Some((entry, new_name)) = trigger_rename_commit {
        app.rename_remote_entry(&entry, &new_name);
    }
    if let Some(ctx_menu) = open_file_ctx {
        app.close_all_context_menus();
        app.file_context_menu = Some(ctx_menu);
    }
    if trigger_back_deck {
        app.switch_tab(ActiveTab::Deck);
    }
}

fn draw_ext_badge(painter: &egui::Painter, well: Rect, name_or_tag: &str, bg: Color32) {
    let ext = if name_or_tag.contains('.') {
        name_or_tag
            .rsplit('.')
            .next()
            .unwrap_or("IMG")
            .to_ascii_uppercase()
    } else {
        name_or_tag.to_string()
    };
    let badge_w = (ext.len() as f32 * 6.5 + 10.0).max(28.0);
    let badge = Rect::from_min_size(
        Pos2::new(well.right() - badge_w - 5.0, well.bottom() - 19.0),
        Vec2::new(badge_w, 15.0),
    );
    painter.rect_filled(badge, CornerRadius::same(4), bg);
    painter.text(
        badge.center(),
        Align2::CENTER_CENTER,
        ext,
        FontId::monospace(8.5),
        Color32::WHITE,
    );
}

fn render_file_fluent_context_menu(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let Some((pos, entry)) = app.file_context_menu.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    let menu_w = 204.0;
    let menu_h = 200.0;
    let clamped = Pos2::new(
        pos.x.min(screen.right() - menu_w - 20.0).max(8.0),
        pos.y.min(screen.bottom() - menu_h - 14.0).max(8.0),
    );

    enum FileAct {
        Open,
        Download,
        Rename,
        CopyPath,
        Delete,
        Close,
    }
    let mut act: Option<FileAct> = None;

    let area_resp = egui::Area::new(egui::Id::new("file_fluent_ctx_menu_v4"))
        .order(Order::Foreground)
        .fixed_pos(clamped)
        .show(ctx, |ui| {
            fluent_menu_frame(p).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;

                    let open_lbl = if entry.is_dir {
                        "打开文件夹"
                    } else if adb::is_image_filename(&entry.name) {
                        "打开 / 查看原图"
                    } else {
                        "使用系统程序打开"
                    };
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Folder), open_lbl, "双击", true, false).clicked() {
                        act = Some(FileAct::Open);
                    }
                    if !entry.is_dir
                        && fluent_menu_item(ui, p, menu_w, Some(Icon::Download), "下载到电脑…", "", false, false).clicked()
                    {
                        act = Some(FileAct::Download);
                    }
                    fluent_menu_separator(ui, p, menu_w);
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Edit), "重命名", "F2", false, false).clicked() {
                        act = Some(FileAct::Rename);
                    }
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Copy), "复制设备路径", "", false, false).clicked() {
                        act = Some(FileAct::CopyPath);
                    }
                    fluent_menu_separator(ui, p, menu_w);
                    if fluent_menu_item(ui, p, menu_w, Some(Icon::Trash), "删除文件", "Del", false, true).clicked() {
                        act = Some(FileAct::Delete);
                    }
                });
            });
        })
        .response;

    if act.is_none()
        && ctx.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || (i.pointer.any_click()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pt| !area_resp.rect.contains(pt)))
        })
    {
        act = Some(FileAct::Close);
    }

    if let Some(a) = act {
        app.file_context_menu = None;
        match a {
            FileAct::Open => {
                app.open_remote_file_in_os(&entry);
            }
            FileAct::Download => {
                app.download_remote_file(&entry);
            }
            FileAct::Rename => {
                let name = entry.name.clone();
                app.fm_renaming = Some((entry, name));
            }
            FileAct::CopyPath => {
                ctx.copy_text(entry.full_path.clone());
                app.push_toast(LogLevel::Info, format!("已复制路径：{}", entry.full_path), None);
            }
            FileAct::Delete => {
                app.delete_remote_entry(&entry);
            }
            FileAct::Close => {}
        }
    }
}
