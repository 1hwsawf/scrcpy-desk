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

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowInlineAction {
    None,
    ToggleCheck,
    InstallApk,
    Download,
    MoreMenu,
}

pub fn render_files_sheet(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let sheet_rect = screen;

    let selected = app.selected_device().cloned();
    let is_online = selected
        .as_ref()
        .is_some_and(|d| d.state == DeviceState::Online);
    let serial = selected.as_ref().map(|d| d.serial.clone()).unwrap_or_default();

    // Build filtered + sorted entry list up front so keyboard shortcuts & rendering share exact ordering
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

    // Keep fm_multi_select in sync with desktop selection set (no separate manual toggle needed)
    app.fm_multi_select = !app.fm_selected_paths.is_empty();

    let mut close_sheet = false;
    let mut nav_dir: Option<String> = None;
    let mut open_entry: Option<RemoteFileEntry> = None;
    let mut install_apk: Option<RemoteFileEntry> = None;
    let mut download_one: Option<RemoteFileEntry> = None;
    let mut open_ctx: Option<(Pos2, RemoteFileEntry)> = None;
    let mut do_upload = false;
    let mut do_add_bm = false;
    let mut batch_download = false;
    let mut batch_delete = false;
    let mut kb_scroll_target: Option<String> = None;
    let mut nav_search: Option<String> = None;

    let modal_editing = app.fm_renaming.is_some() || app.fm_show_new_folder;
    let modal_blocked_top = app.show_close_dialog
        || app.editing_alias_serial.is_some()
        || app.editing_app_override.is_some()
        || app.device_dropdown_open;
    let typing_text = ctx.wants_keyboard_input();

    // Desktop Keyboard Shortcuts (Ctrl+F, Ctrl+A, Up/Down, Enter, Backspace, F2, Delete, Esc)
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
        } else if !app.fm_selected_paths.is_empty() {
            app.fm_selected_paths.clear();
            app.fm_selected_path = None;
            app.fm_focused_path = None;
            app.fm_anchor_path = None;
            app.fm_multi_select = false;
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
    let y_off = (1.0 - ease) * 18.0;

    let canvas_bg = if p.is_dark {
        p.canvas
    } else {
        Color32::from_rgb(0xF4, 0xF6, 0xF9)
    };
    let bar_glass_bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(0x1A, 0x1D, 0x26, 236)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 217)
    };
    let hairline = if p.is_dark {
        p.border
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 18)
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

    egui::Area::new(egui::Id::new("files_sheet_v6"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(sheet_rect.left(), sheet_rect.top() + y_off))
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.multiply_opacity(ease.max(0.05));
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());

            // Paint cool-slate canvas background
            ui.painter().rect_filled(sheet_rect, CornerRadius::ZERO, canvas_bg);
            if !p.is_dark {
                // Subtle vertical cool-white sheen at top of Light Mode canvas
                let top_glow = Rect::from_min_size(
                    sheet_rect.min,
                    Vec2::new(sheet_rect.width(), sheet_rect.height() * 0.25),
                );
                ui.painter().rect_filled(
                    top_glow,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 60),
                );
            }

            // 1. Frosted Top Navigation & Search Header
            let top_bar_resp = Frame::new()
                .fill(bar_glass_bg)
                .stroke(Stroke::NONE)
                .inner_margin(Margin {
                    left: 14,
                    right: 14,
                    top: 10,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    ui.set_width((sheet_rect.width() - 28.0).max(240.0));

                    // Row 1: Back to Deck + Title + Compact Search Pill + View/Refresh buttons
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        let (br, bresp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                        ui.painter().rect_filled(
                            br,
                            CornerRadius::same(10),
                            if bresp.hovered() {
                                if p.is_dark {
                                    p.surface_hover
                                } else {
                                    Color32::from_rgba_unmultiplied(15, 23, 42, 14)
                                }
                            } else {
                                Color32::TRANSPARENT
                            },
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(br.center(), Vec2::splat(18.0)),
                            Icon::ArrowBack,
                            p.text_primary,
                        );
                        if bresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if bresp
                            .on_hover_text(t(lang, "返回主界面 (Esc)", "Back to Desk (Esc)"))
                            .clicked()
                        {
                            close_sheet = true;
                        }

                        ui.label(
                            RichText::new(t(lang, "文件极客", "Files"))
                                .size(17.5)
                                .strong()
                                .color(p.text_primary),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            if small_icon_btn(ui, p, Icon::Refresh, t(lang, "刷新目录", "Refresh"))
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
                                t(lang, "切换为紧凑列表视图", "Switch to Compact List View")
                            } else {
                                t(lang, "切换为缩略图网格视图", "Switch to Thumbnail Grid View")
                            };
                            if small_icon_btn(ui, p, view_icon, view_tip).clicked() {
                                app.config.fm_grid_view = !app.config.fm_grid_view;
                                app.save_config();
                            }
                        });
                    });

                    ui.add_space(8.0);

                    // Row 2: Crisp Compact Search Input (supports Ctrl+F focus)
                    let search_bg = if p.is_dark {
                        p.surface_subtle
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 11)
                    };
                    Frame::new()
                        .fill(search_bg)
                        .stroke(Stroke::new(1.0_f32, hairline))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(11, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                                draw_icon(ui.painter(), ic_r, Icon::Search, p.text_muted);

                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut app.fm_search)
                                        .frame(false)
                                        .font(FontId::proportional(13.0))
                                        .desired_width((ui.available_width() - 24.0).max(100.0))
                                        .hint_text(
                                            RichText::new(t(
                                                lang,
                                                "搜索当前目录... (Ctrl+F)",
                                                "Search current folder... (Ctrl+F)",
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
                                    let (cr, cresp) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                    draw_icon(
                                        ui.painter(),
                                        Rect::from_center_size(cr.center(), Vec2::splat(11.0)),
                                        Icon::Close,
                                        if cresp.hovered() { p.text_primary } else { p.text_muted },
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

                    ui.add_space(8.0);

                    // Row 3: Dedicated Parent-Up Button + Clickable Breadcrumb Navigation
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
                                if p.is_dark {
                                    p.surface_hover
                                } else {
                                    Color32::from_rgba_unmultiplied(15, 23, 42, 14)
                                }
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
                            .on_hover_text(t(lang, "返回上级目录 (Backspace)", "Parent folder (Backspace)"))
                            .clicked()
                            && !at_root
                        {
                            nav_dir = Some(adb::parent_remote_path(&app.fm_current_dir));
                        }

                        // Clickable Breadcrumb Segments
                        let crumbs = build_breadcrumb_segments(&app.fm_current_dir, lang);
                        egui::ScrollArea::horizontal()
                            .id_salt("fm_breadcrumb_scroll")
                            .stick_to_right(true)
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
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
                                                if p.is_dark {
                                                    p.surface_hover
                                                } else {
                                                    Color32::from_rgba_unmultiplied(37, 99, 235, 16)
                                                },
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
                        Color32::from_rgba_unmultiplied(255, 255, 255, 235)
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

            // 2. Clickable Column Sort Header Bar (Compact List View)
            if !app.config.fm_grid_view && is_online && !entries.is_empty() {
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
                    let cresp = ui.interact(rect, ui.id().with(("fm_col_hdr", col_kind as u8)), Sense::click());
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
                            app.fm_sort_desc = matches!(col_kind, FileSortBy::Modified | FileSortBy::Size);
                        }
                    }
                }
            }

            // 3. Scrollable File List / Thumbnail Grid Viewport (with Desktop Marquee Selection!)
            let bottom_bar_h = 52.0_f32;
            let list_h = (sheet_rect.bottom() - ui.cursor().top() - bottom_bar_h).max(120.0);
            viewport_rect = Rect::from_min_size(
                Pos2::new(sheet_rect.left(), ui.cursor().top()),
                Vec2::new(sheet_rect.width(), list_h),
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
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width((sheet_rect.width() - 24.0).max(220.0));

                            // Quick Category Shortcuts (compact 2x3 row at /sdcard root)
                            if app.fm_current_dir == "/sdcard" && app.fm_search.trim().is_empty() {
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
                                ui.add_space(48.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(t(lang, "请先连接手机设备", "Connect a device first"))
                                            .size(13.0)
                                            .color(p.text_muted),
                                    );
                                });
                            } else if app.fm_loading && entries.is_empty() {
                                ui.add_space(48.0);
                                ui.vertical_centered(|ui| {
                                    ui.spinner();
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(t(lang, "正在读取目录...", "Loading directory..."))
                                            .size(12.5)
                                            .color(p.text_muted),
                                    );
                                });
                            } else if let Some(err) = &app.fm_error {
                                ui.label(RichText::new(err).size(12.0).color(p.danger));
                            } else if entries.is_empty() {
                                ui.add_space(48.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(t(
                                            lang,
                                            "当前目录为空（可从桌面直接拖入文件上传）",
                                            "Empty folder (drag & drop files from PC to upload)",
                                        ))
                                        .size(12.5)
                                        .color(p.text_muted),
                                    );
                                });
                            } else if app.config.fm_grid_view {
                                // Responsive Thumbnail Grid View
                                let gap = 8.0_f32;
                                let cols = ((ui.available_width() + gap) / 106.0)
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

                                            let (resp, cb_clicked) = draw_grid_file_cell(
                                                ui,
                                                p,
                                                entry,
                                                thumb.as_ref(),
                                                cell_w,
                                                is_sel,
                                                is_focused,
                                                any_selected,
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

                                            if cb_clicked {
                                                any_item_interacted = true;
                                                toggle_selection(app, &entry.full_path);
                                            } else if resp.double_clicked() {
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
                                // High-Density Desktop Compact List View (48px rows, 32x32 icons, hover inline actions)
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
            let overlay_blocked = app.show_close_dialog
                || app.editing_alias_serial.is_some()
                || app.editing_app_override.is_some()
                || app.device_dropdown_open;
            if !os_dragging
                && app.file_context_menu.is_none()
                && !modal_editing
                && !overlay_blocked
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

                            // Paint crisp macOS/Windows-style tech-blue selection box
                            let mp = ui.painter().with_clip_rect(viewport_rect);
                            mp.rect(
                                m_rect,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(37, 99, 235, 30),
                                Stroke::new(1.2_f32, p.accent),
                                StrokeKind::Inside,
                            );
                        }
                    }
                } else {
                    // On release: if it was a plain click on blank space (no drag & no item hit), clear selection
                    if let (Some(start), Some(cur)) = (app.fm_marquee_start, app.fm_marquee_cur) {
                        if start.distance(cur) < 7.0
                            && !any_item_interacted
                            && !ctrl_held
                            && !shift_held
                            && viewport_rect.contains(start)
                        {
                            app.fm_selected_paths.clear();
                            app.fm_selected_path = None;
                            app.fm_focused_path = None;
                            app.fm_anchor_path = None;
                            app.fm_multi_select = false;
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

            // 4. Frosted Bottom Bar: Clean Status Bar (0 selected) OR Floating Batch Action Bar (>=1 selected)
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

            let bot_inner = bot_rect.shrink2(Vec2::new(14.0, 9.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bot_inner), |ui| {
                ui.set_min_size(bot_inner.size());
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if has_sel_now {
                        ui.multiply_opacity((0.4 + 0.6 * batch_t).clamp(0.0, 1.0));
                        // Selection count pill badge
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
                                app.fm_selected_paths.clear();
                                app.fm_selected_path = None;
                                app.fm_focused_path = None;
                                app.fm_anchor_path = None;
                                app.fm_multi_select = false;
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
                    } else {
                        // Normal Desktop Status Bar: item count & size on left, core high-freq actions on right
                        let status_str = if lang.is_en() {
                            format!("{} items · {}", entries.len(), format_bytes(total_size_bytes))
                        } else {
                            format!("共 {} 项 · {}", entries.len(), format_bytes(total_size_bytes))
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
                                t(lang, "收藏当前目录为书签", "Bookmark current folder"),
                            )
                            .clicked()
                            {
                                do_add_bm = true;
                            }
                        });
                    }
                });
            });
        });

    let modal_blocked = app.show_close_dialog
        || app.editing_alias_serial.is_some()
        || app.editing_app_override.is_some()
        || app.device_dropdown_open;

    // Mouse right-click on empty area navigates up one folder or exits Files
    if !right_click_consumed
        && !modal_blocked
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
                Color32::from_rgb(0x25, 0x63, 0xEB),
                Color32::from_rgb(0x1E, 0x3A, 0x68),
                Color32::from_rgb(0x93, 0xC5, 0xFD),
            ),
        ),
        (
            t(lang, "图片", "Images"),
            "/sdcard/DCIM",
            "",
            Icon::Camera,
            tonal(
                Color32::from_rgb(0xD1, 0xFA, 0xE5),
                Color32::from_rgb(0x05, 0x96, 0x69),
                Color32::from_rgb(0x16, 0x3A, 0x2A),
                Color32::from_rgb(0x6E, 0xE7, 0xB7),
            ),
        ),
        (
            t(lang, "视频", "Videos"),
            "/sdcard/Movies",
            "",
            Icon::Play,
            tonal(
                Color32::from_rgb(0xFE, 0xE2, 0xE2),
                Color32::from_rgb(0xDC, 0x26, 0x26),
                Color32::from_rgb(0x4E, 0x20, 0x20),
                Color32::from_rgb(0xFC, 0xA5, 0xA5),
            ),
        ),
        (
            t(lang, "音频", "Audio"),
            "/sdcard/Music",
            "",
            Icon::AndroidVolume,
            tonal(
                Color32::from_rgb(0xFE, 0xF3, 0xC7),
                Color32::from_rgb(0xD9, 0x77, 0x06),
                Color32::from_rgb(0x47, 0x2F, 0x16),
                Color32::from_rgb(0xFC, 0xD3, 0x4D),
            ),
        ),
        (
            t(lang, "文档", "Docs"),
            "/sdcard/Documents",
            "",
            Icon::File,
            tonal(
                Color32::from_rgb(0xE0, 0xE7, 0xFF),
                Color32::from_rgb(0x4F, 0x46, 0xE5),
                Color32::from_rgb(0x28, 0x29, 0x52),
                Color32::from_rgb(0xA5, 0xB4, 0xFC),
            ),
        ),
        (
            t(lang, "安装包", "APKs"),
            "/sdcard/Download",
            ".apk",
            Icon::Package,
            tonal(
                Color32::from_rgb(0xCF, 0xFA, 0xFE),
                Color32::from_rgb(0x08, 0x91, 0xB2),
                Color32::from_rgb(0x16, 0x3B, 0x42),
                Color32::from_rgb(0x67, 0xE8, 0xF9),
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
                    Color32::from_rgba_unmultiplied(255, 255, 255, 198)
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
                    CornerRadius::same(11),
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

fn small_icon_btn(ui: &mut egui::Ui, p: &Palette, icon: Icon, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let bg = if resp.hovered() {
        if p.is_dark {
            p.surface_hover
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 14)
        }
    } else if p.is_dark {
        p.surface
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 210)
    };
    ui.painter().rect(
        r,
        CornerRadius::same(9),
        bg,
        Stroke::new(
            1.0_f32,
            if p.is_dark {
                p.border
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 18)
            },
        ),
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

/// High-density 48px desktop file row:
/// - Hover: rgba(15,23,42,0.04) cool tint; Selected: rgba(37,99,235,0.10) + 3px left #2563EB accent bar
/// - Leading hover/selection checkbox (zero clutter when idle)
/// - 32x32px crisp rounded icon
/// - #0F172A filename + #64748B monospace tabular metadata
/// - Converged right-side inline actions revealed ONLY on hover or selection (Install / Download / ···)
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

    // Row fill: subtle cool-slate hover (0.04) or soft tech-blue selection (0.10)
    let bg = if selected {
        if p.is_dark {
            Color32::from_rgba_unmultiplied(59, 130, 246, 42)
        } else {
            Color32::from_rgba_unmultiplied(37, 99, 235, 26)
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
        ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
    }

    // 3px left accent indicator bar on selected rows
    if selected {
        let ind = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0, rect.top() + 9.0),
            Vec2::new(3.0, rect.height() - 18.0),
        );
        ui.painter().rect_filled(ind, CornerRadius::same(2), p.accent);
    } else if focused {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, p.accent_border),
            StrokeKind::Inside,
        );
    }

    if is_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut action = RowInlineAction::None;

    // Leading checkbox (visible on hover or whenever any item is selected)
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

    // Crisp 32x32px rounded file icon
    let th_rect = Rect::from_min_size(Pos2::new(x, rect.center().y - 16.0), Vec2::splat(32.0));
    draw_file_thumb(ui, th_rect, entry, thumb, p);
    x += 42.0;

    // Reserve right space when inline actions are shown on hover/select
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

    // High-contrast filename (#0F172A in Light Mode) + tabular monospace metadata (#64748B)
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

    // Converged inline action buttons (ONLY revealed on hover or selection)
    if show_actions {
        let mut rx = rect.right() - 8.0;

        // `···` More context menu button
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
            // Compact tech-blue Install pill (only visible on hover/select)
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
            // Lightweight Download-to-PC icon button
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

fn draw_grid_file_cell(
    ui: &mut egui::Ui,
    p: &Palette,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    width: f32,
    selected: bool,
    focused: bool,
    any_selected: bool,
) -> (egui::Response, bool) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, width + 28.0), Sense::click());
    let pointer_in = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|pos| rect.contains(pos));
    let is_hovered = resp.hovered() || pointer_in;

    if selected {
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            if p.is_dark {
                Color32::from_rgba_unmultiplied(59, 130, 246, 42)
            } else {
                Color32::from_rgba_unmultiplied(37, 99, 235, 26)
            },
            Stroke::new(1.5_f32, p.accent),
            StrokeKind::Inside,
        );
    } else if is_hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(12),
            if p.is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 10)
            },
        );
    } else if focused {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(12),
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

    let mut cb_clicked = false;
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
                Color32::from_rgba_unmultiplied(255, 255, 255, if p.is_dark { 40 } else { 225 })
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
            cb_clicked = true;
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
        Pos2::new(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        &short,
        FontId::proportional(11.5),
        p.text_primary,
    );

    (resp.on_hover_text(&entry.name), cb_clicked)
}

fn draw_file_thumb(
    ui: &egui::Ui,
    rect: Rect,
    entry: &RemoteFileEntry,
    thumb: Option<&egui::TextureHandle>,
    p: &Palette,
) {
    let rad = if rect.width() <= 36.0 { 8 } else { 10 };
    if let Some(tex) = thumb {
        egui::Image::from_texture((tex.id(), rect.size()))
            .corner_radius(CornerRadius::same(rad))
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
        Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.50)),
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
