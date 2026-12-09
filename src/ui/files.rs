use std::time::Instant;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2,
};

use crate::adb::{self, DeviceState, RemoteFileEntry};
use crate::app::{ActiveTab, FileSortBy, ScrcpyDeskApp};
use crate::config::FileBookmark;
use crate::i18n::t;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{ios_segmented_control, studio_button, ButtonVariant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowInlineAction {
    None,
    ToggleCheck,
    InstallApk,
    Download,
    MoreMenu,
}

fn is_media_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        ".mp4", ".mkv", ".mov", ".avi", ".webm", ".m4v", ".3gp", ".mp3", ".flac", ".wav", ".m4a",
        ".aac", ".ogg", ".opus",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn is_video_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".mp4", ".mkv", ".mov", ".avi", ".webm", ".m4v", ".3gp"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

fn is_audio_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".mp3", ".flac", ".wav", ".m4a", ".aac", ".ogg", ".opus"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

fn is_doc_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        ".pdf", ".txt", ".md", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".json",
        ".xml", ".csv", ".log", ".ini", ".toml", ".yaml", ".yml",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn is_package_or_archive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".apk", ".apks", ".xapk", ".zip", ".rar", ".7z", ".tar", ".gz", ".bz2", ".xz"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

fn matches_type_filter(entry: &RemoteFileEntry, type_filter: u8) -> bool {
    match type_filter {
        1 => !entry.is_dir && adb::is_image_filename(&entry.name),
        2 => !entry.is_dir && is_media_filename(&entry.name),
        3 => !entry.is_dir && is_doc_filename(&entry.name),
        4 => !entry.is_dir && is_package_or_archive(&entry.name),
        _ => true,
    }
}

pub fn render_files_sheet(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let sheet_rect = screen;
    let is_portrait = screen.width() < 680.0;

    let selected = app.selected_device().cloned();
    let is_online = selected
        .as_ref()
        .is_some_and(|d| d.state == DeviceState::Online);
    let serial = selected.as_ref().map(|d| d.serial.clone()).unwrap_or_default();

    let hidden_count = if !app.config.fm_show_hidden {
        app.fm_entries
            .iter()
            .filter(|e| e.name.starts_with('.'))
            .count()
    } else {
        0
    };

    // Build filtered + sorted entry list up front so keyboard shortcuts & rendering share exact ordering
    let q = app.fm_search.trim().to_lowercase();
    let mut entries: Vec<RemoteFileEntry> = app
        .fm_entries
        .iter()
        .filter(|e| {
            (app.config.fm_show_hidden || !e.name.starts_with('.'))
                && (q.is_empty() || e.name.to_lowercase().contains(&q))
                && (app.fm_tab != 0 || !e.is_dir)
                && matches_type_filter(e, app.fm_type_filter)
        })
        .cloned()
        .collect();

    let sort_by = if app.fm_tab == 0 {
        FileSortBy::Modified
    } else {
        app.fm_sort_by
    };
    let sort_desc = if app.fm_tab == 0 {
        true
    } else {
        app.fm_sort_desc
    };
    entries.sort_by(|a, b| {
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

    app.fm_multi_select = !app.fm_selected_paths.is_empty();

    let mut close_sheet = false;
    let mut nav_dir: Option<String> = None;
    let mut open_entry: Option<RemoteFileEntry> = None;
    let mut install_apk: Option<RemoteFileEntry> = None;
    let mut download_one: Option<RemoteFileEntry> = None;
    let mut open_ctx: Option<(Pos2, RemoteFileEntry)> = None;
    let mut do_upload = false;
    let mut do_add_bm = false;
    let mut remove_bm_idx: Option<usize> = None;
    let mut batch_download = false;
    let mut batch_delete = false;
    let mut copy_path_req: Option<String> = None;
    let mut kb_scroll_target: Option<String> = None;
    let mut nav_search: Option<String> = None;

    let modal_editing = app.fm_renaming.is_some() || app.fm_show_new_folder;
    let modal_blocked_top = app.show_close_dialog
        || app.editing_alias_serial.is_some()
        || app.editing_app_override.is_some()
        || app.device_dropdown_open
        || app.cc_open
        || app.lock_open
        || app.spotlight_open
        || app.switcher_open
        || app.show_shortcuts_modal
        || app.confirm_reset_settings;
    let typing_text = ctx.wants_keyboard_input();

    // Desktop Keyboard Shortcuts (Ctrl+F, Ctrl+A, Ctrl+C, Up/Down, Enter, Backspace, F2, Delete, Esc)
    if !modal_blocked_top
        && ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::F))
    {
        app.fm_request_search_focus = true;
    }

    let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && !modal_editing
        && !modal_blocked_top
        && app.file_context_menu.is_none();
    if esc_pressed {
        if !app.fm_search.is_empty() {
            app.fm_search.clear();
        } else if app.fm_type_filter != 0 {
            app.fm_type_filter = 0;
        } else if !app.fm_selected_paths.is_empty() {
            clear_fm_selection(app);
        } else {
            close_sheet = true;
        }
    }

    if !modal_editing && !modal_blocked_top && !typing_text && app.file_context_menu.is_none() {
        let shift_held = ctx.input(|i| i.modifiers.shift);
        let ctrl_held = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);

        if ctrl_held && ctx.input(|i| i.key_pressed(egui::Key::A)) && !entries.is_empty() {
            app.fm_selected_paths.clear();
            for e in &entries {
                app.fm_selected_paths.insert(e.full_path.clone());
            }
            app.fm_selected_path = entries.first().map(|e| e.full_path.clone());
            app.fm_focused_path = entries.last().map(|e| e.full_path.clone());
            app.fm_anchor_path = entries.first().map(|e| e.full_path.clone());
        } else if ctrl_held && ctx.input(|i| i.key_pressed(egui::Key::C)) {
            if !app.fm_selected_paths.is_empty() {
                let mut paths: Vec<String> = app.fm_selected_paths.iter().cloned().collect();
                paths.sort();
                copy_path_req = Some(paths.join("\n"));
            } else if let Some(fp) = app.fm_focused_path.as_deref().or(app.fm_selected_path.as_deref()) {
                copy_path_req = Some(fp.to_string());
            }
        } else if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !entries.is_empty() {
            let cur_idx = app
                .fm_focused_path
                .as_deref()
                .or(app.fm_selected_path.as_deref())
                .and_then(|fp| entries.iter().position(|e| e.full_path == fp));
            let next_idx = match cur_idx {
                Some(idx) => (idx + 1).min(entries.len() - 1),
                None => 0,
            };
            let next_path = entries[next_idx].full_path.clone();
            apply_keyboard_nav_select(app, &entries, next_idx, shift_held);
            kb_scroll_target = Some(next_path);
        } else if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !entries.is_empty() {
            let cur_idx = app
                .fm_focused_path
                .as_deref()
                .or(app.fm_selected_path.as_deref())
                .and_then(|fp| entries.iter().position(|e| e.full_path == fp));
            let next_idx = match cur_idx {
                Some(idx) => idx.saturating_sub(1),
                None => entries.len() - 1,
            };
            let next_path = entries[next_idx].full_path.clone();
            apply_keyboard_nav_select(app, &entries, next_idx, shift_held);
            kb_scroll_target = Some(next_path);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            let target = app
                .fm_focused_path
                .as_deref()
                .or(app.fm_selected_path.as_deref())
                .or_else(|| app.fm_selected_paths.iter().next().map(|s| s.as_str()))
                .and_then(|fp| entries.iter().find(|e| e.full_path == fp))
                .cloned();
            if let Some(entry) = target {
                if entry.is_dir {
                    nav_dir = Some(entry.full_path.clone());
                } else if entry.name.to_ascii_lowercase().ends_with(".apk") {
                    install_apk = Some(entry);
                } else {
                    open_entry = Some(entry);
                }
            }
        } else if ctx.input(|i| i.key_pressed(egui::Key::Backspace)) {
            if app.fm_current_dir != "/sdcard" && app.fm_current_dir != "/" {
                nav_dir = Some(adb::parent_remote_path(&app.fm_current_dir));
            }
        } else if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            let target = app
                .fm_focused_path
                .as_deref()
                .or(app.fm_selected_path.as_deref())
                .or_else(|| {
                    if app.fm_selected_paths.len() == 1 {
                        app.fm_selected_paths.iter().next().map(|s| s.as_str())
                    } else {
                        None
                    }
                })
                .and_then(|fp| entries.iter().find(|e| e.full_path == fp))
                .cloned();
            if let Some(entry) = target {
                app.fm_renaming = Some((entry.clone(), entry.name.clone()));
                app.fm_request_rename_focus = true;
            }
        } else if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            if !app.fm_selected_paths.is_empty() {
                batch_delete = true;
            } else if let Some(fp) = app.fm_focused_path.as_deref().or(app.fm_selected_path.as_deref()) {
                if let Some(entry) = entries.iter().find(|e| e.full_path == fp).cloned() {
                    app.delete_remote_entry(&entry);
                }
            }
        }
    }

    // Smooth spring-damped entrance (260ms cubic-bezier(0.22, 1, 0.36, 1))
    let open_lin = (app.tab_switched_at.elapsed().as_secs_f32() / 0.26).clamp(0.0, 1.0);
    if open_lin < 1.0 {
        ctx.request_repaint();
    }
    let ease = crate::app::cubic_bezier_spring(open_lin);
    let y_off = (1.0 - ease) * 16.0;

    let canvas_bg = if app.config.reduce_transparency {
        p.canvas
    } else if p.is_dark {
        Color32::from_rgba_unmultiplied(0x0A, 0x0C, 0x12, 238)
    } else {
        Color32::from_rgba_unmultiplied(0xF2, 0xF2, 0xF7, 240)
    };
    let bar_glass_bg = if app.config.reduce_transparency {
        p.surface
    } else if p.is_dark {
        Color32::from_rgba_unmultiplied(0x1C, 0x1C, 0x20, 224)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 214)
    };
    let hairline = if p.is_dark {
        p.border
    } else {
        Color32::from_rgba_unmultiplied(60, 60, 67, 28)
    };

    let mut right_click_consumed = false;
    let mut item_rects: Vec<(String, Rect)> = Vec::with_capacity(entries.len());
    let mut viewport_rect = Rect::NOTHING;
    let mut any_item_interacted = false;

    let total_size_bytes: u64 = entries.iter().filter(|e| !e.is_dir).map(|e| e.size_bytes).sum();
    let selected_count = app.fm_selected_paths.len();
    let selected_file_count = entries
        .iter()
        .filter(|e| !e.is_dir && app.fm_selected_paths.contains(&e.full_path))
        .count();

    let header_top_pad: i8 = if is_portrait { 104 } else { 58 };

    egui::Area::new(egui::Id::new("files_sheet_v6"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(sheet_rect.left(), sheet_rect.top() + y_off))
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(ease.max(0.05));
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            // Paint iOS 26 frosted background canvas
            ui.painter().rect_filled(sheet_rect, CornerRadius::ZERO, canvas_bg);
            if !p.is_dark {
                let top_glow = Rect::from_min_size(
                    sheet_rect.min,
                    Vec2::new(sheet_rect.width(), sheet_rect.height() * 0.22),
                );
                ui.painter().rect_filled(
                    top_glow,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 52),
                );
            }

            // 1. iOS 26 Frosted Navigation & Search Header (aligned below y=102 on portrait)
            let top_bar_resp = Frame::new()
                .fill(bar_glass_bg)
                .stroke(Stroke::NONE)
                .inner_margin(Margin {
                    left: 14,
                    right: 14,
                    top: header_top_pad,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    ui.set_width((sheet_rect.width() - 28.0).max(240.0));

                    // Row 1: iOS Back Pill + Large Bold Header + Hidden Toggle / Sort / View / Refresh
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        let (br, bresp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                        ui.painter().rect_filled(
                            br,
                            CornerRadius::same(16),
                            if bresp.hovered() {
                                if p.is_dark {
                                    p.surface_hover
                                } else {
                                    Color32::from_rgba_unmultiplied(15, 23, 42, 16)
                                }
                            } else {
                                p.surface_subtle
                            },
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(br.center(), Vec2::splat(16.0)),
                            Icon::ArrowBack,
                            p.accent,
                        );
                        if bresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if bresp
                            .on_hover_text(t(lang, "返回主屏幕 (Esc)", "Back to Home (Esc)"))
                            .clicked()
                        {
                            close_sheet = true;
                        }

                        let header_title = match app.fm_tab {
                            0 => t(lang, "最近项目", "Recents"),
                            2 => t(lang, "收藏位置", "Favorites"),
                            _ => t(lang, "浏览", "Browse"),
                        };
                        ui.label(
                            RichText::new(header_title)
                                .size(20.0)
                                .strong()
                                .color(p.text_primary),
                        );

                        if app.fm_tab == 1 {
                            let cur_name = app
                                .fm_current_dir
                                .trim_end_matches('/')
                                .rsplit('/')
                                .next()
                                .filter(|s| !s.is_empty())
                                .unwrap_or("sdcard");
                            Frame::new()
                                .fill(p.accent_soft)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(7, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(cur_name)
                                            .size(11.0)
                                            .strong()
                                            .color(p.accent_text),
                                    );
                                });
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            if small_icon_btn(
                                ui,
                                p,
                                Icon::Refresh,
                                false,
                                t(lang, "刷新目录", "Refresh"),
                            )
                            .clicked()
                            {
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
                                t(lang, "切换为图标网格视图", "Switch to Grid View")
                            };
                            if small_icon_btn(ui, p, view_icon, app.config.fm_grid_view, view_tip)
                                .clicked()
                            {
                                app.config.fm_grid_view = !app.config.fm_grid_view;
                                app.save_config();
                            }

                            // Hidden dotfile visibility toggle
                            let hidden_tip = if app.config.fm_show_hidden {
                                t(lang, "隐藏以 . 开头的系统文件", "Hide .dotfiles")
                            } else if hidden_count > 0 {
                                if lang.is_en() {
                                    "Show .dotfiles (hidden items in folder)"
                                } else {
                                    "显示隐藏文件（含 . 开头文件）"
                                }
                            } else {
                                t(lang, "显示 .dot 隐藏文件", "Show .dotfiles")
                            };
                            if small_icon_btn(
                                ui,
                                p,
                                Icon::Eye,
                                app.config.fm_show_hidden,
                                hidden_tip,
                            )
                            .clicked()
                            {
                                app.config.fm_show_hidden = !app.config.fm_show_hidden;
                                app.save_config();
                            }
                        });
                    });

                    if app.fm_tab != 2 {
                        ui.add_space(8.0);

                        // Row 2: iOS Search Capsule (Ctrl+F)
                        let search_bg = if p.is_dark {
                            Color32::from_rgba_unmultiplied(118, 118, 128, 48)
                        } else {
                            Color32::from_rgba_unmultiplied(118, 118, 128, 28)
                        };
                        Frame::new()
                            .fill(search_bg)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    let (ic_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    draw_icon(ui.painter(), ic_r, Icon::Search, p.text_muted);

                                    let te = ui.add(
                                        egui::TextEdit::singleline(&mut app.fm_search)
                                            .frame(false)
                                            .font(FontId::proportional(13.0))
                                            .desired_width((ui.available_width() - 24.0).max(100.0))
                                            .hint_text(
                                                RichText::new(t(
                                                    lang,
                                                    "搜索文件名或类型... (Ctrl+F)",
                                                    "Search files... (Ctrl+F)",
                                                ))
                                                .size(13.0)
                                                .color(p.text_muted),
                                            ),
                                    );
                                    if app.fm_request_search_focus {
                                        te.request_focus();
                                        app.fm_request_search_focus = false;
                                    }
                                    if !app.fm_search.is_empty() {
                                        let (cr, cresp) = ui
                                            .allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                        draw_icon(
                                            ui.painter(),
                                            Rect::from_center_size(cr.center(), Vec2::splat(11.0)),
                                            Icon::Close,
                                            if cresp.hovered() {
                                                p.text_primary
                                            } else {
                                                p.text_muted
                                            },
                                        );
                                        if cresp.hovered() {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if cresp.clicked() {
                                            app.fm_search.clear();
                                        }
                                    }
                                });
                            });

                        ui.add_space(7.0);

                        // Row 3: Type Filter Chips (All / Images / AudioVideo / Docs / APK & Zip)
                        egui::ScrollArea::horizontal()
                            .id_salt("fm_type_filter_chips")
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let chips: [(u8, &str); 5] = [
                                        (0, t(lang, "全部", "All")),
                                        (1, t(lang, "图片", "Images")),
                                        (2, t(lang, "音视频", "Media")),
                                        (3, t(lang, "文档", "Docs")),
                                        (4, t(lang, "安装包", "APK/Zip")),
                                    ];
                                    for (fid, flbl) in chips {
                                        let active = app.fm_type_filter == fid;
                                        let r = draw_filter_chip(ui, ctx, p, flbl, active);
                                        if r.clicked() {
                                            app.fm_type_filter = fid;
                                        }
                                    }
                                });
                            });
                    }

                    if app.fm_tab == 1 {
                        ui.add_space(7.0);

                        // Row 4: Parent-Up + Breadcrumb Navigation + Quick Copy Current Path
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let at_root =
                                app.fm_current_dir == "/sdcard" || app.fm_current_dir == "/";
                            let (up_r, up_resp) =
                                ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                            ui.painter().rect(
                                up_r,
                                CornerRadius::same(7),
                                if !at_root && up_resp.hovered() {
                                    p.surface_hover
                                } else {
                                    Color32::TRANSPARENT
                                },
                                Stroke::new(1.0_f32, hairline),
                                StrokeKind::Inside,
                            );
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(up_r.center(), Vec2::splat(13.0)),
                                Icon::ChevronUp,
                                if at_root { p.text_muted } else { p.text_primary },
                            );
                            if !at_root && up_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if up_resp
                                .on_hover_text(t(
                                    lang,
                                    "返回上级目录 (Backspace)",
                                    "Parent folder (Backspace)",
                                ))
                                .clicked()
                                && !at_root
                            {
                                nav_dir = Some(adb::parent_remote_path(&app.fm_current_dir));
                            }

                            let copy_r = small_icon_btn_compact(
                                ui,
                                p,
                                Icon::Layers,
                                t(lang, "复制当前路径", "Copy current remote path"),
                            );
                            if copy_r.clicked() {
                                copy_path_req = Some(app.fm_current_dir.clone());
                            }

                            let crumbs = build_breadcrumb_segments(&app.fm_current_dir, lang);
                            egui::ScrollArea::horizontal()
                                .id_salt("fm_breadcrumb_scroll")
                                .stick_to_right(true)
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let last_idx = crumbs.len().saturating_sub(1);
                                        for (idx, (seg_label, seg_path)) in crumbs.iter().enumerate() {
                                            if idx > 0 {
                                                ui.label(
                                                    RichText::new("›")
                                                        .size(12.5)
                                                        .color(p.text_muted),
                                                );
                                            }
                                            let is_last = idx == last_idx;
                                            let font = FontId::proportional(12.5);
                                            let g = ui.painter().layout_no_wrap(
                                                seg_label.clone(),
                                                font.clone(),
                                                p.text_primary,
                                            );
                                            let (sr, sresp) = ui.allocate_exact_size(
                                                Vec2::new(g.size().x + 10.0, 22.0),
                                                Sense::click(),
                                            );
                                            if !is_last && sresp.hovered() {
                                                ui.painter().rect_filled(
                                                    sr,
                                                    CornerRadius::same(6),
                                                    p.accent_soft,
                                                );
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            let col = if is_last {
                                                p.text_primary
                                            } else if sresp.hovered() {
                                                p.accent
                                            } else {
                                                p.text_secondary
                                            };
                                            ui.painter().text(
                                                sr.center(),
                                                Align2::CENTER_CENTER,
                                                seg_label,
                                                font,
                                                col,
                                            );
                                            if sresp.clicked() && !is_last {
                                                nav_dir = Some(seg_path.clone());
                                            }
                                        }
                                    });
                                });
                        });
                    }
                });

            // 1px bottom hairline divider under top frosted bar
            let hdr_bottom = top_bar_resp.response.rect.bottom();
            ui.painter().line_segment(
                [
                    Pos2::new(sheet_rect.left(), hdr_bottom),
                    Pos2::new(sheet_rect.right(), hdr_bottom),
                ],
                Stroke::new(1.0_f32, hairline),
            );

            // Inline New Folder / Rename / Transfer Banner (when active)
            if app.fm_show_new_folder || app.fm_renaming.is_some() || app.busy_label.is_some() {
                Frame::new()
                    .fill(if p.is_dark {
                        p.surface
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 240)
                    })
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.set_width((sheet_rect.width() - 28.0).max(200.0));
                        if app.fm_show_new_folder {
                            ui.horizontal(|ui| {
                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut app.fm_new_folder_name)
                                        .desired_width((ui.available_width() - 108.0).max(100.0))
                                        .hint_text(t(lang, "输入新文件夹名", "New folder name")),
                                );
                                if app.fm_request_new_folder_focus {
                                    te.request_focus();
                                    app.fm_request_new_folder_focus = false;
                                }
                                let create = ui.button(t(lang, "创建", "Create")).clicked()
                                    || (te.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                                if create {
                                    let name = app.fm_new_folder_name.clone();
                                    app.create_remote_folder(&name);
                                    app.fm_show_new_folder = false;
                                }
                                if ui.button("×").clicked()
                                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                                {
                                    app.fm_show_new_folder = false;
                                }
                            });
                        }

                        if let Some((entry, mut draft)) = app.fm_renaming.clone() {
                            let mut commit = false;
                            let mut cancel = false;
                            ui.horizontal(|ui| {
                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut draft)
                                        .desired_width((ui.available_width() - 108.0).max(100.0)),
                                );
                                if app.fm_request_rename_focus {
                                    te.request_focus();
                                    app.fm_request_rename_focus = false;
                                }
                                if ui.button(t(lang, "重命名", "Rename")).clicked()
                                    || (te.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                {
                                    commit = true;
                                }
                                if ui.button("×").clicked()
                                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                                {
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

                        if let Some(busy) = &app.busy_label {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(busy)
                                        .size(12.0)
                                        .color(p.text_primary),
                                );
                            });
                        }
                    });
                ui.painter().line_segment(
                    [
                        Pos2::new(sheet_rect.left(), ui.cursor().top()),
                        Pos2::new(sheet_rect.right(), ui.cursor().top()),
                    ],
                    Stroke::new(1.0_f32, hairline),
                );
            }

            // 2. Clickable Column Sort Header Bar (Compact List View in Browse/Recent tabs)
            if app.fm_tab != 2 && !app.config.fm_grid_view && is_online && !entries.is_empty() {
                let (col_hdr_r, _) = ui.allocate_exact_size(
                    Vec2::new(sheet_rect.width(), 28.0),
                    Sense::hover(),
                );
                ui.painter().rect_filled(
                    col_hdr_r,
                    CornerRadius::ZERO,
                    if p.is_dark {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 6)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 6)
                    },
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(col_hdr_r.left(), col_hdr_r.bottom()),
                        Pos2::new(col_hdr_r.right(), col_hdr_r.bottom()),
                    ],
                    Stroke::new(1.0_f32, hairline),
                );

                let sort_arrow = |col: FileSortBy| -> &'static str {
                    if app.fm_sort_by == col {
                        if app.fm_sort_desc { " ↓" } else { " ↑" }
                    } else {
                        ""
                    }
                };
                let name_r = Rect::from_min_max(
                    Pos2::new(col_hdr_r.left() + 14.0, col_hdr_r.top()),
                    Pos2::new(col_hdr_r.right() - 134.0, col_hdr_r.bottom()),
                );
                let time_r = Rect::from_min_max(
                    Pos2::new(col_hdr_r.right() - 134.0, col_hdr_r.top()),
                    Pos2::new(col_hdr_r.right() - 68.0, col_hdr_r.bottom()),
                );
                let size_r = Rect::from_min_max(
                    Pos2::new(col_hdr_r.right() - 68.0, col_hdr_r.top()),
                    Pos2::new(col_hdr_r.right() - 14.0, col_hdr_r.bottom()),
                );

                for (col_kind, rect, lbl, align) in [
                    (
                        FileSortBy::Name,
                        name_r,
                        format!("{}{}", t(lang, "名称", "Name"), sort_arrow(FileSortBy::Name)),
                        Align2::LEFT_CENTER,
                    ),
                    (
                        FileSortBy::Modified,
                        time_r,
                        format!("{}{}", t(lang, "时间", "Date"), sort_arrow(FileSortBy::Modified)),
                        Align2::RIGHT_CENTER,
                    ),
                    (
                        FileSortBy::Size,
                        size_r,
                        format!("{}{}", t(lang, "大小", "Size"), sort_arrow(FileSortBy::Size)),
                        Align2::RIGHT_CENTER,
                    ),
                ] {
                    let cresp =
                        ui.interact(rect, ui.id().with(("fm_col_hdr", col_kind as u8)), Sense::click());
                    let is_active = app.fm_sort_by == col_kind;
                    let col = if is_active {
                        p.accent
                    } else if cresp.hovered() {
                        p.text_primary
                    } else {
                        p.text_muted
                    };
                    let text_x = if align == Align2::LEFT_CENTER {
                        rect.left()
                    } else {
                        rect.right()
                    };
                    ui.painter().text(
                        Pos2::new(text_x, rect.center().y),
                        align,
                        &lbl,
                        FontId::proportional(11.0),
                        col,
                    );
                    if cresp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if cresp.clicked() {
                        if app.fm_sort_by == col_kind {
                            app.fm_sort_desc = !app.fm_sort_desc;
                        } else {
                            app.fm_sort_by = col_kind;
                            app.fm_sort_desc =
                                matches!(col_kind, FileSortBy::Modified | FileSortBy::Size);
                        }
                    }
                }
            }

            // 3. Scrollable Content Area (Browse / Recents / Favorites + Desktop Marquee Selection)
            let bottom_bar_h = if !app.fm_selected_paths.is_empty() {
                54.0_f32
            } else {
                90.0_f32
            };
            let list_h = (sheet_rect.bottom() - ui.cursor().top() - bottom_bar_h).max(120.0);
            viewport_rect = Rect::from_min_max(
                Pos2::new(sheet_rect.left(), ui.cursor().top()),
                Pos2::new(sheet_rect.right(), sheet_rect.bottom() - bottom_bar_h),
            );

            let ctrl_held = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
            let shift_held = ctx.input(|i| i.modifiers.shift);
            let any_selected = !app.fm_selected_paths.is_empty();

            egui::ScrollArea::vertical()
                .id_salt("fm_entries_scroll_v9")
                .max_height(list_h)
                .auto_shrink([false, false])
                .drag_to_scroll(false)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width((sheet_rect.width() - 28.0).max(220.0));

                            if app.fm_tab == 2 {
                                // iOS 26 Favorites View (Bookmarks + Common Locations)
                                render_favorites_tab(
                                    app,
                                    ctx,
                                    ui,
                                    p,
                                    is_online,
                                    &mut nav_dir,
                                    &mut do_add_bm,
                                    &mut remove_bm_idx,
                                    &mut copy_path_req,
                                );
                                return;
                            }

                            // Quick Category Shortcuts (Recents tab OR /sdcard root when search empty)
                            if app.fm_tab == 0
                                || (app.fm_current_dir == "/sdcard"
                                    && app.fm_search.trim().is_empty()
                                    && app.fm_type_filter == 0)
                            {
                                render_quick_categories(
                                    ctx,
                                    ui,
                                    p,
                                    lang,
                                    &mut nav_dir,
                                    &mut nav_search,
                                );
                                ui.add_space(6.0);
                            }

                            if !is_online {
                                let (p_clk, s_clk) = render_actionable_state_card(
                                    ui,
                                    p,
                                    Icon::Wifi,
                                    p.warning_soft,
                                    p.warning,
                                    t(lang, "未连接 Android 设备", "No Device Connected"),
                                    t(
                                        lang,
                                        "请通过 USB 数据线连接手机，或在无线调试页配对同一局域网下的设备",
                                        "Connect via USB or pair a device on your LAN in Wireless tab",
                                    ),
                                    Some(t(lang, "前往无线配对", "Wireless Pairing")),
                                    Some(t(lang, "刷新设备", "Refresh Devices")),
                                );
                                if p_clk {
                                    app.switch_tab(ActiveTab::Wireless);
                                }
                                if s_clk {
                                    app.refresh_devices();
                                }
                            } else if app.fm_loading && entries.is_empty() {
                                ui.add_space(48.0);
                                ui.vertical_centered(|ui| {
                                    ui.spinner();
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(t(
                                            lang,
                                            "正在从手机读取目录...",
                                            "Loading remote directory...",
                                        ))
                                        .size(12.5)
                                        .color(p.text_muted),
                                    );
                                });
                            } else if let Some(err) = app.fm_error.clone() {
                                let retry_dir = app.fm_current_dir.clone();
                                let (p_clk, s_clk) = render_actionable_state_card(
                                    ui,
                                    p,
                                    Icon::Warning,
                                    p.danger_soft,
                                    p.danger,
                                    t(lang, "目录读取失败", "Directory Load Failed"),
                                    &err,
                                    Some(t(lang, "重新加载", "Retry")),
                                    Some(t(lang, "返回 /sdcard", "Go to /sdcard")),
                                );
                                if p_clk {
                                    nav_dir = Some(retry_dir);
                                }
                                if s_clk {
                                    nav_dir = Some("/sdcard".to_string());
                                }
                            } else if entries.is_empty() {
                                let has_filter =
                                    !app.fm_search.is_empty() || app.fm_type_filter != 0;
                                if has_filter {
                                    let (p_clk, s_clk) = render_actionable_state_card(
                                        ui,
                                        p,
                                        Icon::Search,
                                        p.accent_soft,
                                        p.accent,
                                        t(lang, "没有匹配的文件", "No Matching Files"),
                                        t(
                                            lang,
                                            "尝试清除搜索关键词、重置文件类型筛选或显示隐藏文件",
                                            "Clear your search filter, reset type chips, or reveal hidden files",
                                        ),
                                        Some(t(lang, "清除筛选", "Reset Filters")),
                                        if !app.config.fm_show_hidden && hidden_count > 0 {
                                            Some(t(lang, "显示隐藏文件", "Show .dotfiles"))
                                        } else {
                                            None
                                        },
                                    );
                                    if p_clk {
                                        app.fm_search.clear();
                                        app.fm_type_filter = 0;
                                    }
                                    if s_clk {
                                        app.config.fm_show_hidden = true;
                                        app.save_config();
                                    }
                                } else {
                                    let (p_clk, s_clk) = render_actionable_state_card(
                                        ui,
                                        p,
                                        Icon::Folder,
                                        p.accent_soft,
                                        p.accent,
                                        t(lang, "此文件夹为空", "Folder Is Empty"),
                                        t(
                                            lang,
                                            "可直接将电脑上的文件拖入窗口上传，或点击下方按钮上传 / 新建文件夹",
                                            "Drag and drop files from your computer here, or upload / create a folder",
                                        ),
                                        Some(t(lang, "上传文件", "Upload Files")),
                                        Some(t(lang, "新建文件夹", "New Folder")),
                                    );
                                    if p_clk {
                                        do_upload = true;
                                    }
                                    if s_clk {
                                        app.fm_show_new_folder = true;
                                        app.fm_new_folder_name.clear();
                                        app.fm_request_new_folder_focus = true;
                                    }
                                }
                            } else if app.config.fm_grid_view {
                                // Responsive iOS 26 Thumbnail Grid View with ··· More & APK Install pill
                                let gap = 10.0_f32;
                                let cols = ((ui.available_width() + gap) / 108.0)
                                    .floor()
                                    .clamp(3.0, 6.0) as usize;
                                let cell_w = ((ui.available_width() - gap * (cols - 1) as f32)
                                    / cols as f32)
                                    .max(88.0);

                                for (chunk_idx, chunk) in entries.chunks(cols).enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        for (sub_idx, entry) in chunk.iter().enumerate() {
                                            let entry_idx = chunk_idx * cols + sub_idx;
                                            let thumb =
                                                app.fm_thumbnails.get(&entry.full_path).cloned();
                                            let is_sel =
                                                app.fm_selected_paths.contains(&entry.full_path);
                                            let is_focused = app.fm_focused_path.as_deref()
                                                == Some(entry.full_path.as_str());

                                            let (resp, action) = draw_grid_file_cell(
                                                ui,
                                                p,
                                                entry,
                                                thumb.as_ref(),
                                                cell_w,
                                                is_sel,
                                                is_focused,
                                                any_selected,
                                                lang,
                                            );
                                            item_rects.push((entry.full_path.clone(), resp.rect));

                                            if kb_scroll_target.as_deref()
                                                == Some(entry.full_path.as_str())
                                            {
                                                ui.scroll_to_rect(resp.rect, None);
                                            }
                                            if !entry.is_dir
                                                && adb::is_image_filename(&entry.name)
                                                && ui.is_rect_visible(resp.rect)
                                            {
                                                app.request_file_thumbnail(&serial, entry);
                                            }

                                            match action {
                                                RowInlineAction::ToggleCheck => {
                                                    any_item_interacted = true;
                                                    toggle_selection(app, &entry.full_path);
                                                }
                                                RowInlineAction::InstallApk => {
                                                    any_item_interacted = true;
                                                    install_apk = Some(entry.clone());
                                                }
                                                RowInlineAction::MoreMenu => {
                                                    any_item_interacted = true;
                                                    right_click_consumed = true;
                                                    let pos = Pos2::new(
                                                        resp.rect.right() - 16.0,
                                                        resp.rect.top() + 26.0,
                                                    );
                                                    open_ctx = Some((pos, entry.clone()));
                                                }
                                                RowInlineAction::Download => {
                                                    any_item_interacted = true;
                                                    download_one = Some(entry.clone());
                                                }
                                                RowInlineAction::None => {
                                                    if resp.double_clicked() {
                                                        any_item_interacted = true;
                                                        if entry.is_dir {
                                                            nav_dir =
                                                                Some(entry.full_path.clone());
                                                        } else if entry
                                                            .name
                                                            .to_ascii_lowercase()
                                                            .ends_with(".apk")
                                                        {
                                                            install_apk = Some(entry.clone());
                                                        } else {
                                                            open_entry = Some(entry.clone());
                                                        }
                                                    } else if resp.clicked() {
                                                        any_item_interacted = true;
                                                        apply_desktop_click_select(
                                                            app,
                                                            &entries,
                                                            entry_idx,
                                                            ctrl_held,
                                                            shift_held,
                                                        );
                                                    }
                                                }
                                            }

                                            if resp.secondary_clicked() {
                                                any_item_interacted = true;
                                                right_click_consumed = true;
                                                if !is_sel {
                                                    select_single(app, &entry.full_path);
                                                }
                                                let pos = ctx
                                                    .pointer_interact_pos()
                                                    .unwrap_or(Pos2::new(
                                                        resp.rect.center().x,
                                                        resp.rect.top() + 8.0,
                                                    ));
                                                open_ctx = Some((pos, entry.clone()));
                                            }
                                        }
                                    });
                                    ui.add_space(8.0);
                                }
                            } else {
                                // High-Density Desktop Compact List View
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for (entry_idx, entry) in entries.iter().enumerate() {
                                    let thumb = app.fm_thumbnails.get(&entry.full_path).cloned();
                                    let is_sel = app.fm_selected_paths.contains(&entry.full_path);
                                    let is_focused = app.fm_focused_path.as_deref()
                                        == Some(entry.full_path.as_str());

                                    let (resp, action) = draw_desktop_list_row(
                                        ui,
                                        p,
                                        entry,
                                        thumb.as_ref(),
                                        is_sel,
                                        is_focused,
                                        any_selected,
                                        lang,
                                    );
                                    item_rects.push((entry.full_path.clone(), resp.rect));

                                    if kb_scroll_target.as_deref() == Some(entry.full_path.as_str())
                                    {
                                        ui.scroll_to_rect(resp.rect, None);
                                    }
                                    if !entry.is_dir
                                        && adb::is_image_filename(&entry.name)
                                        && ui.is_rect_visible(resp.rect)
                                    {
                                        app.request_file_thumbnail(&serial, entry);
                                    }

                                    match action {
                                        RowInlineAction::ToggleCheck => {
                                            any_item_interacted = true;
                                            toggle_selection(app, &entry.full_path);
                                        }
                                        RowInlineAction::InstallApk => {
                                            any_item_interacted = true;
                                            install_apk = Some(entry.clone());
                                        }
                                        RowInlineAction::Download => {
                                            any_item_interacted = true;
                                            download_one = Some(entry.clone());
                                        }
                                        RowInlineAction::MoreMenu => {
                                            any_item_interacted = true;
                                            right_click_consumed = true;
                                            let pos = Pos2::new(
                                                resp.rect.right() - 28.0,
                                                resp.rect.center().y,
                                            );
                                            open_ctx = Some((pos, entry.clone()));
                                        }
                                        RowInlineAction::None => {
                                            if resp.double_clicked() {
                                                any_item_interacted = true;
                                                if entry.is_dir {
                                                    nav_dir = Some(entry.full_path.clone());
                                                } else if entry
                                                    .name
                                                    .to_ascii_lowercase()
                                                    .ends_with(".apk")
                                                {
                                                    install_apk = Some(entry.clone());
                                                } else {
                                                    open_entry = Some(entry.clone());
                                                }
                                            } else if resp.clicked() {
                                                any_item_interacted = true;
                                                apply_desktop_click_select(
                                                    app,
                                                    &entries,
                                                    entry_idx,
                                                    ctrl_held,
                                                    shift_held,
                                                );
                                            }
                                        }
                                    }

                                    if resp.secondary_clicked() {
                                        any_item_interacted = true;
                                        right_click_consumed = true;
                                        if !is_sel {
                                            select_single(app, &entry.full_path);
                                        }
                                        let pos = ctx.pointer_interact_pos().unwrap_or(Pos2::new(
                                            resp.rect.center().x,
                                            resp.rect.top() + 8.0,
                                        ));
                                        open_ctx = Some((pos, entry.clone()));
                                    }
                                }
                            }
                        });
                });

            // Desktop Marquee / Rubber-Band Drag Selection inside list viewport
            let os_dragging = ctx.input(|i| !i.raw.hovered_files.is_empty());
            if app.fm_tab != 2
                && !os_dragging
                && app.file_context_menu.is_none()
                && !modal_editing
                && !modal_blocked_top
            {
                let (prim_pressed, prim_down, pointer_pos) = ctx.input(|i| {
                    (
                        i.pointer.primary_pressed(),
                        i.pointer.primary_down(),
                        i.pointer.interact_pos().or(i.pointer.latest_pos()),
                    )
                });
                if prim_pressed && ctx.dragged_id().is_none() {
                    if let Some(pos) = pointer_pos {
                        if viewport_rect.contains(pos)
                            && pos.x < viewport_rect.right() - 14.0
                            && !ctx.is_using_pointer()
                        {
                            app.fm_marquee_start = Some(pos);
                            app.fm_marquee_cur = Some(pos);
                            app.fm_marquee_base_sel = if ctrl_held || shift_held {
                                app.fm_selected_paths.clone()
                            } else {
                                Default::default()
                            };
                        }
                    }
                }
                if ctx.dragged_id().is_some() {
                    app.fm_marquee_start = None;
                    app.fm_marquee_cur = None;
                    app.fm_marquee_base_sel.clear();
                } else if prim_down {
                    if let (Some(start), Some(cur)) = (app.fm_marquee_start, pointer_pos) {
                        app.fm_marquee_cur = Some(cur);
                        if start.distance(cur) >= 7.0 {
                            let m_rect = Rect::from_two_pos(start, cur).intersect(viewport_rect);
                            app.fm_selected_paths = app.fm_marquee_base_sel.clone();
                            for (path, ir) in &item_rects {
                                if m_rect.intersects(*ir) {
                                    app.fm_selected_paths.insert(path.clone());
                                }
                            }
                            app.fm_selected_path = app.fm_selected_paths.iter().next().cloned();
                            app.fm_multi_select = !app.fm_selected_paths.is_empty();

                            let mp = ui.painter().with_clip_rect(viewport_rect);
                            mp.rect(
                                m_rect,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(0, 122, 255, 32),
                                Stroke::new(1.2_f32, p.accent),
                                StrokeKind::Inside,
                            );
                        }
                    }
                } else {
                    if let (Some(start), Some(cur)) = (app.fm_marquee_start, app.fm_marquee_cur) {
                        if start.distance(cur) < 7.0
                            && !any_item_interacted
                            && !ctrl_held
                            && !shift_held
                            && viewport_rect.contains(start)
                        {
                            clear_fm_selection(app);
                        }
                    }
                    app.fm_marquee_start = None;
                    app.fm_marquee_cur = None;
                    app.fm_marquee_base_sel.clear();
                }
            } else {
                app.fm_marquee_start = None;
                app.fm_marquee_cur = None;
                app.fm_marquee_base_sel.clear();
            }

            // 4. iOS 26 Frosted Bottom Area: Floating Batch Action Bar (>=1 selected) OR Status + 3-Tab iOS Bar
            let bot_rect = Rect::from_min_max(
                Pos2::new(sheet_rect.left(), sheet_rect.bottom() - bottom_bar_h),
                sheet_rect.max,
            );
            ui.painter().rect_filled(bot_rect, CornerRadius::ZERO, bar_glass_bg);
            ui.painter().line_segment(
                [
                    Pos2::new(bot_rect.left(), bot_rect.top()),
                    Pos2::new(bot_rect.right(), bot_rect.top()),
                ],
                Stroke::new(1.0_f32, hairline),
            );

            let has_sel_now = !app.fm_selected_paths.is_empty();
            let batch_t = ctx.animate_bool_with_time(
                egui::Id::new("fm_batch_bar_anim_v9"),
                has_sel_now,
                0.18,
            );

            let bot_inner = bot_rect.shrink2(Vec2::new(14.0, 8.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bot_inner), |ui| {
                ui.set_min_size(bot_inner.size());
                if has_sel_now {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.multiply_opacity((0.4 + 0.6 * batch_t).clamp(0.0, 1.0));
                        let sel_txt = if lang.is_en() {
                            format!("{} selected", selected_count)
                        } else {
                            format!("已选 {} 项", selected_count)
                        };
                        Frame::new()
                            .fill(p.accent_soft)
                            .stroke(Stroke::new(1.0_f32, p.accent_border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(9, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(sel_txt)
                                        .size(12.0)
                                        .strong()
                                        .color(p.accent_text),
                                );
                            });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            if studio_button(
                                ui,
                                p,
                                t(lang, "取消", "Clear"),
                                None,
                                ButtonVariant::Subtle,
                                true,
                            )
                            .clicked()
                            {
                                clear_fm_selection(app);
                            }

                            if studio_button(
                                ui,
                                p,
                                t(lang, "删除", "Delete"),
                                Some(Icon::Trash),
                                ButtonVariant::Danger,
                                true,
                            )
                            .clicked()
                            {
                                batch_delete = true;
                            }

                            if selected_count == 1 {
                                if small_icon_btn(
                                    ui,
                                    p,
                                    Icon::Layers,
                                    false,
                                    t(lang, "复制远程路径 (Ctrl+C)", "Copy Remote Path (Ctrl+C)"),
                                )
                                .clicked()
                                {
                                    if let Some(p0) = app.fm_selected_paths.iter().next() {
                                        copy_path_req = Some(p0.clone());
                                    }
                                }

                                if studio_button(
                                    ui,
                                    p,
                                    t(lang, "重命名", "Rename"),
                                    Some(Icon::Edit),
                                    ButtonVariant::Secondary,
                                    true,
                                )
                                .clicked()
                                {
                                    if let Some(p0) = app.fm_selected_paths.iter().next() {
                                        if let Some(e) =
                                            entries.iter().find(|e| &e.full_path == p0).cloned()
                                        {
                                            app.fm_renaming = Some((e.clone(), e.name.clone()));
                                            app.fm_request_rename_focus = true;
                                        }
                                    }
                                }
                            }

                            if studio_button(
                                ui,
                                p,
                                t(lang, "下载", "Download"),
                                Some(Icon::Download),
                                ButtonVariant::Primary,
                                selected_file_count > 0,
                            )
                            .clicked()
                            {
                                batch_download = true;
                            }
                        });
                    });
                } else {
                    // Row A: Status + Upload / New Folder / Bookmark buttons
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let status_str = if app.fm_tab == 2 {
                                if lang.is_en() {
                                    format!("{} saved bookmark(s)", app.config.file_bookmarks.len())
                                } else {
                                    format!("{} 个收藏书签", app.config.file_bookmarks.len())
                                }
                            } else if lang.is_en() {
                                format!(
                                    "{} items · {}",
                                    entries.len(),
                                    format_bytes(total_size_bytes)
                                )
                            } else {
                                format!(
                                    "共 {} 项 · {}",
                                    entries.len(),
                                    format_bytes(total_size_bytes)
                                )
                            };
                            ui.label(
                                RichText::new(status_str)
                                    .font(FontId::monospace(11.5))
                                    .color(p.text_secondary),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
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
                                    if app.fm_show_new_folder {
                                        app.fm_request_new_folder_focus = true;
                                    }
                                }
                                if small_icon_btn(
                                    ui,
                                    p,
                                    Icon::Bookmark,
                                    false,
                                    t(lang, "收藏当前目录为书签", "Bookmark current folder"),
                                )
                                .clicked()
                                {
                                    do_add_bm = true;
                                }
                            });
                        });

                        // Row B: iOS 26 3-Tab Segmented Dock (`最近` / `浏览` / `收藏`)
                        ui.horizontal(|ui| {
                            let seg_w = bot_inner.width().clamp(240.0, 420.0);
                            let left_pad = ((bot_inner.width() - seg_w) * 0.5).max(0.0);
                            if left_pad > 0.0 {
                                ui.add_space(left_pad);
                            }
                            let opts: [(u8, &str); 3] = [
                                (0, t(lang, "最近", "Recents")),
                                (1, t(lang, "浏览", "Browse")),
                                (2, t(lang, "收藏", "Favorites")),
                            ];
                            if ios_segmented_control(
                                ui,
                                p,
                                egui::Id::new("fm_ios_3tab_seg"),
                                &mut app.fm_tab,
                                &opts,
                                seg_w,
                                32.0,
                            ) {
                                clear_fm_selection(app);
                            }
                        });
                    });
                }
            });
        });

    // Mouse right-click on empty area navigates up one folder or exits Files
    if !right_click_consumed
        && !modal_blocked_top
        && open_ctx.is_none()
        && app.file_context_menu.is_none()
        && !modal_editing
        && !typing_text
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

    if let Some(copy_str) = copy_path_req {
        let msg = if copy_str.contains('\n') {
            t(lang, "已复制所选路径到剪贴板", "Copied selected paths to clipboard")
        } else if lang.is_en() {
            "Copied remote path to clipboard"
        } else {
            "已复制远程路径到剪贴板"
        };
        app.copy_to_clipboard(ctx, &copy_str, msg);
    }
    if close_sheet {
        clear_fm_selection(app);
        app.switch_tab(ActiveTab::Deck);
    }
    if let Some(dir) = nav_dir {
        clear_fm_selection(app);
        if let Some(q) = nav_search {
            app.fm_search = q;
        } else {
            app.fm_search.clear();
        }
        app.fm_tab = 1;
        app.load_remote_dir(&dir);
    }
    if let Some(entry) = open_entry {
        app.open_remote_file_in_os(&entry);
    }
    if let Some(entry) = install_apk {
        app.install_remote_apk(&entry);
    }
    if let Some(entry) = download_one {
        app.download_remote_file(&entry);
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
    if let Some(idx) = remove_bm_idx {
        if idx < app.config.file_bookmarks.len() {
            app.config.file_bookmarks.remove(idx);
            app.save_config();
        }
    }
    if batch_download {
        let targets: Vec<RemoteFileEntry> = entries
            .iter()
            .filter(|e| !e.is_dir && app.fm_selected_paths.contains(&e.full_path))
            .cloned()
            .collect();
        app.download_remote_files_to_folder(targets);
        clear_fm_selection(app);
    }
    if batch_delete {
        let targets: Vec<RemoteFileEntry> = entries
            .iter()
            .filter(|e| app.fm_selected_paths.contains(&e.full_path))
            .cloned()
            .collect();
        app.delete_remote_entries(targets);
        clear_fm_selection(app);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_favorites_tab(
    app: &ScrcpyDeskApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: &Palette,
    is_online: bool,
    nav_dir: &mut Option<String>,
    do_add_bm: &mut bool,
    remove_bm_idx: &mut Option<usize>,
    copy_path_req: &mut Option<String>,
) {
    let lang = app.config.language;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t(lang, "我的收藏书签", "Saved Bookmarks"))
                .size(12.5)
                .strong()
                .color(p.text_secondary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if studio_button(
                ui,
                p,
                t(lang, "收藏当前目录", "Bookmark Current"),
                Some(Icon::Bookmark),
                ButtonVariant::Secondary,
                is_online,
            )
            .clicked()
            {
                *do_add_bm = true;
            }
        });
    });
    ui.add_space(6.0);

    let bookmarks: Vec<FileBookmark> = app.config.file_bookmarks.clone();
    if bookmarks.is_empty() {
        Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 4.0).max(200.0));
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(t(
                            lang,
                            "暂无自定义书签，可在浏览文件夹时点击底部书签图标快速添加",
                            "No bookmarks yet. Click the bookmark button while browsing a folder.",
                        ))
                        .size(12.5)
                        .color(p.text_muted),
                    );
                });
            });
    } else {
        Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 4.0).max(200.0));
                let len = bookmarks.len();
                for (idx, bm) in bookmarks.iter().enumerate() {
                    let row_w = ui.available_width();
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, 46.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(10),
                            p.surface_hover,
                        );
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let ic_r = Rect::from_center_size(
                        Pos2::new(rect.left() + 20.0, rect.center().y),
                        Vec2::splat(28.0),
                    );
                    ui.painter()
                        .rect_filled(ic_r, CornerRadius::same(8), p.accent_soft);
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(ic_r.center(), Vec2::splat(15.0)),
                        Icon::Bookmark,
                        p.accent,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 44.0, rect.center().y - 7.5),
                        Align2::LEFT_CENTER,
                        &bm.name,
                        FontId::proportional(13.0),
                        p.text_primary,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 44.0, rect.center().y + 8.5),
                        Align2::LEFT_CENTER,
                        &bm.path,
                        FontId::monospace(10.5),
                        p.text_muted,
                    );

                    // Quick Copy Path + Remove buttons on right
                    let del_r = Rect::from_center_size(
                        Pos2::new(rect.right() - 18.0, rect.center().y),
                        Vec2::splat(24.0),
                    );
                    let del_resp =
                        ui.interact(del_r, ui.id().with(("bm_del", idx)), Sense::click());
                    if del_resp.hovered() {
                        ui.painter()
                            .rect_filled(del_r, CornerRadius::same(6), p.danger_soft);
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(del_r.center(), Vec2::splat(13.0)),
                        Icon::Trash,
                        if del_resp.hovered() {
                            p.danger
                        } else {
                            p.text_muted
                        },
                    );
                    if del_resp
                        .on_hover_text(t(lang, "移除书签", "Remove bookmark"))
                        .clicked()
                    {
                        *remove_bm_idx = Some(idx);
                    }

                    let cp_r = Rect::from_center_size(
                        Pos2::new(rect.right() - 46.0, rect.center().y),
                        Vec2::splat(24.0),
                    );
                    let cp_resp =
                        ui.interact(cp_r, ui.id().with(("bm_copy", idx)), Sense::click());
                    if cp_resp.hovered() {
                        ui.painter()
                            .rect_filled(cp_r, CornerRadius::same(6), p.accent_soft);
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(cp_r.center(), Vec2::splat(13.0)),
                        Icon::Layers,
                        if cp_resp.hovered() {
                            p.accent
                        } else {
                            p.text_muted
                        },
                    );
                    if cp_resp
                        .on_hover_text(t(lang, "复制路径", "Copy path"))
                        .clicked()
                    {
                        *copy_path_req = Some(bm.path.clone());
                    }

                    if resp.clicked() {
                        *nav_dir = Some(bm.path.clone());
                    }

                    if idx + 1 < len {
                        ui.painter().line_segment(
                            [
                                Pos2::new(rect.left() + 44.0, rect.bottom()),
                                Pos2::new(rect.right() - 8.0, rect.bottom()),
                            ],
                            Stroke::new(0.8_f32, p.border),
                        );
                    }
                }
            });
    }

    ui.add_space(14.0);
    ui.label(
        RichText::new(t(lang, "常用系统目录", "System Locations"))
            .size(12.5)
            .strong()
            .color(p.text_secondary),
    );
    ui.add_space(6.0);
    let locs: [(&str, &str, Icon, Color32); 4] = [
        (
            t(lang, "内部存储根目录", "Internal Storage"),
            "/sdcard",
            Icon::Folder,
            Color32::from_rgb(0x00, 0x7A, 0xFF),
        ),
        (
            t(lang, "下载 (Download)", "Downloads"),
            "/sdcard/Download",
            Icon::Download,
            Color32::from_rgb(0x34, 0xC7, 0x59),
        ),
        (
            t(lang, "相册截图 (Screenshots)", "Screenshots"),
            "/sdcard/Pictures/Screenshots",
            Icon::Camera,
            Color32::from_rgb(0xAF, 0x52, 0xDE),
        ),
        (
            t(lang, "微信接收文件", "WeChat Downloads"),
            "/sdcard/Download/WeiXin",
            Icon::File,
            Color32::from_rgb(0x07, 0xC1, 0x60),
        ),
    ];
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 4.0).max(200.0));
            for (idx, (lbl, path, ic, col)) in locs.iter().enumerate() {
                let row_w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 42.0), Sense::click());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(10), p.surface_hover);
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let ic_r = Rect::from_center_size(
                    Pos2::new(rect.left() + 18.0, rect.center().y),
                    Vec2::splat(24.0),
                );
                draw_icon(ui.painter(), ic_r, *ic, *col);
                ui.painter().text(
                    Pos2::new(rect.left() + 40.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    *lbl,
                    FontId::proportional(13.0),
                    p.text_primary,
                );
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(rect.right() - 14.0, rect.center().y),
                        Vec2::splat(13.0),
                    ),
                    Icon::ChevronRight,
                    p.text_muted,
                );
                if resp.clicked() {
                    *nav_dir = Some((*path).to_string());
                }
                if idx < 3 {
                    ui.painter().line_segment(
                        [
                            Pos2::new(rect.left() + 40.0, rect.bottom()),
                            Pos2::new(rect.right() - 8.0, rect.bottom()),
                        ],
                        Stroke::new(0.8_f32, p.border),
                    );
                }
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn render_actionable_state_card(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    badge_bg: Color32,
    badge_fg: Color32,
    title: &str,
    desc: &str,
    primary_label: Option<&str>,
    secondary_label: Option<&str>,
) -> (bool, bool) {
    let mut prim_clicked = false;
    let mut sec_clicked = false;
    ui.add_space(28.0);
    ui.vertical_centered(|ui| {
        Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(22))
            .shadow(p.card_shadow)
            .inner_margin(Margin::symmetric(22, 22))
            .show(ui, |ui| {
                ui.set_max_width(320.0);
                ui.vertical_centered(|ui| {
                    let (cr, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                    ui.painter().circle_filled(cr.center(), 24.0, badge_bg);
                    draw_icon(
                        ui.painter(),
                        Rect::from_center_size(cr.center(), Vec2::splat(22.0)),
                        icon,
                        badge_fg,
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(title)
                            .size(15.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new(desc)
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    if primary_label.is_some() || secondary_label.is_some() {
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if let Some(plbl) = primary_label {
                                if studio_button(ui, p, plbl, None, ButtonVariant::Primary, true)
                                    .clicked()
                                {
                                    prim_clicked = true;
                                }
                            }
                            if let Some(slbl) = secondary_label {
                                if studio_button(ui, p, slbl, None, ButtonVariant::Secondary, true)
                                    .clicked()
                                {
                                    sec_clicked = true;
                                }
                            }
                        });
                    }
                });
            });
    });
    (prim_clicked, sec_clicked)
}

fn draw_filter_chip(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &Palette,
    label: &str,
    active: bool,
) -> egui::Response {
    let font = FontId::proportional(11.5);
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text_primary);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(g.size().x + 20.0, 24.0), Sense::click());
    let bg = if active {
        p.accent
    } else if resp.hovered() {
        p.surface_hover
    } else {
        p.surface_subtle
    };
    let fg = if active {
        p.accent_btn_ink
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn clear_fm_selection(app: &mut ScrcpyDeskApp) {
    app.fm_multi_select = false;
    app.fm_selected_paths.clear();
    app.fm_selected_path = None;
    app.fm_anchor_path = None;
    app.fm_focused_path = None;
    app.fm_marquee_start = None;
    app.fm_marquee_cur = None;
    app.fm_marquee_base_sel.clear();
}

fn select_single(app: &mut ScrcpyDeskApp, path: &str) {
    app.fm_selected_paths.clear();
    app.fm_selected_paths.insert(path.to_string());
    app.fm_selected_path = Some(path.to_string());
    app.fm_anchor_path = Some(path.to_string());
    app.fm_focused_path = Some(path.to_string());
    app.fm_multi_select = true;
}

fn toggle_selection(app: &mut ScrcpyDeskApp, path: &str) {
    if !app.fm_selected_paths.remove(path) {
        app.fm_selected_paths.insert(path.to_string());
    }
    app.fm_anchor_path = Some(path.to_string());
    app.fm_focused_path = Some(path.to_string());
    app.fm_selected_path = app.fm_selected_paths.iter().next().cloned();
    app.fm_multi_select = !app.fm_selected_paths.is_empty();
}

fn apply_desktop_click_select(
    app: &mut ScrcpyDeskApp,
    entries: &[RemoteFileEntry],
    clicked_idx: usize,
    ctrl: bool,
    shift: bool,
) {
    let clicked_path = &entries[clicked_idx].full_path;
    if shift {
        let anchor_idx = app
            .fm_anchor_path
            .as_deref()
            .and_then(|a| entries.iter().position(|e| e.full_path == a))
            .unwrap_or(0);
        let (lo, hi) = if anchor_idx <= clicked_idx {
            (anchor_idx, clicked_idx)
        } else {
            (clicked_idx, anchor_idx)
        };
        if !ctrl {
            app.fm_selected_paths.clear();
        }
        for e in &entries[lo..=hi] {
            app.fm_selected_paths.insert(e.full_path.clone());
        }
        app.fm_focused_path = Some(clicked_path.clone());
        app.fm_selected_path = Some(clicked_path.clone());
        app.fm_multi_select = !app.fm_selected_paths.is_empty();
    } else if ctrl {
        toggle_selection(app, clicked_path);
    } else {
        select_single(app, clicked_path);
    }
}

fn apply_keyboard_nav_select(
    app: &mut ScrcpyDeskApp,
    entries: &[RemoteFileEntry],
    next_idx: usize,
    shift: bool,
) {
    let next_path = entries[next_idx].full_path.clone();
    if shift {
        let anchor_idx = app
            .fm_anchor_path
            .as_deref()
            .and_then(|a| entries.iter().position(|e| e.full_path == a))
            .unwrap_or(next_idx);
        let (lo, hi) = if anchor_idx <= next_idx {
            (anchor_idx, next_idx)
        } else {
            (next_idx, anchor_idx)
        };
        app.fm_selected_paths.clear();
        for e in &entries[lo..=hi] {
            app.fm_selected_paths.insert(e.full_path.clone());
        }
        app.fm_focused_path = Some(next_path.clone());
        app.fm_selected_path = Some(next_path);
        app.fm_multi_select = !app.fm_selected_paths.is_empty();
    } else {
        select_single(app, &next_path);
    }
}

fn build_breadcrumb_segments(dir: &str, lang: crate::i18n::Language) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let norm = dir.trim_end_matches('/');
    if norm == "/sdcard" || norm.starts_with("/sdcard/") {
        out.push((t(lang, "内部存储", "Internal").to_string(), "/sdcard".to_string()));
        if let Some(rest) = norm.strip_prefix("/sdcard/") {
            let mut acc = "/sdcard".to_string();
            for part in rest.split('/').filter(|s| !s.is_empty()) {
                acc.push('/');
                acc.push_str(part);
                out.push((part.to_string(), acc.clone()));
            }
        }
    } else if norm.is_empty() || norm == "/" {
        out.push(("/".to_string(), "/".to_string()));
    } else {
        out.push(("/".to_string(), "/".to_string()));
        let mut acc = String::new();
        for part in norm.split('/').filter(|s| !s.is_empty()) {
            acc.push('/');
            acc.push_str(part);
            out.push((part.to_string(), acc.clone()));
        }
    }
    out
}

fn render_quick_categories(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: &Palette,
    lang: crate::i18n::Language,
    nav_dir: &mut Option<String>,
    nav_search: &mut Option<String>,
) {
    let tonal = |lb: Color32, lf: Color32, db: Color32, df: Color32| {
        if p.is_dark { (db, df) } else { (lb, lf) }
    };
    let cats: [(&str, &str, &str, Icon, (Color32, Color32)); 6] = [
        (
            t(lang, "下载", "Downloads"),
            "/sdcard/Download",
            "",
            Icon::Download,
            tonal(
                Color32::from_rgb(0xDB, 0xEA, 0xFE),
                Color32::from_rgb(0x00, 0x7A, 0xFF),
                Color32::from_rgb(0x1E, 0x3A, 0x68),
                Color32::from_rgb(0x60, 0xA5, 0xFA),
            ),
        ),
        (
            t(lang, "图片", "Images"),
            "/sdcard/DCIM",
            "",
            Icon::Camera,
            tonal(
                Color32::from_rgb(0xFF, 0xE4, 0xEC),
                Color32::from_rgb(0xFF, 0x2D, 0x55),
                Color32::from_rgb(0x4E, 0x1E, 0x2F),
                Color32::from_rgb(0xFB, 0x71, 0x85),
            ),
        ),
        (
            t(lang, "视频", "Videos"),
            "/sdcard/Movies",
            "",
            Icon::Play,
            tonal(
                Color32::from_rgb(0xED, 0xE9, 0xFE),
                Color32::from_rgb(0x58, 0x56, 0xD6),
                Color32::from_rgb(0x2E, 0x2A, 0x5E),
                Color32::from_rgb(0xA5, 0xB4, 0xFC),
            ),
        ),
        (
            t(lang, "音频", "Audio"),
            "/sdcard/Music",
            "",
            Icon::Volume,
            tonal(
                Color32::from_rgb(0xFF, 0xED, 0xD5),
                Color32::from_rgb(0xFF, 0x95, 0x00),
                Color32::from_rgb(0x4B, 0x2E, 0x12),
                Color32::from_rgb(0xFD, 0xBA, 0x74),
            ),
        ),
        (
            t(lang, "文档", "Docs"),
            "/sdcard/Documents",
            "",
            Icon::File,
            tonal(
                Color32::from_rgb(0xE0, 0xF2, 0xFE),
                Color32::from_rgb(0x02, 0x84, 0xC7),
                Color32::from_rgb(0x16, 0x35, 0x4D),
                Color32::from_rgb(0x7D, 0xD3, 0xFC),
            ),
        ),
        (
            t(lang, "安装包", "APKs"),
            "/sdcard/Download",
            ".apk",
            Icon::Package,
            tonal(
                Color32::from_rgb(0xDC, 0xFC, 0xE7),
                Color32::from_rgb(0x16, 0xA3, 0x4A),
                Color32::from_rgb(0x15, 0x3B, 0x27),
                Color32::from_rgb(0x4A, 0xDE, 0x80),
            ),
        ),
    ];

    let gap = 6.0_f32;
    let card_w = ((ui.available_width() - gap * 2.0) / 3.0).max(88.0);
    for row_cats in cats.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (lbl, path, filter_q, ic, (cbg, cfg)) in row_cats {
                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(card_w, 38.0), Sense::click());
                let fill = if cresp.hovered() {
                    if p.is_dark {
                        p.surface_hover
                    } else {
                        Color32::WHITE
                    }
                } else if p.is_dark {
                    p.surface
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 208)
                };
                let bd = if cresp.hovered() {
                    p.accent_border
                } else if p.is_dark {
                    p.border
                } else {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 14)
                };
                ui.painter().rect(
                    cr,
                    CornerRadius::same(12),
                    fill,
                    Stroke::new(1.0_f32, bd),
                    StrokeKind::Inside,
                );
                let ic_c = Pos2::new(cr.left() + 18.0, cr.center().y);
                ui.painter().circle_filled(ic_c, 11.5, *cbg);
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(ic_c, Vec2::splat(12.5)),
                    *ic,
                    *cfg,
                );
                ui.painter().text(
                    Pos2::new(cr.left() + 35.0, cr.center().y),
                    Align2::LEFT_CENTER,
                    *lbl,
                    FontId::proportional(12.5),
                    p.text_primary,
                );
                if cresp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if cresp.clicked() {
                    *nav_dir = Some((*path).to_string());
                    *nav_search = Some((*filter_q).to_string());
                }
            }
        });
        ui.add_space(5.0);
    }
}

fn small_icon_btn(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    active: bool,
    tip: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let bg = if active {
        p.accent_soft
    } else if resp.hovered() {
        p.surface_hover
    } else if p.is_dark {
        p.surface
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 210)
    };
    ui.painter().rect(
        r,
        CornerRadius::same(10),
        bg,
        Stroke::new(
            1.0_f32,
            if active { p.accent_border } else { p.border },
        ),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(r.center(), Vec2::splat(15.0)),
        icon,
        if active { p.accent } else { p.text_primary },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tip)
}

fn small_icon_btn_compact(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    tip: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(7), p.accent_soft);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    draw_icon(
        ui.painter(),
        Rect::from_center_size(r.center(), Vec2::splat(13.0)),
        icon,
        if resp.hovered() { p.accent } else { p.text_muted },
    );
    resp.on_hover_text(tip)
}

fn draw_desktop_list_row(
    ui: &mut egui::Ui,
    p: &Palette,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    selected: bool,
    focused: bool,
    any_selected: bool,
    lang: crate::i18n::Language,
) -> (egui::Response, RowInlineAction) {
    let is_apk = !entry.is_dir && entry.name.to_ascii_lowercase().ends_with(".apk");
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 48.0), Sense::click());

    let pointer_in_row = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|pos| rect.contains(pos));
    let is_hovered = resp.hovered() || pointer_in_row;
    let show_actions = is_hovered || selected;
    let show_checkbox = any_selected || is_hovered || selected;

    let bg = if selected {
        if p.is_dark {
            Color32::from_rgba_unmultiplied(10, 132, 255, 44)
        } else {
            Color32::from_rgba_unmultiplied(0, 122, 255, 24)
        }
    } else if is_hovered {
        if p.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 10)
        }
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
    }

    if selected {
        let ind = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0, rect.top() + 9.0),
            Vec2::new(3.0, rect.height() - 18.0),
        );
        ui.painter().rect_filled(ind, CornerRadius::same(2), p.accent);
    } else if focused {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(11),
            Stroke::new(1.0_f32, p.accent_border),
            StrokeKind::Inside,
        );
    }

    if is_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut action = RowInlineAction::None;

    let mut x = rect.left() + 10.0;
    if show_checkbox {
        let cb_hit = Rect::from_center_size(Pos2::new(x + 8.0, rect.center().y), Vec2::splat(24.0));
        let cb_resp = ui.interact(
            cb_hit,
            ui.id().with(("fm_row_cb", &entry.full_path)),
            Sense::click(),
        );
        let cb = Rect::from_center_size(cb_hit.center(), Vec2::splat(16.0));
        ui.painter().rect(
            cb,
            CornerRadius::same(5),
            if selected {
                p.accent
            } else if cb_resp.hovered() {
                p.accent_soft
            } else if p.is_dark {
                Color32::TRANSPARENT
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 210)
            },
            Stroke::new(
                1.3_f32,
                if selected || cb_resp.hovered() {
                    p.accent
                } else {
                    p.border_strong
                },
            ),
            StrokeKind::Inside,
        );
        if selected {
            draw_icon(
                ui.painter(),
                Rect::from_center_size(cb.center(), Vec2::splat(10.5)),
                Icon::Check,
                p.accent_btn_ink,
            );
        }
        if cb_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if cb_resp.clicked() {
            action = RowInlineAction::ToggleCheck;
        }
        x += 24.0;
    }

    let th_rect = Rect::from_min_size(Pos2::new(x, rect.center().y - 16.0), Vec2::splat(32.0));
    draw_file_thumb(ui, th_rect, entry, thumb, p);
    x += 42.0;

    let right_reserve = if show_actions {
        if is_apk {
            86.0
        } else if !entry.is_dir {
            66.0
        } else {
            38.0
        }
    } else {
        12.0
    };

    let max_chars = ((rect.right() - right_reserve - x) / 7.5).max(8.0) as usize;
    let disp_name: String = if entry.name.chars().count() > max_chars {
        format!(
            "{}…",
            entry
                .name
                .chars()
                .take(max_chars.saturating_sub(1))
                .collect::<String>()
        )
    } else {
        entry.name.clone()
    };
    ui.painter().text(
        Pos2::new(x, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        &disp_name,
        FontId::proportional(13.0),
        p.text_primary,
    );

    let meta = if entry.is_dir {
        if entry.modified.is_empty() {
            t(lang, "文件夹", "Folder").to_string()
        } else {
            entry.modified.clone()
        }
    } else if entry.modified.is_empty() {
        format_bytes(entry.size_bytes)
    } else {
        format!("{} · {}", format_bytes(entry.size_bytes), entry.modified)
    };
    ui.painter().text(
        Pos2::new(x, rect.center().y + 8.5),
        Align2::LEFT_CENTER,
        &meta,
        FontId::monospace(10.5),
        p.text_secondary,
    );

    if show_actions {
        let mut rx = rect.right() - 8.0;

        let more_r = Rect::from_center_size(Pos2::new(rx - 13.0, rect.center().y), Vec2::splat(26.0));
        let more_resp = ui.interact(
            more_r,
            ui.id().with(("fm_row_more", &entry.full_path)),
            Sense::click(),
        );
        if more_resp.hovered() {
            ui.painter().rect_filled(
                more_r,
                CornerRadius::same(8),
                if p.is_dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                } else {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 16)
                },
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        draw_three_dots(
            ui.painter(),
            more_r.center(),
            if more_resp.hovered() {
                p.text_primary
            } else {
                p.text_secondary
            },
        );
        if more_resp
            .on_hover_text(t(lang, "更多操作", "More actions"))
            .clicked()
        {
            action = RowInlineAction::MoreMenu;
        }
        rx -= 30.0;

        if is_apk {
            let inst_r = Rect::from_center_size(
                Pos2::new(rx - 24.0, rect.center().y),
                Vec2::new(46.0, 24.0),
            );
            let inst_resp = ui.interact(
                inst_r,
                ui.id().with(("fm_row_apk", &entry.full_path)),
                Sense::click(),
            );
            ui.painter().rect_filled(
                inst_r,
                CornerRadius::same(12),
                if inst_resp.hovered() {
                    p.accent_hover
                } else {
                    p.accent
                },
            );
            ui.painter().text(
                inst_r.center(),
                Align2::CENTER_CENTER,
                t(lang, "安装", "Install"),
                FontId::proportional(11.0),
                p.accent_btn_ink,
            );
            if inst_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if inst_resp.clicked() {
                action = RowInlineAction::InstallApk;
            }
        } else if !entry.is_dir {
            let dl_r = Rect::from_center_size(Pos2::new(rx - 13.0, rect.center().y), Vec2::splat(26.0));
            let dl_resp = ui.interact(
                dl_r,
                ui.id().with(("fm_row_dl", &entry.full_path)),
                Sense::click(),
            );
            if dl_resp.hovered() {
                ui.painter().rect_filled(dl_r, CornerRadius::same(8), p.accent_soft);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            draw_icon(
                ui.painter(),
                Rect::from_center_size(dl_r.center(), Vec2::splat(14.0)),
                Icon::Download,
                if dl_resp.hovered() {
                    p.accent
                } else {
                    p.text_secondary
                },
            );
            if dl_resp
                .on_hover_text(t(lang, "下载到电脑", "Download to PC"))
                .clicked()
            {
                action = RowInlineAction::Download;
            }
        }
    }

    (resp, action)
}

fn draw_three_dots(painter: &egui::Painter, center: Pos2, color: Color32) {
    for dx in [-4.5_f32, 0.0, 4.5] {
        painter.circle_filled(Pos2::new(center.x + dx, center.y), 1.45, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_grid_file_cell(
    ui: &mut egui::Ui,
    p: &Palette,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    width: f32,
    selected: bool,
    focused: bool,
    any_selected: bool,
    lang: crate::i18n::Language,
) -> (egui::Response, RowInlineAction) {
    let is_apk = !entry.is_dir && entry.name.to_ascii_lowercase().ends_with(".apk");
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, width + 32.0), Sense::click());
    let pointer_in = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|pos| rect.contains(pos));
    let is_hovered = resp.hovered() || pointer_in;

    if selected {
        ui.painter().rect(
            rect,
            CornerRadius::same(14),
            if p.is_dark {
                Color32::from_rgba_unmultiplied(10, 132, 255, 44)
            } else {
                Color32::from_rgba_unmultiplied(0, 122, 255, 24)
            },
            Stroke::new(1.5_f32, p.accent),
            StrokeKind::Inside,
        );
    } else if is_hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(14),
            if p.is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 10)
            },
        );
    } else if focused {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(14),
            Stroke::new(1.0_f32, p.accent_border),
            StrokeKind::Inside,
        );
    }
    if is_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let tb = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
        Vec2::splat(width - 16.0),
    );
    draw_file_thumb(ui, tb, entry, thumb, p);

    let mut action = RowInlineAction::None;

    // Top-left checkbox on hover/select
    if any_selected || is_hovered || selected {
        let cb_hit =
            Rect::from_center_size(Pos2::new(tb.left() + 12.0, tb.top() + 12.0), Vec2::splat(22.0));
        let cb_resp = ui.interact(
            cb_hit,
            ui.id().with(("fm_grid_cb", &entry.full_path)),
            Sense::click(),
        );
        let cb = Rect::from_center_size(cb_hit.center(), Vec2::splat(16.0));
        ui.painter().rect(
            cb,
            CornerRadius::same(5),
            if selected {
                p.accent
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, if p.is_dark { 46 } else { 225 })
            },
            Stroke::new(1.3_f32, if selected { p.accent } else { p.border_strong }),
            StrokeKind::Inside,
        );
        if selected {
            draw_icon(
                ui.painter(),
                Rect::from_center_size(cb.center(), Vec2::splat(10.0)),
                Icon::Check,
                p.accent_btn_ink,
            );
        }
        if cb_resp.clicked() {
            action = RowInlineAction::ToggleCheck;
        }

        // Top-right frosted ··· More context menu trigger on grid tile
        let more_hit = Rect::from_center_size(
            Pos2::new(tb.right() - 13.0, tb.top() + 13.0),
            Vec2::splat(22.0),
        );
        let more_resp = ui.interact(
            more_hit,
            ui.id().with(("fm_grid_more", &entry.full_path)),
            Sense::click(),
        );
        ui.painter().circle_filled(
            more_hit.center(),
            10.5,
            if more_resp.hovered() {
                p.surface_elevated
            } else if p.is_dark {
                Color32::from_rgba_unmultiplied(28, 28, 32, 210)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 224)
            },
        );
        draw_three_dots(
            ui.painter(),
            more_hit.center(),
            if more_resp.hovered() {
                p.text_primary
            } else {
                p.text_secondary
            },
        );
        if more_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if more_resp.clicked() {
            action = RowInlineAction::MoreMenu;
        }
    }

    // APK quick install pill badge on bottom of APK thumbnail
    if is_apk {
        let apk_r = Rect::from_center_size(
            Pos2::new(tb.center().x, tb.bottom() - 12.0),
            Vec2::new((tb.width() - 10.0).min(56.0), 19.0),
        );
        let apk_resp = ui.interact(
            apk_r,
            ui.id().with(("fm_grid_apk", &entry.full_path)),
            Sense::click(),
        );
        ui.painter().rect_filled(
            apk_r,
            CornerRadius::same(10),
            if apk_resp.hovered() {
                Color32::from_rgb(0x28, 0xA7, 0x45)
            } else {
                Color32::from_rgb(0x34, 0xC7, 0x59)
            },
        );
        ui.painter().text(
            apk_r.center(),
            Align2::CENTER_CENTER,
            t(lang, "安装 APK", "Install"),
            FontId::proportional(10.0),
            Color32::WHITE,
        );
        if apk_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if apk_resp.clicked() {
            action = RowInlineAction::InstallApk;
        }
    }

    let max_ch = ((width - 12.0) / 7.4).max(7.0) as usize;
    let short: String = if entry.name.chars().count() > max_ch {
        format!(
            "{}…",
            entry
                .name
                .chars()
                .take(max_ch.saturating_sub(1))
                .collect::<String>()
        )
    } else {
        entry.name.clone()
    };
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom() - 14.0),
        Align2::CENTER_CENTER,
        &short,
        FontId::proportional(11.5),
        p.text_primary,
    );

    (resp.on_hover_text(&entry.name), action)
}

fn draw_file_thumb(
    ui: &mut egui::Ui,
    rect: Rect,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    p: &Palette,
) {
    let rad = if rect.width() <= 36.0 { 8 } else { 12 };
    if let Some(tex) = thumb {
        egui::Image::from_texture((tex.id(), rect.size()))
            .corner_radius(CornerRadius::same(rad))
            .paint_at(ui, rect);
        return;
    }

    let painter = ui.painter();
    let lower = entry.name.to_ascii_lowercase();
    let (bg, fg, icon) = if entry.is_dir {
        (
            if p.is_dark {
                Color32::from_rgb(0x16, 0x35, 0x5E)
            } else {
                Color32::from_rgb(0xDB, 0xEE, 0xFF)
            },
            if p.is_dark {
                Color32::from_rgb(0x38, 0xBD, 0xF8)
            } else {
                Color32::from_rgb(0x00, 0x7A, 0xFF)
            },
            Icon::Folder,
        )
    } else if lower.ends_with(".apk") || lower.ends_with(".apks") || lower.ends_with(".xapk") {
        (p.success_soft, p.success, Icon::Package)
    } else if adb::is_image_filename(&entry.name) {
        (
            if p.is_dark {
                Color32::from_rgb(0x4E, 0x1E, 0x2F)
            } else {
                Color32::from_rgb(0xFF, 0xE4, 0xEC)
            },
            Color32::from_rgb(0xFF, 0x2D, 0x55),
            Icon::Camera,
        )
    } else if is_video_filename(&entry.name) {
        (
            if p.is_dark {
                Color32::from_rgb(0x2E, 0x2A, 0x5E)
            } else {
                Color32::from_rgb(0xED, 0xE9, 0xFE)
            },
            Color32::from_rgb(0x58, 0x56, 0xD6),
            Icon::Play,
        )
    } else if is_audio_filename(&entry.name) {
        (
            if p.is_dark {
                Color32::from_rgb(0x4B, 0x2E, 0x12)
            } else {
                Color32::from_rgb(0xFF, 0xED, 0xD5)
            },
            Color32::from_rgb(0xFF, 0x95, 0x00),
            Icon::Volume,
        )
    } else if is_package_or_archive(&entry.name) {
        (p.warning_soft, p.warning, Icon::Layers)
    } else if is_doc_filename(&entry.name) {
        (
            if p.is_dark {
                Color32::from_rgb(0x16, 0x35, 0x4D)
            } else {
                Color32::from_rgb(0xE0, 0xF2, 0xFE)
            },
            Color32::from_rgb(0x02, 0x84, 0xC7),
            Icon::File,
        )
    } else if p.is_dark {
        (p.surface_subtle, p.text_secondary, Icon::File)
    } else {
        (
            Color32::from_rgba_unmultiplied(15, 23, 42, 11),
            Color32::from_rgb(0x47, 0x55, 0x69),
            Icon::File,
        )
    };
    painter.rect_filled(rect, CornerRadius::same(rad), bg);
    draw_icon(
        painter,
        Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.48)),
        icon,
        fg,
    );

    // Subtle extension badge in large grid thumbnails for non-dir, non-APK files
    if !entry.is_dir && rect.width() >= 54.0 && !lower.ends_with(".apk") {
        if let Some(ext) = entry.name.rsplit('.').next() {
            if !ext.is_empty() && ext.len() <= 4 {
                let badge_txt = ext.to_ascii_uppercase();
                let br = Rect::from_min_max(
                    Pos2::new(rect.right() - 32.0, rect.bottom() - 16.0),
                    Pos2::new(rect.right() - 4.0, rect.bottom() - 4.0),
                );
                painter.rect_filled(
                    br,
                    CornerRadius::same(4),
                    if p.is_dark {
                        Color32::from_rgba_unmultiplied(0, 0, 0, 145)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 220)
                    },
                );
                painter.text(
                    br.center(),
                    Align2::CENTER_CENTER,
                    &badge_txt,
                    FontId::monospace(8.5),
                    fg,
                );
            }
        }
    }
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
