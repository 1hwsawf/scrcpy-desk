use std::time::Instant;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2,
};

use crate::adb::{self, DeviceState, RemoteFileEntry};
use crate::app::{ActiveTab, FileSortBy, ScrcpyDeskApp};
use crate::i18n::t;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, ButtonVariant};

pub fn render_files_sheet(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let sheet_rect = screen;

    let selected = app.selected_device().cloned();
    let is_online = selected
        .as_ref()
        .is_some_and(|d| d.state == DeviceState::Online);
    let serial = selected.as_ref().map(|d| d.serial.clone()).unwrap_or_default();

    // Keyboard shortcuts: Esc exits multi-select first, then closes Files / F2 Rename / Delete
    let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && app.fm_renaming.is_none()
        && !app.fm_show_new_folder
        && app.file_context_menu.is_none();
    let mut close_sheet = false;
    if esc_pressed {
        if app.fm_multi_select {
            app.fm_multi_select = false;
            app.fm_selected_paths.clear();
        } else if !app.fm_search.is_empty() {
            app.fm_search.clear();
        } else {
            close_sheet = true;
        }
    }

    if app.fm_renaming.is_none() && !app.fm_show_new_folder {
        if let Some(sel_path) = app.fm_selected_path.clone() {
            if let Some(entry) = app.fm_entries.iter().find(|e| e.full_path == sel_path).cloned() {
                if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
                    app.fm_renaming = Some((entry.clone(), entry.name.clone()));
                } else if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
                    app.delete_remote_entry(&entry);
                }
            }
        }
    }

    let mut nav_dir: Option<String> = None;
    let mut open_entry: Option<RemoteFileEntry> = None;
    let mut install_apk: Option<RemoteFileEntry> = None;
    let mut open_ctx: Option<(Pos2, RemoteFileEntry)> = None;
    let mut do_upload = false;
    let mut do_add_bm = false;
    let mut batch_download = false;
    let mut batch_delete = false;

    let full_bg = p.canvas;

    // Smooth 220ms cubic-out entrance animation (matches Settings feel)
    let open_t = (app.tab_switched_at.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0);
    if open_t < 1.0 {
        ctx.request_repaint();
    }
    let ease = 1.0 - (1.0 - open_t).powi(3);
    let y_off = (1.0 - ease) * 24.0;
    let mut right_click_consumed = false;

    egui::Area::new(egui::Id::new("files_sheet_v6"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(sheet_rect.left(), sheet_rect.top() + y_off))
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(ease);
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            Frame::new()
                .fill(full_bg)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin {
                    left: 16,
                    right: 16,
                    top: 12,
                    bottom: 20,
                })
                .show(ui, |ui| {
                    let inner = sheet_rect.size() - Vec2::new(32.0, 32.0);
                    ui.set_min_size(inner);
                    ui.set_max_size(inner);

                    // 1. Files by Google Top App Bar: [←] 文件极客   [⊞/≡] [↻]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (br, bresp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                        ui.painter().circle_filled(
                            br.center(),
                            20.0,
                            if bresp.hovered() { p.surface_hover } else { p.surface_subtle },
                        );
                        if bresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(br.center(), Vec2::splat(20.0)),
                            if app.fm_multi_select { Icon::Close } else { Icon::ArrowBack },
                            p.text_primary,
                        );
                        if bresp.clicked() {
                            if app.fm_multi_select {
                                app.fm_multi_select = false;
                                app.fm_selected_paths.clear();
                            } else if app.fm_current_dir != "/sdcard" && app.fm_current_dir != "/" {
                                nav_dir = Some(adb::parent_remote_path(&app.fm_current_dir));
                            } else {
                                close_sheet = true;
                            }
                        }

                        if app.fm_multi_select {
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    t(lang, "已选择", "Selected"),
                                    app.fm_selected_paths.len()
                                ))
                                .size(22.0)
                                .strong()
                                .color(p.text_primary),
                            );
                        } else {
                            ui.label(
                                RichText::new(t(lang, "文件极客", "Files"))
                                    .size(22.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            if small_icon_btn(ui, p, Icon::Refresh, t(lang, "刷新目录", "Refresh")).clicked() {
                                nav_dir = Some(app.fm_current_dir.clone());
                            }

                            let view_icon = if app.config.fm_grid_view {
                                Icon::ListView
                            } else {
                                Icon::GridView
                            };
                            let view_tip = if app.config.fm_grid_view {
                                t(lang, "切换为列表视图", "Switch to List View")
                            } else {
                                t(lang, "切换为缩略图网格", "Switch to Thumbnail Grid")
                            };
                            if small_icon_btn(ui, p, view_icon, view_tip).clicked() {
                                app.config.fm_grid_view = !app.config.fm_grid_view;
                                app.save_config();
                            }
                        });
                    });

                    ui.add_space(12.0);

                    // 2. Files by Google Full-Pill Search Bar (50dp)
                    let search_stroke = if p.is_dark {
                        Stroke::NONE
                    } else {
                        Stroke::new(1.0_f32, p.border)
                    };
                    Frame::new()
                        .fill(if p.is_dark { p.surface_subtle } else { Color32::WHITE })
                        .stroke(search_stroke)
                        .corner_radius(CornerRadius::same(25))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                                draw_icon(ui.painter(), ic_r, Icon::Search, p.text_secondary);
                                ui.add_space(8.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut app.fm_search)
                                        .frame(false)
                                        .font(FontId::proportional(15.0))
                                        .desired_width((ui.available_width() - 26.0).max(120.0))
                                        .hint_text(
                                            RichText::new(t(lang, "搜索手机文件...", "Search files..."))
                                                .size(15.0)
                                                .color(p.text_muted),
                                        ),
                                );
                                if !app.fm_search.is_empty() {
                                    let (cr, cresp) =
                                        ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                                    draw_icon(ui.painter(), cr, Icon::Close, p.text_muted);
                                    if cresp.clicked() {
                                        app.fm_search.clear();
                                    }
                                }
                            });
                        });

                    ui.add_space(12.0);

                    // 3. Internal Storage Breadcrumb + Sort Control
                    ui.horizontal(|ui| {
                        if app.fm_current_dir != "/sdcard" && app.fm_current_dir != "/" {
                            if ui.small_button("↑").on_hover_text(t(lang, "上级目录", "Parent")).clicked() {
                                nav_dir = Some(adb::parent_remote_path(&app.fm_current_dir));
                            }
                        }
                        let crumb_short = app
                            .fm_current_dir
                            .strip_prefix("/sdcard/")
                            .map(|r| format!("内部存储 › {}", r.replace('/', " › ")))
                            .unwrap_or_else(|| {
                                if app.fm_current_dir == "/sdcard" {
                                    t(lang, "内部存储空间", "Internal Storage").to_string()
                                } else {
                                    app.fm_current_dir.clone()
                                }
                            });
                        ui.label(
                            RichText::new(crumb_short)
                                .size(13.0)
                                .strong()
                                .color(p.text_secondary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let sort_lbl = match app.fm_sort_by {
                                FileSortBy::Name => t(lang, "名称", "Name"),
                                FileSortBy::Modified => t(lang, "时间", "Time"),
                                FileSortBy::Size => t(lang, "大小", "Size"),
                            };
                            let arrow = if app.fm_sort_desc { "↓" } else { "↑" };
                            let sort_resp = ui
                                .small_button(format!("{}{}", sort_lbl, arrow))
                                .on_hover_text(t(
                                    lang,
                                    "点击切换排序方式（右键切换升/降序）",
                                    "Click to cycle sort (Right-click to flip order)",
                                ));
                            if sort_resp.clicked() {
                                app.fm_sort_by = match app.fm_sort_by {
                                    FileSortBy::Name => FileSortBy::Modified,
                                    FileSortBy::Modified => FileSortBy::Size,
                                    FileSortBy::Size => FileSortBy::Name,
                                };
                            }
                            if sort_resp.secondary_clicked() {
                                app.fm_sort_desc = !app.fm_sort_desc;
                                right_click_consumed = true;
                            }
                        });
                    });

                    // Inline New Folder bar
                    if app.fm_show_new_folder {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut app.fm_new_folder_name)
                                    .desired_width(ui.available_width() - 110.0)
                                    .hint_text(t(lang, "输入新文件夹名", "New folder name")),
                            );
                            let create = ui.button(t(lang, "创建", "Create")).clicked()
                                || (te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if create {
                                let name = app.fm_new_folder_name.clone();
                                app.create_remote_folder(&name);
                                app.fm_show_new_folder = false;
                            }
                            if ui.button("×").clicked() {
                                app.fm_show_new_folder = false;
                            }
                        });
                    }

                    // Inline Rename bar
                    if let Some((entry, mut draft)) = app.fm_renaming.clone() {
                        ui.add_space(4.0);
                        let mut commit = false;
                        let mut cancel = false;
                        ui.horizontal(|ui| {
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut draft)
                                    .desired_width(ui.available_width() - 110.0),
                            );
                            if ui.button(t(lang, "重命名", "Rename")).clicked()
                                || (te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                            {
                                commit = true;
                            }
                            if ui.button("×").clicked() {
                                cancel = true;
                            }
                        });
                        if commit {
                            app.rename_remote_entry(&entry, &draft);
                            app.fm_renaming = None;
                        } else if cancel {
                            app.fm_renaming = None;
                        } else {
                            app.fm_renaming = Some((entry, draft));
                        }
                    }

                    ui.add_space(4.0);

                    // 4. Scrollable Files by Google Categories (root only) + File List / Grid
                    let list_h = (ui.available_height() - 56.0).max(160.0);
                    let q = app.fm_search.trim().to_lowercase();
                    let mut entries: Vec<RemoteFileEntry> = app
                        .fm_entries
                        .iter()
                        .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q))
                        .cloned()
                        .collect();
                    let sort_by = app.fm_sort_by;
                    let sort_desc = app.fm_sort_desc;
                    entries.sort_by(|a, b| {
                        // Always keep folders grouped above files
                        match (a.is_dir, b.is_dir) {
                            (true, false) => return std::cmp::Ordering::Less,
                            (false, true) => return std::cmp::Ordering::Greater,
                            _ => {}
                        }
                        let ord = match sort_by {
                            FileSortBy::Name => a
                                .name
                                .to_ascii_lowercase()
                                .cmp(&b.name.to_ascii_lowercase()),
                            FileSortBy::Modified => a.modified.cmp(&b.modified),
                            FileSortBy::Size => a.size_bytes.cmp(&b.size_bytes),
                        };
                        if sort_desc {
                            ord.reverse()
                        } else {
                            ord
                        }
                    });

                    egui::ScrollArea::vertical()
                        .id_salt("fm_entries_scroll_v6")
                        .max_height(list_h)
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            // Files by Google 2x3 Category Cards Grid (scrolls smoothly with the list!)
                            if app.fm_current_dir == "/sdcard" && app.fm_search.trim().is_empty() {
                                ui.label(
                                    RichText::new(t(lang, "类别", "Categories"))
                                        .size(13.0)
                                        .strong()
                                        .color(p.text_secondary),
                                );
                                ui.add_space(6.0);

                                let tonal = |lb: Color32, lf: Color32, db: Color32, df: Color32| {
                                    if p.is_dark { (db, df) } else { (lb, lf) }
                                };
                                let cats: [(&str, &str, &str, Icon, (Color32, Color32)); 6] = [
                                    (
                                        t(lang, "下载", "Downloads"),
                                        "/sdcard/Download",
                                        "",
                                        Icon::Download,
                                        tonal(Color32::from_rgb(0xD3, 0xE3, 0xFD), Color32::from_rgb(0x0B, 0x57, 0xD0), Color32::from_rgb(0x1E, 0x3A, 0x68), Color32::from_rgb(0xA8, 0xC7, 0xFA)),
                                    ),
                                    (
                                        t(lang, "图片", "Images"),
                                        "/sdcard/DCIM",
                                        "",
                                        Icon::Camera,
                                        tonal(Color32::from_rgb(0xCE, 0xEA, 0xD6), Color32::from_rgb(0x13, 0x73, 0x33), Color32::from_rgb(0x18, 0x3A, 0x26), Color32::from_rgb(0x81, 0xC9, 0x95)),
                                    ),
                                    (
                                        t(lang, "视频", "Videos"),
                                        "/sdcard/Movies",
                                        "",
                                        Icon::Play,
                                        tonal(Color32::from_rgb(0xFA, 0xD2, 0xCF), Color32::from_rgb(0xC5, 0x22, 0x1F), Color32::from_rgb(0x4E, 0x20, 0x20), Color32::from_rgb(0xF6, 0xAE, 0xA9)),
                                    ),
                                    (
                                        t(lang, "音频", "Audio"),
                                        "/sdcard/Music",
                                        "",
                                        Icon::AndroidVolume,
                                        tonal(Color32::from_rgb(0xFE, 0xE2, 0xB3), Color32::from_rgb(0xB0, 0x60, 0x00), Color32::from_rgb(0x47, 0x2F, 0x16), Color32::from_rgb(0xFD, 0xD6, 0x63)),
                                    ),
                                    (
                                        t(lang, "文档", "Documents"),
                                        "/sdcard/Documents",
                                        "",
                                        Icon::File,
                                        tonal(Color32::from_rgb(0xE8, 0xDD, 0xFC), Color32::from_rgb(0x65, 0x1F, 0xFF), Color32::from_rgb(0x36, 0x26, 0x56), Color32::from_rgb(0xD3, 0xB8, 0xFF)),
                                    ),
                                    (
                                        t(lang, "安装包", "Apps / APKs"),
                                        "/sdcard/Download",
                                        ".apk",
                                        Icon::Package,
                                        tonal(Color32::from_rgb(0xCB, 0xF0, 0xF8), Color32::from_rgb(0x00, 0x7B, 0x83), Color32::from_rgb(0x16, 0x3B, 0x42), Color32::from_rgb(0x78, 0xD9, 0xEC)),
                                    ),
                                ];

                                let gap = 8.0_f32;
                                let card_w = ((ui.available_width() - gap) * 0.5).max(120.0);
                                for row_cats in cats.chunks(2) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        for (lbl, path, filter_q, ic, (cbg, cfg)) in row_cats {
                                            let (cr, cresp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, 52.0),
                                                Sense::click(),
                                            );
                                            let hov = ui.ctx().animate_bool_responsive(
                                                cresp.id.with("fg_cat"),
                                                cresp.hovered(),
                                            );
                                            let fill = if hov > 0.01 {
                                                egui::lerp(
                                                    egui::Rgba::from(p.surface)..=egui::Rgba::from(p.surface_subtle),
                                                    hov,
                                                )
                                                .into()
                                            } else {
                                                p.surface
                                            };
                                            ui.painter().rect_filled(cr, CornerRadius::same(16), fill);
                                            let ic_c = Pos2::new(cr.left() + 26.0, cr.center().y);
                                            ui.painter().circle_filled(ic_c, 16.0, *cbg);
                                            draw_icon(
                                                ui.painter(),
                                                Rect::from_center_size(ic_c, Vec2::splat(16.0)),
                                                *ic,
                                                *cfg,
                                            );
                                            ui.painter().text(
                                                Pos2::new(cr.left() + 50.0, cr.center().y),
                                                Align2::LEFT_CENTER,
                                                *lbl,
                                                FontId::proportional(14.0),
                                                p.text_primary,
                                            );
                                            if cresp.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if cresp.clicked() {
                                                nav_dir = Some((*path).to_string());
                                                if !filter_q.is_empty() {
                                                    app.fm_search = (*filter_q).to_string();
                                                }
                                            }
                                        }
                                    });
                                    ui.add_space(6.0);
                                }
                                ui.add_space(8.0);
                            }
                            if !is_online {
                                ui.add_space(40.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(t(lang, "请先连接手机设备", "Connect a device first"))
                                            .size(13.0)
                                            .color(p.text_muted),
                                    );
                                });
                            } else if app.fm_loading && entries.is_empty() {
                                ui.add_space(40.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(t(lang, "正在读取目录...", "Loading directory..."))
                                            .size(12.5)
                                            .color(p.text_muted),
                                    );
                                });
                            } else if let Some(err) = &app.fm_error {
                                ui.label(RichText::new(err).size(12.0).color(p.danger));
                            } else if entries.is_empty() {
                                ui.add_space(40.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(t(lang, "当前目录为空（支持直接拖入文件）", "Empty folder (drag & drop files here)"))
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                });
                            } else if app.config.fm_grid_view {
                                // 3-column Thumbnail Grid: single-click opens, long-press (~320ms) or Ctrl+Click enters multi-select
                                let pointer_down = ctx.input(|i| i.pointer.primary_down());
                                let pointer_pos = ctx.input(|i| i.pointer.latest_pos());
                                let ctrl_held = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                let long_press_cooldown = app
                                    .fm_long_press_triggered_at
                                    .is_some_and(|t| t.elapsed().as_millis() < 280);
                                let cols = 3usize;
                                let cell_w = ((ui.available_width() - 16.0) / cols as f32).max(96.0);
                                for chunk in entries.chunks(cols) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        for entry in chunk {
                                            let thumb = app.fm_thumbnails.get(&entry.full_path).cloned();
                                            let is_sel = if app.fm_multi_select {
                                                app.fm_selected_paths.contains(&entry.full_path)
                                            } else {
                                                app.fm_selected_path.as_deref()
                                                    == Some(entry.full_path.as_str())
                                            };
                                            let resp = draw_grid_file_cell(
                                                ui,
                                                p,
                                                entry,
                                                thumb.as_ref(),
                                                cell_w,
                                                is_sel,
                                                app.fm_multi_select,
                                            );
                                            if !entry.is_dir
                                                && adb::is_image_filename(&entry.name)
                                                && ui.is_rect_visible(resp.rect)
                                            {
                                                app.request_file_thumbnail(&serial, entry);
                                            }

                                            // Long-press (~320ms, movement < 12px) enters multi-select & selects item
                                            if !app.fm_multi_select && resp.is_pointer_button_down_on() {
                                                if let Some(pos) = pointer_pos {
                                                    match &app.fm_hold_candidate {
                                                        Some((path, started, start_pos)) if path == &entry.full_path => {
                                                            if pos.distance(*start_pos) < 12.0 {
                                                                let elapsed = started.elapsed().as_millis() as f32;
                                                                let prog = (elapsed / 320.0).clamp(0.0, 1.0);
                                                                if prog > 0.2 {
                                                                    let bar_w = (resp.rect.width() - 16.0) * prog;
                                                                    let bar_r = Rect::from_min_size(
                                                                        Pos2::new(resp.rect.left() + 8.0, resp.rect.bottom() - 4.0),
                                                                        Vec2::new(bar_w, 3.0),
                                                                    );
                                                                    ui.painter().rect_filled(bar_r, CornerRadius::same(2), p.accent);
                                                                }
                                                                if elapsed >= 320.0 {
                                                                    app.fm_multi_select = true;
                                                                    app.fm_selected_paths.insert(entry.full_path.clone());
                                                                    app.fm_hold_candidate = None;
                                                                    app.fm_long_press_triggered_at = Some(Instant::now());
                                                                }
                                                            } else {
                                                                app.fm_hold_candidate = None;
                                                            }
                                                        }
                                                        _ => {
                                                            app.fm_hold_candidate = Some((
                                                                entry.full_path.clone(),
                                                                Instant::now(),
                                                                pos,
                                                            ));
                                                        }
                                                    }
                                                }
                                            }

                                            if resp.clicked() && !long_press_cooldown {
                                                if app.fm_multi_select || ctrl_held {
                                                    app.fm_multi_select = true;
                                                    if !app.fm_selected_paths.remove(&entry.full_path) {
                                                        app.fm_selected_paths.insert(entry.full_path.clone());
                                                    }
                                                } else if entry.is_dir {
                                                    nav_dir = Some(entry.full_path.clone());
                                                } else if entry.name.to_ascii_lowercase().ends_with(".apk") {
                                                    app.fm_selected_path = Some(entry.full_path.clone());
                                                    install_apk = Some(entry.clone());
                                                } else {
                                                    app.fm_selected_path = Some(entry.full_path.clone());
                                                    open_entry = Some(entry.clone());
                                                }
                                            }
                                            if resp.secondary_clicked() {
                                                right_click_consumed = true;
                                                let pos = ctx
                                                    .pointer_interact_pos()
                                                    .unwrap_or(Pos2::new(resp.rect.center().x, resp.rect.top() + 6.0));
                                                open_ctx = Some((pos, entry.clone()));
                                            }
                                        }
                                    });
                                    ui.add_space(8.0);
                                }
                                if !pointer_down {
                                    app.fm_hold_candidate = None;
                                }
                            } else {
                                // List View: single-click opens, long-press (~320ms) or Ctrl+Click enters multi-select
                                let pointer_down = ctx.input(|i| i.pointer.primary_down());
                                let pointer_pos = ctx.input(|i| i.pointer.latest_pos());
                                let ctrl_held = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                let long_press_cooldown = app
                                    .fm_long_press_triggered_at
                                    .is_some_and(|t| t.elapsed().as_millis() < 280);
                                for entry in &entries {
                                    let thumb = app.fm_thumbnails.get(&entry.full_path).cloned();
                                    let is_sel = if app.fm_multi_select {
                                        app.fm_selected_paths.contains(&entry.full_path)
                                    } else {
                                        app.fm_selected_path.as_deref() == Some(entry.full_path.as_str())
                                    };
                                    let (resp, apk_clicked) = draw_list_file_row(
                                        ui,
                                        p,
                                        entry,
                                        thumb.as_ref(),
                                        is_sel,
                                        app.fm_multi_select,
                                        t(lang, "安装", "Install"),
                                    );
                                    if !entry.is_dir
                                        && adb::is_image_filename(&entry.name)
                                        && ui.is_rect_visible(resp.rect)
                                    {
                                        app.request_file_thumbnail(&serial, entry);
                                    }

                                    // Long-press (~320ms, movement < 12px) enters multi-select & selects item
                                    if !app.fm_multi_select && !apk_clicked && resp.is_pointer_button_down_on() {
                                        if let Some(pos) = pointer_pos {
                                            match &app.fm_hold_candidate {
                                                Some((path, started, start_pos)) if path == &entry.full_path => {
                                                    if pos.distance(*start_pos) < 12.0 {
                                                        let elapsed = started.elapsed().as_millis() as f32;
                                                        let prog = (elapsed / 320.0).clamp(0.0, 1.0);
                                                        if prog > 0.2 {
                                                            let bar_w = (resp.rect.width() - 12.0) * prog;
                                                            let bar_r = Rect::from_min_size(
                                                                Pos2::new(resp.rect.left() + 6.0, resp.rect.bottom() - 3.0),
                                                                Vec2::new(bar_w, 2.5),
                                                            );
                                                            ui.painter().rect_filled(bar_r, CornerRadius::same(2), p.accent);
                                                        }
                                                        if elapsed >= 320.0 {
                                                            app.fm_multi_select = true;
                                                            app.fm_selected_paths.insert(entry.full_path.clone());
                                                            app.fm_hold_candidate = None;
                                                            app.fm_long_press_triggered_at = Some(Instant::now());
                                                        }
                                                    } else {
                                                        app.fm_hold_candidate = None;
                                                    }
                                                }
                                                _ => {
                                                    app.fm_hold_candidate = Some((
                                                        entry.full_path.clone(),
                                                        Instant::now(),
                                                        pos,
                                                    ));
                                                }
                                            }
                                        }
                                    }

                                    if apk_clicked {
                                        install_apk = Some(entry.clone());
                                    } else if resp.clicked() && !long_press_cooldown {
                                        if app.fm_multi_select || ctrl_held {
                                            app.fm_multi_select = true;
                                            if !app.fm_selected_paths.remove(&entry.full_path) {
                                                app.fm_selected_paths.insert(entry.full_path.clone());
                                            }
                                        } else if entry.is_dir {
                                            nav_dir = Some(entry.full_path.clone());
                                        } else if entry.name.to_ascii_lowercase().ends_with(".apk") {
                                            app.fm_selected_path = Some(entry.full_path.clone());
                                            install_apk = Some(entry.clone());
                                        } else {
                                            app.fm_selected_path = Some(entry.full_path.clone());
                                            open_entry = Some(entry.clone());
                                        }
                                    }
                                    if resp.secondary_clicked() {
                                        right_click_consumed = true;
                                        let pos = ctx
                                            .pointer_interact_pos()
                                            .unwrap_or(Pos2::new(resp.rect.center().x, resp.rect.top() + 6.0));
                                        open_ctx = Some((pos, entry.clone()));
                                    }
                                }
                                if !pointer_down {
                                    app.fm_hold_candidate = None;
                                }
                            }
                        });

                    // C6: Live transfer / APK install progress bar
                    if let Some(busy) = &app.busy_label {
                        ui.add_space(4.0);
                        Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new(busy)
                                            .size(11.5)
                                            .color(p.text_primary),
                                    );
                                });
                            });
                    }

                    ui.add_space(6.0);

                    // 6. Bottom Action Bar
                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if app.fm_multi_select {
                            let has_sel = !app.fm_selected_paths.is_empty();
                            let all_selected = !entries.is_empty()
                                && entries
                                    .iter()
                                    .all(|e| app.fm_selected_paths.contains(&e.full_path));
                            if studio_button(
                                ui,
                                p,
                                if all_selected {
                                    t(lang, "取消全选", "None")
                                } else {
                                    t(lang, "全选", "All")
                                },
                                None,
                                ButtonVariant::Secondary,
                                !entries.is_empty(),
                            )
                            .clicked()
                            {
                                if all_selected {
                                    app.fm_selected_paths.clear();
                                } else {
                                    for e in &entries {
                                        app.fm_selected_paths.insert(e.full_path.clone());
                                    }
                                }
                            }
                            if studio_button(
                                ui,
                                p,
                                t(lang, "下载", "Download"),
                                Some(Icon::Download),
                                ButtonVariant::Primary,
                                has_sel,
                            )
                            .clicked()
                            {
                                batch_download = true;
                            }
                            if studio_button(
                                ui,
                                p,
                                t(lang, "删除", "Delete"),
                                Some(Icon::Trash),
                                ButtonVariant::Danger,
                                has_sel,
                            )
                            .clicked()
                            {
                                batch_delete = true;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if studio_button(
                                    ui,
                                    p,
                                    t(lang, "完成", "Done"),
                                    None,
                                    ButtonVariant::Subtle,
                                    true,
                                )
                                .clicked()
                                {
                                    app.fm_multi_select = false;
                                    app.fm_selected_paths.clear();
                                }
                            });
                        } else {
                            if studio_button(
                                ui,
                                p,
                                t(lang, "上传", "Upload"),
                                Some(Icon::Upload),
                                ButtonVariant::Primary,
                                is_online,
                            )
                            .clicked()
                            {
                                do_upload = true;
                            }
                            if studio_button(
                                ui,
                                p,
                                t(lang, "新建", "New"),
                                Some(Icon::Plus),
                                ButtonVariant::Secondary,
                                is_online,
                            )
                            .clicked()
                            {
                                app.fm_show_new_folder = !app.fm_show_new_folder;
                                app.fm_new_folder_name.clear();
                            }
                            if studio_button(
                                ui,
                                p,
                                t(lang, "多选", "Select"),
                                Some(Icon::Check),
                                ButtonVariant::Secondary,
                                is_online,
                            )
                            .clicked()
                            {
                                app.fm_multi_select = true;
                                app.fm_selected_paths.clear();
                            }
                            if studio_button(
                                ui,
                                p,
                                t(lang, "书签", "Star"),
                                Some(Icon::Bookmark),
                                ButtonVariant::Subtle,
                                is_online,
                            )
                            .clicked()
                            {
                                do_add_bm = true;
                            }
                        }
                    });
                });
        });

    // Mouse right-click on empty area navigates up one folder or exits Files
    if !right_click_consumed
        && open_ctx.is_none()
        && app.file_context_menu.is_none()
        && app.fm_renaming.is_none()
        && !app.fm_show_new_folder
        && !ctx.wants_keyboard_input()
        && ctx.input(|i| i.pointer.secondary_clicked())
    {
        if !app.fm_search.is_empty() {
            app.fm_search.clear();
        } else if app.fm_current_dir != "/sdcard" && app.fm_current_dir != "/" {
            nav_dir = Some(adb::parent_remote_path(&app.fm_current_dir));
        } else {
            close_sheet = true;
        }
    }

    if close_sheet {
        app.fm_multi_select = false;
        app.fm_selected_paths.clear();
        app.fm_hold_candidate = None;
        app.switch_tab(ActiveTab::Deck);
    }
    if let Some(dir) = nav_dir {
        app.fm_multi_select = false;
        app.fm_selected_paths.clear();
        app.fm_hold_candidate = None;
        app.load_remote_dir(&dir);
    }
    if let Some(entry) = open_entry {
        app.open_remote_file_in_os(&entry);
    }
    if let Some(entry) = install_apk {
        app.install_remote_apk(&entry);
    }
    if let Some((pos, entry)) = open_ctx {
        app.close_all_context_menus();
        app.file_context_menu = Some((pos, entry));
        app.context_menu_opened_at = Instant::now();
    }
    if do_upload && !serial.is_empty() {
        let dir = app.fm_current_dir.clone();
        app.pick_and_push_file_to(&serial, &dir);
    }
    if do_add_bm {
        app.add_current_dir_bookmark();
    }
    if batch_download {
        let targets: Vec<RemoteFileEntry> = app
            .fm_entries
            .iter()
            .filter(|e| !e.is_dir && app.fm_selected_paths.contains(&e.full_path))
            .cloned()
            .collect();
        for t_entry in targets {
            app.download_remote_file(&t_entry);
        }
        app.fm_multi_select = false;
        app.fm_selected_paths.clear();
    }
    if batch_delete {
        let targets: Vec<RemoteFileEntry> = app
            .fm_entries
            .iter()
            .filter(|e| app.fm_selected_paths.contains(&e.full_path))
            .cloned()
            .collect();
        for t_entry in targets {
            app.delete_remote_entry(&t_entry);
        }
        app.fm_multi_select = false;
        app.fm_selected_paths.clear();
    }
}

fn small_icon_btn(ui: &mut egui::Ui, p: &Palette, icon: Icon, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    ui.painter().rect(
        r,
        CornerRadius::same(9),
        if resp.hovered() {
            p.surface_hover
        } else {
            p.surface
        },
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(r.center(), Vec2::splat(15.0)),
        icon,
        p.text_primary,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tip)
}

#[allow(dead_code)]
fn bookmark_chip(ui: &mut egui::Ui, p: &Palette, label: &str, active: bool) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(11.5), p.text_primary);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 20.0, 26.0), Sense::click());
    let bg = if active {
        p.accent_soft
    } else if resp.hovered() {
        p.surface_hover
    } else {
        p.surface
    };
    let bd = if active { p.accent_border } else { p.border };
    let fg = if active { p.accent_text } else { p.text_secondary };
    ui.painter().rect(
        r,
        CornerRadius::same(13),
        bg,
        Stroke::new(1.0_f32, bd),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(11.5), fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn draw_list_file_row(
    ui: &mut egui::Ui,
    p: &Palette,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    selected: bool,
    multi: bool,
    install_label: &str,
) -> (egui::Response, bool) {
    let is_apk = !entry.is_dir && entry.name.to_ascii_lowercase().ends_with(".apk");
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 52.0), Sense::click());
    let bg = if selected {
        p.accent_soft
    } else if resp.hovered() {
        p.surface_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut x = rect.left() + 6.0;
    if multi {
        let cb = Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(16.0));
        ui.painter().rect(
            cb,
            CornerRadius::same(5),
            if selected { p.accent } else { Color32::TRANSPARENT },
            Stroke::new(1.3_f32, if selected { p.accent } else { p.border_strong }),
            StrokeKind::Inside,
        );
        if selected {
            draw_icon(
                ui.painter(),
                Rect::from_center_size(cb.center(), Vec2::splat(11.0)),
                Icon::Check,
                p.accent_btn_ink,
            );
        }
        x += 24.0;
    }

    let th_rect = Rect::from_min_size(Pos2::new(x, rect.center().y - 19.0), Vec2::splat(38.0));
    draw_file_thumb(ui, th_rect, entry, thumb, p);
    x += 48.0;

    let right_reserve = if is_apk && !multi { 62.0 } else { 14.0 };
    let max_chars = ((rect.right() - right_reserve - x) / 7.2).max(10.0) as usize;
    let disp_name: String = if entry.name.chars().count() > max_chars {
        format!("{}…", entry.name.chars().take(max_chars - 1).collect::<String>())
    } else {
        entry.name.clone()
    };
    ui.painter().text(
        Pos2::new(x, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        &disp_name,
        FontId::proportional(12.5),
        p.text_primary,
    );
    let sub = if entry.is_dir {
        if entry.modified.is_empty() {
            "文件夹".to_string()
        } else {
            entry.modified.clone()
        }
    } else if entry.modified.is_empty() {
        format_bytes(entry.size_bytes)
    } else {
        format!("{} · {}", format_bytes(entry.size_bytes), entry.modified)
    };
    ui.painter().text(
        Pos2::new(x, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        &sub,
        FontId::proportional(10.5),
        p.text_muted,
    );

    let mut apk_clicked = false;
    if is_apk && !multi {
        let btn_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 32.0, rect.center().y),
            Vec2::new(50.0, 24.0),
        );
        let bresp = ui.interact(
            btn_rect,
            ui.id().with(("apk_inst", &entry.full_path)),
            Sense::click(),
        );
        ui.painter().rect_filled(
            btn_rect,
            CornerRadius::same(12),
            if bresp.hovered() { p.accent_hover } else { p.accent },
        );
        ui.painter().text(
            btn_rect.center(),
            Align2::CENTER_CENTER,
            install_label,
            FontId::proportional(11.0),
            p.accent_btn_ink,
        );
        if bresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if bresp.clicked() {
            apk_clicked = true;
        }
    }

    (resp, apk_clicked)
}

fn draw_grid_file_cell(
    ui: &mut egui::Ui,
    p: &Palette,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    width: f32,
    selected: bool,
    multi: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, width + 26.0), Sense::click());
    if selected {
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            p.accent_soft,
            Stroke::new(1.5_f32, p.accent),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(12), p.surface_hover);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let tb = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.top() + 6.0),
        Vec2::splat(width - 12.0),
    );
    draw_file_thumb(ui, tb, entry, thumb, p);

    if multi {
        let cb = Rect::from_center_size(Pos2::new(tb.left() + 12.0, tb.top() + 12.0), Vec2::splat(16.0));
        ui.painter().circle_filled(
            cb.center(),
            8.0,
            if selected {
                p.accent
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 90)
            },
        );
        if selected {
            draw_icon(
                ui.painter(),
                Rect::from_center_size(cb.center(), Vec2::splat(10.0)),
                Icon::Check,
                p.accent_btn_ink,
            );
        }
    }

    let short: String = if entry.name.chars().count() > 11 {
        format!("{}…", entry.name.chars().take(10).collect::<String>())
    } else {
        entry.name.clone()
    };
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        &short,
        FontId::proportional(11.0),
        p.text_primary,
    );

    resp.on_hover_text(&entry.name)
}

fn draw_file_thumb(
    ui: &egui::Ui,
    rect: Rect,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    p: &Palette,
) {
    if let Some(tex) = thumb {
        egui::Image::from_texture((tex.id(), rect.size()))
            .corner_radius(CornerRadius::same(10))
            .paint_at(ui, rect);
        return;
    }

    let painter = ui.painter();
    let lower = entry.name.to_ascii_lowercase();
    let (bg, fg, icon) = if entry.is_dir {
        (p.warning_soft, p.warning, Icon::Folder)
    } else if lower.ends_with(".apk") {
        (p.success_soft, p.success, Icon::Package)
    } else if lower.ends_with(".mp4") || lower.ends_with(".mkv") || lower.ends_with(".mov") {
        (p.accent_soft, p.accent_text, Icon::Play)
    } else {
        (p.surface_subtle, p.text_secondary, Icon::File)
    };
    painter.rect_filled(rect, CornerRadius::same(10), bg);
    draw_icon(
        painter,
        Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.48)),
        icon,
        fg,
    );
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}
