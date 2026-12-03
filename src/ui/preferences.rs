use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, Ui, Vec2,
};

use crate::app::{LogLevel, ScrcpyDeskApp, GITHUB_REPO_URL};
use crate::config::{CloseAction, LaunchMode, ThemeMode};
use crate::i18n::{t, Language};
use crate::paths;
use crate::scrcpy;
use crate::system;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{studio_button, studio_slider, studio_toggle, ButtonVariant};

/// Full-window native Android 15 `投屏设置` (Desk Settings) app — Scheme 1 (Pixel Material You).
/// Opens edge-to-edge inside the portrait window with native Android open/close & subpage slide animations.
pub fn render_fullscreen_settings(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let anim = app.settings_anim;
    if !app.settings_open && anim <= 0.002 {
        app.settings_subpage = None;
        app.settings_direct_subpage = false;
        return;
    }

    let lang = app.config.language;
    let screen = ctx.screen_rect();

    // Handle Escape / mouse right-click back gesture cleanly
    if app.settings_open
        && (ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || ctx.input(|i| i.pointer.secondary_clicked()))
    {
        if app.settings_subpage.is_some() && !app.settings_direct_subpage {
            app.settings_subpage = None;
        } else {
            app.close_settings();
        }
    }

    // Native Android Activity open/close curve (smooth ease-out cubic: subtle rise + fade)
    let ease = 1.0 - (1.0 - anim.clamp(0.0, 1.0)).powi(3);
    let y_offset = (1.0 - ease) * 42.0;
    let alpha = (ease * 255.0).round() as u8;

    let bg = if p.is_dark {
        Color32::from_rgba_unmultiplied(0x11, 0x13, 0x18, alpha)
    } else {
        Color32::from_rgba_unmultiplied(0xF3, 0xF3, 0xFA, alpha)
    };

    let area_rect = Rect::from_min_size(
        Pos2::new(screen.left(), screen.top() + y_offset),
        screen.size(),
    );

    let mut changed = false;

    egui::Area::new(egui::Id::new("android_fullscreen_settings_v8"))
        .order(Order::Foreground)
        .fixed_pos(area_rect.min)
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            Frame::new()
                .fill(bg)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_min_size(screen.size());
                    ui.set_max_size(screen.size());
                    ui.multiply_opacity(ease);

                    let sub_ease = 1.0 - (1.0 - app.settings_subpage_anim.clamp(0.0, 1.0)).powi(3);

                    if let Some(sub_idx) = app.settings_subpage {
                        let slide_x = ((1.0 - sub_ease) * (screen.width() * 0.24)).max(0.0);
                        let sub_rect = Rect::from_min_max(
                            Pos2::new(area_rect.left() + slide_x, area_rect.top() + 4.0),
                            Pos2::new(area_rect.right(), (area_rect.bottom() - 8.0).max(area_rect.top() + 120.0)),
                        );
                        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(sub_rect), |ui| {
                            ui.set_min_size(sub_rect.size());
                            ui.set_max_size(sub_rect.size());
                            changed |= render_android_subpage(app, ui, p, sub_idx, sub_rect.height());
                        });
                    } else {
                        changed |= render_android_root_page(app, ui, p, screen.height());
                    }
                });
        });

    if changed {
        app.save_config();
    }
    let _ = lang;
}

/// M3 Expressive Grouped Tonal Cards Settings Root Screen (`设置方案二`).
fn render_android_root_page(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    viewport_h: f32,
) -> bool {
    let lang = app.config.language;
    let changed = false;

    Frame::new()
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 10,
            bottom: 30,
        })
        .show(ui, |ui| {
            // Single-row M3 Expressive Top App Bar: [←] [投屏设置]
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (back_r, back_resp) =
                    ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                if back_resp.hovered() {
                    ui.painter()
                        .circle_filled(back_r.center(), 20.0, p.surface_hover);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(back_r.center(), Vec2::splat(20.0)),
                    Icon::ArrowBack,
                    p.text_primary,
                );
                if back_resp.clicked() {
                    app.close_settings();
                }

                ui.label(
                    RichText::new(t(lang, "投屏设置", "Desk Settings"))
                        .size(22.0)
                        .strong()
                        .color(p.text_primary),
                );
            });

            ui.add_space(10.0);

            // Pure white pill Search Bar (`搜索投屏设置...`)
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(
                        p.border_strong.r(),
                        p.border_strong.g(),
                        p.border_strong.b(),
                        55,
                    ),
                ))
                .corner_radius(CornerRadius::same(22))
                .shadow(p.card_shadow)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (ic_r, _) =
                            ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
                        draw_icon(ui.painter(), ic_r, Icon::Search, p.text_secondary);
                        ui.add_space(8.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut app.settings_search)
                                .frame(false)
                                .desired_width((ui.available_width() - 28.0).max(120.0))
                                .hint_text(t(lang, "搜索投屏设置...", "Search desk settings...")),
                        );
                        if !app.settings_search.is_empty() {
                            let (clr_r, clr_resp) =
                                ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                            draw_icon(ui.painter(), clr_r, Icon::Close, p.text_muted);
                            if clr_resp.clicked() {
                                app.settings_search.clear();
                            }
                        }
                    });
                });

            ui.add_space(14.0);

            // Live dynamic summaries for each category
            let vd_sub = format!(
                "{}×{} · {} DPI · {}",
                app.config.virtual_display.default_width,
                app.config.virtual_display.default_height,
                app.config.virtual_display.default_dpi,
                t(lang, "独立应用窗口", "Independent app windows")
            );
            let video_sub = format!(
                "{} · {} Mbps · {}",
                if app.config.mirror.max_fps == 0 {
                    format!("{} Hz", app.monitor_max_fps)
                } else {
                    format!("{} FPS", app.config.mirror.max_fps)
                },
                app.config.mirror.video_bit_rate_mbps,
                app.config.mirror.video_codec.to_uppercase()
            );
            let audio_sub = if app.config.mirror.enable_audio {
                t(lang, "音频转发已开启、防休眠与窗口置顶", "Audio on, anti-sleep & window controls")
            } else {
                t(lang, "音频已静音、防休眠与窗口置顶", "Audio muted, anti-sleep & window controls")
            };
            let cam_sub = format!(
                "{} · {} · {} FPS",
                app.config.camera.facing_label_i18n(lang),
                if app.config.camera.size.is_empty() {
                    t(lang, "最高画质", "Max")
                } else {
                    app.config.camera.size.as_str()
                },
                app.config.camera.fps
            );

            // Restrained Android 17 Material 3 tonal icon badges (avoids clashing high-saturation colors)
            let tonal = |light_bg: Color32, light_fg: Color32, dark_bg: Color32, dark_fg: Color32| -> (Color32, Color32) {
                if p.is_dark { (dark_bg, dark_fg) } else { (light_bg, light_fg) }
            };
            let (c0_bg, c0_fg) = tonal(Color32::from_rgb(0xD3, 0xE3, 0xFD), Color32::from_rgb(0x08, 0x42, 0xA0), Color32::from_rgb(0x1E, 0x3A, 0x68), Color32::from_rgb(0xA8, 0xC7, 0xFA));
            let (c1_bg, c1_fg) = tonal(Color32::from_rgb(0xE3, 0xE1, 0xF9), Color32::from_rgb(0x3F, 0x3A, 0x8A), Color32::from_rgb(0x2D, 0x2B, 0x52), Color32::from_rgb(0xC5, 0xC0, 0xFF));
            let (c2_bg, c2_fg) = tonal(Color32::from_rgb(0xD4, 0xEF, 0xEA), Color32::from_rgb(0x11, 0x5E, 0x59), Color32::from_rgb(0x18, 0x3B, 0x38), Color32::from_rgb(0x88, 0xD4, 0xC8));
            let (c3_bg, c3_fg) = tonal(Color32::from_rgb(0xFB, 0xE8, 0xD3), Color32::from_rgb(0x8C, 0x4A, 0x08), Color32::from_rgb(0x47, 0x2F, 0x16), Color32::from_rgb(0xF6, 0xC3, 0x8E));
            let (c4_bg, c4_fg) = tonal(Color32::from_rgb(0xEC, 0xE3, 0xFC), Color32::from_rgb(0x5B, 0x35, 0x9C), Color32::from_rgb(0x36, 0x26, 0x56), Color32::from_rgb(0xD3, 0xB8, 0xFF));
            let (c5_bg, c5_fg) = tonal(Color32::from_rgb(0xE4, 0xEA, 0xF4), Color32::from_rgb(0x44, 0x47, 0x4F), Color32::from_rgb(0x2B, 0x30, 0x3B), Color32::from_rgb(0xC4, 0xC7, 0xD0));

            let categories: [(usize, usize, Color32, Color32, Icon, &str, String, &str); 6] = [
                (
                    0,
                    0,
                    c0_bg,
                    c0_fg,
                    Icon::AndroidGear,
                    t(lang, "常规与连接", "General & Connection"),
                    t(lang, "主题外观、语言、无线 ADB 与通知转发", "Theme, language, Wi-Fi ADB & notifications").to_string(),
                    "general language theme tray wifi notification 常规 语言 主题 托盘 无线 通知",
                ),
                (
                    0,
                    1,
                    c1_bg,
                    c1_fg,
                    Icon::AndroidCast,
                    t(lang, "虚拟显示器", "Virtual Display"),
                    vd_sub,
                    "virtual display resolution dpi flex letterbox override 虚拟 分辨率 缩放 专属",
                ),
                (
                    1,
                    2,
                    c2_bg,
                    c2_fg,
                    Icon::AndroidTune,
                    t(lang, "画质与帧率", "Video & Frame Rate"),
                    video_sub,
                    "video bitrate fps codec h264 h265 av1 画质 码率 帧率 编码",
                ),
                (
                    1,
                    3,
                    c3_bg,
                    c3_fg,
                    Icon::AndroidVolume,
                    t(lang, "声音与控制", "Sound & Controls"),
                    audio_sub.to_string(),
                    "audio sound top fps sleep 音频 声音 置顶 休眠 帧率",
                ),
                (
                    1,
                    4,
                    c4_bg,
                    c4_fg,
                    Icon::Camera,
                    t(lang, "摄像头投屏", "Camera Streaming"),
                    cam_sub,
                    "camera front back mic 摄像头 镜头 麦克风",
                ),
                (
                    2,
                    5,
                    c5_bg,
                    c5_fg,
                    Icon::AndroidInfo,
                    t(lang, "实时日志与关于", "Logs & About"),
                    format!(
                        "{} · v0.1.0",
                        t(lang, "运行日志、环境与缓存", "Runtime logs, paths & cache")
                    ),
                    "log adb scrcpy about version cache reset 日志 关于 版本 缓存 重置",
                ),
            ];

            let q = app.settings_search.trim().to_ascii_lowercase();
            let scroll_max_h = (viewport_h - 154.0).max(240.0);

            egui::ScrollArea::vertical()
                .id_salt("android_settings_root_scroll_v9")
                .max_height(scroll_max_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    let mut matched_any = false;

                    for group_id in 0..=2usize {
                        let group_items: Vec<_> = categories
                            .iter()
                            .filter(|(gid, _, _, _, _, title, subtitle, keywords)| {
                                *gid == group_id
                                    && (q.is_empty()
                                        || title.to_ascii_lowercase().contains(&q)
                                        || subtitle.to_ascii_lowercase().contains(&q)
                                        || keywords.contains(&q))
                            })
                            .collect();

                        if group_items.is_empty() {
                            continue;
                        }
                        matched_any = true;

                        Frame::new()
                            .fill(p.surface)
                            .corner_radius(CornerRadius::same(24))
                            .inner_margin(Margin::symmetric(0, 4))
                            .show(ui, |ui| {
                                let card_w = ui.available_width();
                                ui.set_width(card_w);
                                for (i, (_, idx, c_bg, c_fg, icon, title, subtitle, _)) in
                                    group_items.iter().enumerate()
                                {
                                    if i > 0 {
                                        let (sep_r, _) = ui.allocate_exact_size(
                                            Vec2::new(card_w, 1.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().line_segment(
                                            [
                                                Pos2::new(sep_r.left() + 68.0, sep_r.center().y),
                                                Pos2::new(sep_r.right() - 16.0, sep_r.center().y),
                                            ],
                                            Stroke::new(1.0_f32, p.surface_elevated),
                                        );
                                    }
                                    if render_android_category_row(
                                        ui, p, *c_bg, *c_fg, *icon, title, subtitle,
                                    ) {
                                        app.settings_subpage = Some(*idx);
                                        app.settings_subpage_anim = 0.0;
                                    }
                                }
                            });

                        ui.add_space(12.0);
                    }

                    if !matched_any {
                        ui.add_space(28.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(t(lang, "未找到匹配的设置项", "No matching settings"))
                                    .size(super::theme::type_scale::BODY)
                                    .color(p.text_muted),
                            );
                        });
                    }
                });
        });

    changed
}

fn render_android_category_row(
    ui: &mut Ui,
    p: &Palette,
    circle_bg: Color32,
    icon_fg: Color32,
    icon: Icon,
    title: &str,
    subtitle: &str,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 68.0), Sense::click());

    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(18), p.surface_subtle);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Android 17 M3 Expressive circular icon badge (40px diameter)
    let icon_center = Pos2::new(rect.left() + 34.0, rect.center().y);
    ui.painter().circle_filled(icon_center, 20.0, circle_bg);
    draw_icon(
        ui.painter(),
        Rect::from_center_size(icon_center, Vec2::splat(19.0)),
        icon,
        icon_fg,
    );

    // Title + muted subtitle + subtle trailing chevron
    let text_x = rect.left() + 68.0;
    ui.painter().text(
        Pos2::new(text_x, rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(super::theme::type_scale::TITLE_MD),
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(text_x, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(super::theme::type_scale::LABEL),
        p.text_secondary,
    );
    draw_icon(
        ui.painter(),
        Rect::from_center_size(Pos2::new(rect.right() - 22.0, rect.center().y), Vec2::splat(14.0)),
        Icon::ChevronRight,
        p.text_muted,
    );

    resp.clicked()
}

#[allow(dead_code)]
fn render_compact_quick_toggle(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    value: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.5).color(p.text_primary));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            changed |= studio_toggle(ui, p, value).changed();
        });
    });
    ui.add_space(6.0);
    changed
}

/// Native Android 17 Subpage with `←` Top App Bar and grouped Material 3 Expressive cards.
fn render_android_subpage(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    sub_idx: usize,
    viewport_h: f32,
) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    let title = match sub_idx {
        0 => t(lang, "常规与连接", "General & Connection"),
        1 => t(lang, "虚拟显示器", "Virtual Display"),
        2 => t(lang, "画质与帧率", "Video & Frame Rate"),
        3 => t(lang, "声音与控制", "Sound & Controls"),
        4 => t(lang, "摄像头投屏", "Camera Streaming"),
        _ => t(lang, "实时日志与关于", "Logs & About"),
    };

    Frame::new()
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 10,
            bottom: 8,
        })
        .show(ui, |ui| {
            // Unified Top App Bar (`←` + Title, matching root page)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (back_r, back_resp) =
                    ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                if back_resp.hovered() {
                    ui.painter()
                        .circle_filled(back_r.center(), 20.0, p.surface_hover);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(back_r.center(), Vec2::splat(20.0)),
                    Icon::ArrowBack,
                    p.text_primary,
                );
                if back_resp.clicked() {
                    if app.settings_direct_subpage {
                        app.close_settings();
                    } else {
                        app.settings_subpage = None;
                    }
                }
                ui.label(
                    RichText::new(title)
                        .size(super::theme::type_scale::DISPLAY)
                        .strong()
                        .color(p.text_primary),
                );
            });

            ui.add_space(10.0);
            let scroll_max_h = (ui.available_height() - 10.0).max(200.0);

            egui::ScrollArea::vertical()
                .id_salt(("android_settings_sub_scroll_v8", sub_idx))
                .max_height(scroll_max_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match sub_idx {
                        0 => changed |= render_general_section(app, ui, p),
                        1 => changed |= render_vd_section(app, ui, p),
                        2 => changed |= render_video_section(app, ui, p),
                        3 => changed |= render_audio_controls_section(app, ui, p),
                        4 => changed |= render_camera_section(app, ui, p),
                        _ => {
                            changed |= render_logs_env_section(app, ui, p);
                            render_about_section(app, ui, p);
                        }
                    }
                    ui.add_space(24.0);
                });
        });

    let _ = viewport_h;
    changed
}

fn section_title(ui: &mut Ui, p: &Palette, title: &str) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(
            RichText::new(title)
                .size(super::theme::type_scale::LABEL)
                .strong()
                .color(p.accent),
        );
    });
    ui.add_space(6.0);
}

fn settings_card(ui: &mut Ui, p: &Palette, add_contents: impl FnOnce(&mut SettingsCard<'_>)) {
    Frame::new()
        .fill(p.surface)
        .corner_radius(CornerRadius::same(24))
        .inner_margin(Margin::symmetric(16, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(180.0));
            let mut card = SettingsCard {
                ui,
                p,
                first: true,
            };
            add_contents(&mut card);
        });
}

struct SettingsCard<'a> {
    ui: &'a mut Ui,
    p: &'a Palette,
    first: bool,
}

impl<'a> SettingsCard<'a> {
    fn divider_if_needed(&mut self) {
        if !self.first {
            let (r, _) = self
                .ui
                .allocate_exact_size(Vec2::new(self.ui.available_width(), 1.0), Sense::hover());
            self.ui.painter().line_segment(
                [Pos2::new(r.left(), r.center().y), Pos2::new(r.right(), r.center().y)],
                Stroke::new(1.0_f32, self.p.surface_elevated),
            );
        }
        self.first = false;
    }

    fn row(
        &mut self,
        title: &str,
        subtitle: Option<&str>,
        control: impl FnOnce(&mut Ui),
    ) {
        self.divider_if_needed();
        self.ui.add_space(8.0);
        let avail = self.ui.available_width();
        self.ui.horizontal(|ui| {
            ui.set_min_height(if subtitle.is_some() { 42.0 } else { 32.0 });
            ui.vertical(|ui| {
                ui.set_max_width((avail - 110.0).max(150.0));
                ui.label(
                    RichText::new(title)
                        .size(super::theme::type_scale::BODY)
                        .color(self.p.text_primary),
                );
                if let Some(sub) = subtitle {
                    ui.label(
                        RichText::new(sub)
                            .size(super::theme::type_scale::LABEL)
                            .color(self.p.text_muted),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                control(ui);
            });
        });
        self.ui.add_space(8.0);
    }

    fn block(&mut self, add_contents: impl FnOnce(&mut Ui)) {
        self.divider_if_needed();
        self.ui.add_space(8.0);
        add_contents(self.ui);
        self.ui.add_space(8.0);
    }
}

fn render_general_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "界面与语言", "Appearance & Language"));
    settings_card(ui, p, |card| {
        card.row(t(lang, "界面语言", "Language"), None, |ui| {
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
        let mut is_dark = app.config.theme == ThemeMode::Dark;
        let theme_sub = if is_dark {
            t(lang, "深色模式已开启", "Dark theme enabled")
        } else {
            t(lang, "浅色模式已开启", "Light theme enabled")
        };
        card.row(t(lang, "深色主题", "Dark theme"), Some(theme_sub), |ui| {
            if studio_toggle(ui, p, &mut is_dark).changed() {
                app.config.theme = if is_dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
                changed = true;
            }
        });
    });

    section_title(ui, p, t(lang, "窗口与连接行为", "Window & Connection"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "点击关闭按钮时", "Close button behavior"),
            Some(t(
                lang,
                "最小化到托盘后支持右键菜单与左键直连",
                "Minimize to Windows system tray",
            )),
            |ui| {
                egui::ComboBox::from_id_salt("set_close_cb")
                    .selected_text(match app.config.close_action {
                        CloseAction::Ask => t(lang, "每次询问", "Ask"),
                        CloseAction::MinimizeToTray => t(lang, "最小化到托盘", "Tray"),
                        CloseAction::Quit => t(lang, "直接退出", "Quit"),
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
        card.row(
            t(lang, "有线接入自动转无线", "Auto-enable Wi-Fi on USB"),
            Some(t(
                lang,
                "插上数据线自动执行 tcpip:5555 并连接无线",
                "Automatically enable tcpip:5555 over Wi-Fi",
            )),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.auto_wifi_on_usb).changed();
            },
        );
        card.row(
            t(lang, "转发手机通知到桌面", "Forward phone notifications"),
            Some(t(
                lang,
                "点击 Windows 通知直接以虚拟屏打开对应应用",
                "Click toast to launch app in Virtual Display",
            )),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.notifications_enabled).changed();
            },
        );
        card.row(
            t(lang, "背景实时截屏预览 (10s)", "Live background preview (10s)"),
            Some(t(
                lang,
                "手机黑屏时自动保留上一帧",
                "Preserves previous frame when screen is off",
            )),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.live_preview_enabled).changed();
            },
        );
    });

    changed
}

fn render_video_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "画质与帧率", "Video & Frame Rate"));
    settings_card(ui, p, |card| {
        card.block(|ui| {
            changed |= studio_slider(
                ui,
                p,
                t(lang, "视频码率", "Video Bitrate"),
                &mut app.config.mirror.video_bit_rate_mbps,
                2..=40,
                "Mbps",
            )
            .changed();
        });
        let hz_sub = if lang.is_en() {
            format!("Monitor refresh rate: {} Hz", app.monitor_max_fps)
        } else {
            format!("当前显示器刷新率：{} Hz", app.monitor_max_fps)
        };
        card.row(
            t(lang, "最大帧率 (0 = 跟随显示器)", "Max FPS (0 = Monitor)"),
            Some(&hz_sub),
            |ui| {
                egui::ComboBox::from_id_salt("set_fps_cb")
                    .selected_text(if app.config.mirror.max_fps == 0 {
                        format!("{} ({} Hz)", t(lang, "不限", "Max"), app.monitor_max_fps)
                    } else {
                        format!("{} FPS", app.config.mirror.max_fps)
                    })
                    .show_ui(ui, |ui| {
                        for val in [0u32, 60, 90, 120, 144, 165, 240] {
                            let lbl = if val == 0 {
                                format!("{} ({} Hz)", t(lang, "不限", "Max"), app.monitor_max_fps)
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
        card.row(t(lang, "视频编码格式", "Video Codec"), None, |ui| {
            egui::ComboBox::from_id_salt("set_vcodec_cb")
                .selected_text(app.config.mirror.video_codec.to_uppercase())
                .show_ui(ui, |ui| {
                    for c in ["h264", "h265", "av1"] {
                        changed |= ui
                            .selectable_value(
                                &mut app.config.mirror.video_codec,
                                c.to_string(),
                                c.to_uppercase(),
                            )
                            .changed();
                    }
                });
        });
    });

    changed
}

fn render_audio_controls_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "音频与控制", "Audio & Controls"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "启用音频传输", "Enable Audio"),
            Some(t(
                lang,
                "多开虚拟屏时自动仅主窗发声，防止重音",
                "Auto-mutes secondary windows to prevent echo",
            )),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.enable_audio).changed();
            },
        );
        card.row(
            t(lang, "投屏时禁止电脑休眠", "Prevent PC sleep"),
            None,
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.prevent_pc_sleep).changed();
            },
        );
        card.row(t(lang, "窗口置顶", "Always on top"), None, |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.mirror.always_on_top).changed();
        });
        card.row(t(lang, "显示实时帧率", "Show live FPS"), None, |ui| {
            changed |=
                studio_toggle(ui, p, &mut app.config.virtual_display.show_live_fps).changed();
        });
    });

    changed
}

fn render_vd_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "默认虚拟显示器参数", "Default Virtual Display"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "跟随窗口动态缩放", "Follow window size"),
            Some(t(
                lang,
                "横竖屏始终按比例缩放（Letterbox），不拉伸画面",
                "Scales proportionally without stretching",
            )),
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.virtual_display.flex_display).changed();
            },
        );
        card.block(|ui| {
            ui.label(
                RichText::new(t(lang, "默认分辨率 (宽 × 高)", "Default Resolution (W × H)"))
                    .size(super::theme::type_scale::BODY)
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new(t(
                    lang,
                    "默认 460 × 960，支持横竖屏快速切换",
                    "Default 460 × 960; swap for landscape or portrait",
                ))
                .size(super::theme::type_scale::LABEL)
                .color(p.text_muted),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut app.config.virtual_display.default_width)
                            .range(240..=3840)
                            .speed(4),
                    )
                    .changed();
                ui.label(
                    RichText::new("×")
                        .size(super::theme::type_scale::BODY)
                        .color(p.text_muted),
                );
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut app.config.virtual_display.default_height)
                            .range(240..=3840)
                            .speed(4),
                    )
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if studio_button(
                        ui,
                        p,
                        t(lang, "互换", "Swap"),
                        None,
                        ButtonVariant::Secondary,
                        true,
                    )
                    .clicked()
                    {
                        std::mem::swap(
                            &mut app.config.virtual_display.default_width,
                            &mut app.config.virtual_display.default_height,
                        );
                        changed = true;
                    }
                });
            });
        });
        card.block(|ui| {
            changed |= studio_slider(
                ui,
                p,
                t(lang, "屏幕密度 (默认 190 DPI)", "Display Density (Default 190 DPI)"),
                &mut app.config.virtual_display.default_dpi,
                80..=640,
                "DPI",
            )
            .changed();
        });
        card.row(
            t(lang, "隐藏系统装饰栏", "Hide system decorations"),
            None,
            |ui| {
                changed |= studio_toggle(
                    ui,
                    p,
                    &mut app.config.virtual_display.no_system_decorations,
                )
                .changed();
            },
        );
    });

    section_title(ui, p, t(lang, "应用专属画面参数", "Per-App Custom Overrides"));
    let custom_count = app.config.app_overrides.len();
    let count_lbl = if lang.is_en() {
        format!("{} apps customized", custom_count)
    } else {
        format!("已为 {} 个应用配置专属参数", custom_count)
    };
    settings_card(ui, p, |card| {
        card.row(
            &count_lbl,
            Some(t(
                lang,
                "右键任意应用图标 →「自定义画面参数」可单独设置",
                "Right-click any app icon → Customize display params",
            )),
            |ui| {
                if studio_button(
                    ui,
                    p,
                    t(lang, "清除", "Clear"),
                    Some(Icon::Trash),
                    ButtonVariant::Danger,
                    custom_count > 0,
                )
                .clicked()
                {
                    app.config.app_overrides.clear();
                    changed = true;
                    app.push_toast(
                        LogLevel::Info,
                        t(lang, "已清除全部应用专属画面参数", "Cleared all per-app overrides"),
                        None,
                    );
                }
            },
        );
    });

    changed
}

fn render_camera_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "摄像头参数 (Android 12+)", "Camera Settings (Android 12+)"));
    settings_card(ui, p, |card| {
        card.row(t(lang, "摄像头镜头", "Camera Facing"), None, |ui| {
            egui::ComboBox::from_id_salt("set_cam_face_cb")
                .selected_text(app.config.camera.facing_label_i18n(lang))
                .show_ui(ui, |ui| {
                    for (val, lbl) in [
                        ("back", t(lang, "后置摄像头", "Back Camera")),
                        ("front", t(lang, "前置摄像头", "Front Camera")),
                        ("external", t(lang, "外置摄像头", "External Camera")),
                    ] {
                        changed |= ui
                            .selectable_value(&mut app.config.camera.facing, val.to_string(), lbl)
                            .changed();
                    }
                });
        });
        card.row(t(lang, "摄像头分辨率", "Resolution"), None, |ui| {
            egui::ComboBox::from_id_salt("set_cam_size_cb")
                .selected_text(if app.config.camera.size.is_empty() {
                    t(lang, "默认最高", "Max Default")
                } else {
                    &app.config.camera.size
                })
                .show_ui(ui, |ui| {
                    for s in ["", "1280x720", "1920x1080", "2560x1440", "3840x2160"] {
                        let lbl = if s.is_empty() {
                            t(lang, "默认最高", "Max Default")
                        } else {
                            s
                        };
                        changed |= ui
                            .selectable_value(&mut app.config.camera.size, s.to_string(), lbl)
                            .changed();
                    }
                });
        });
        card.row(t(lang, "摄像头帧率", "Camera FPS"), None, |ui| {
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
        card.block(|ui| {
            changed |= studio_slider(
                ui,
                p,
                t(lang, "摄像头码率", "Camera Bitrate"),
                &mut app.config.camera.bit_rate_mbps,
                2..=32,
                "Mbps",
            )
            .changed();
        });
        card.row(t(lang, "采集麦克风声音", "Capture Mic"), None, |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.camera.enable_mic).changed();
        });
    });

    changed
}

fn render_logs_env_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let changed = false;

    section_title(ui, p, t(lang, "运行环境与命令预览", "Runtime & Command"));
    settings_card(ui, p, |card| {
        let scrcpy_p = app.config.resolved_scrcpy_path();
        let scrcpy_str = format!(
            "{} ({})",
            app.scrcpy_version
                .as_deref()
                .unwrap_or(t(lang, "未检测", "Not detected")),
            if paths::is_bundled_binary(&scrcpy_p) {
                t(lang, "内置单文件运行库", "Bundled runtime")
            } else {
                t(lang, "系统/自定义", "System / Custom")
            }
        );
        let adb_str = app
            .adb_version
            .as_deref()
            .unwrap_or(t(lang, "未检测", "Not detected"))
            .to_string();

        card.row("scrcpy", Some(&scrcpy_str), |_| {});
        card.row("ADB", Some(&adb_str), |_| {});

        let preview = scrcpy::format_command_preview(
            LaunchMode::VirtualDisplay,
            &app.config.mirror,
            &app.config.virtual_display,
            &app.config.camera,
        );
        card.block(|ui| {
            Frame::new()
                .fill(p.surface_subtle)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(preview)
                            .monospace()
                            .size(super::theme::type_scale::CAPTION)
                            .color(p.text_secondary),
                    );
                });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if studio_button(
                    ui,
                    p,
                    t(lang, "刷新设备", "Refresh"),
                    Some(Icon::Refresh),
                    ButtonVariant::Secondary,
                    true,
                )
                .clicked()
                {
                    app.refresh_devices();
                }
                if studio_button(
                    ui,
                    p,
                    t(lang, "重启 ADB", "Restart ADB"),
                    None,
                    ButtonVariant::Subtle,
                    true,
                )
                .clicked()
                {
                    app.restart_adb_server();
                }
                if studio_button(
                    ui,
                    p,
                    t(lang, "清空日志", "Clear Logs"),
                    Some(Icon::Trash),
                    ButtonVariant::Subtle,
                    true,
                )
                .clicked()
                {
                    app.logs.clear();
                }
            });
        });
    });

    section_title(ui, p, t(lang, "运行日志", "Runtime Logs"));
    settings_card(ui, p, |card| {
        card.block(|ui| {
            egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for entry in app.logs.iter().rev().take(120) {
                    let col = match entry.level {
                        LogLevel::Error => {
                            if p.is_dark {
                                Color32::from_rgb(0xE2, 0x9A, 0x9D)
                            } else {
                                Color32::from_rgb(0xA6, 0x4B, 0x4B)
                            }
                        }
                        LogLevel::Warn => {
                            if p.is_dark {
                                Color32::from_rgb(0xDF, 0xB8, 0x7A)
                            } else {
                                Color32::from_rgb(0x94, 0x68, 0x24)
                            }
                        }
                        LogLevel::Success => {
                            if p.is_dark {
                                Color32::from_rgb(0x88, 0xC6, 0xA2)
                            } else {
                                Color32::from_rgb(0x2F, 0x73, 0x50)
                            }
                        }
                        LogLevel::Info => p.text_secondary,
                    };
                    ui.label(
                        RichText::new(format!(
                            "[{}] [{}] {}",
                            entry.timestamp, entry.source, entry.message
                        ))
                        .monospace()
                        .size(super::theme::type_scale::CAPTION)
                        .color(col),
                    );
                }
            });
        });
    });

    changed
}

fn render_about_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let lang = app.config.language;
    section_title(ui, p, "Scrcpy Desk v0.1.0");
    settings_card(ui, p, |card| {
        card.block(|ui| {
            ui.label(
                RichText::new(t(
                    lang,
                    "纯 Rust 原生打造的极简 Android 投屏、虚拟显示器、摄像头与文件管理桌面工具。单文件运行、无 WebView2、无 AI、无付费项。",
                    "Pure Rust native Windows GUI for scrcpy — Mirroring, Virtual Display, Camera & File Manager. Single-EXE, zero WebView2.",
                ))
                .size(super::theme::type_scale::LABEL)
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
        });
    });

    section_title(ui, p, t(lang, "重置与缓存", "Cache & Reset"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "清理图标与缩略图缓存", "Clear icon & thumb caches"),
            None,
            |ui| {
                if studio_button(
                    ui,
                    p,
                    t(lang, "清理", "Clear"),
                    Some(Icon::Trash),
                    ButtonVariant::Subtle,
                    true,
                )
                .clicked()
                {
                    app.clear_local_caches();
                }
            },
        );
        card.row(
            t(lang, "恢复全部默认设置", "Reset all settings"),
            None,
            |ui| {
                if studio_button(
                    ui,
                    p,
                    t(lang, "恢复默认", "Reset"),
                    None,
                    ButtonVariant::Danger,
                    true,
                )
                .clicked()
                {
                    let keep_lang = app.config.language;
                    let keep_theme = app.config.theme;
                    app.config = crate::config::AppConfig::default();
                    app.config.language = keep_lang;
                    app.config.theme = keep_theme;
                    app.save_config();
                    app.push_toast(
                        LogLevel::Success,
                        t(lang, "已恢复全部默认设置", "All settings reset to defaults"),
                        None,
                    );
                }
            },
        );
    });
}
