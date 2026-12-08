use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};
use eframe::emath::TSTransform;

use crate::app::{cubic_bezier_spring, LogLevel, ScrcpyDeskApp, GITHUB_REPO_URL};
use crate::config::{CloseAction, LaunchMode, ThemeMode};
use crate::i18n::{t, Language};
use crate::paths;
use crate::scrcpy;
use crate::system;
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::Palette;
use crate::ui::widgets::{
    studio_button, studio_slider, studio_slider_stepped, studio_toggle, ButtonVariant,
};

/// Evaluates a staggered entrance progress (0.0 -> 1.0) using `cubic-bezier(0.22, 1, 0.36, 1)`
/// with 30ms step per item (max cumulative delay 150ms).
fn eval_stagger(started: std::time::Instant, index: usize) -> f32 {
    let delay = ((index as f32) * 0.030).min(0.150);
    let elapsed = (started.elapsed().as_secs_f32() - delay).max(0.0);
    cubic_bezier_spring((elapsed / 0.24).clamp(0.0, 1.0))
}

/// Full-window native iOS/Android 15+ `投屏设置` (Desk Settings):
/// - GPU-composited Push/Pop layer transitions (`TSTransform` + opacity only, 120Hz/240Hz smooth)
/// - Push: Subpage slides `translateX(24px -> 0)` + `opacity(0 -> 1)`, Root recedes `translateX(-12px) scale(0.98)` + `opacity(1 -> 0.85)`
/// - Pop: Exact symmetrical spring-damped rebound (`cubic-bezier(0.22, 1, 0.36, 1)`, 280ms)
pub fn render_fullscreen_settings(app: &mut ScrcpyDeskApp, ctx: &egui::Context, p: &Palette) {
    let anim = app.settings_anim.clamp(0.0, 1.0);
    if !app.settings_open && anim <= 0.001 {
        app.settings_subpage = None;
        app.settings_last_subpage = None;
        app.settings_direct_subpage = false;
        app.settings_subpage_linear = 0.0;
        app.settings_subpage_anim = 0.0;
        return;
    }

    let screen = ctx.screen_rect();

    // Handle Escape (clear search first, then pop subpage, then close) & mouse right-click back
    if app.settings_open {
        let popup_open = ctx.memory(|m| m.any_popup_open());
        let typing = ctx.wants_keyboard_input();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !popup_open {
            if app.settings_subpage.is_none() && !app.settings_search.is_empty() {
                app.settings_search.clear();
            } else if app.settings_subpage.is_some() && !app.settings_direct_subpage {
                app.settings_subpage = None;
            } else {
                app.close_settings();
            }
        } else if !popup_open && !typing && ctx.input(|i| i.pointer.secondary_clicked()) {
            if app.settings_subpage.is_some() && !app.settings_direct_subpage {
                app.settings_subpage = None;
            } else {
                app.close_settings();
            }
        }
    }

    let sub_t = app.settings_subpage_anim.clamp(0.0, 1.0);
    let active_sub = app.settings_subpage.or(app.settings_last_subpage);
    let mut changed = false;

    // 0. Base canvas backdrop layer (prevents main deck bleed while root scales to 0.98)
    egui::Area::new(egui::Id::new("settings_backdrop_v9"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            let (_, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
            let bg = Color32::from_rgba_unmultiplied(
                p.canvas.r(),
                p.canvas.g(),
                p.canvas.b(),
                (anim * 255.0).round() as u8,
            );
            ui.painter().rect_filled(screen, CornerRadius::ZERO, bg);
        });

    // 1. Root Page GPU-Composited Layer (`translateX(0 -> -12px) scale(1 -> 0.98)`, `opacity: 1 -> 0.85`)
    if active_sub.is_none() || (!app.settings_direct_subpage && sub_t < 0.998) {
        let root_scale = (0.988 + 0.012 * anim) * (1.0 - 0.02 * sub_t);
        let root_dx = -12.0 * sub_t;
        let root_dy = (1.0 - anim) * 14.0;
        let root_opacity = (anim * (1.0 - 0.15 * sub_t)).clamp(0.0, 1.0);
        let c = screen.center().to_vec2();
        let root_tf = if (root_scale - 1.0).abs() < 0.0002
            && root_dx.abs() < 0.05
            && root_dy.abs() < 0.05
        {
            TSTransform::IDENTITY
        } else {
            TSTransform::new(c * (1.0 - root_scale) + Vec2::new(root_dx, root_dy), root_scale)
        };

        let root_area = egui::Area::new(egui::Id::new("settings_root_layer_v9"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                Frame::new()
                    .fill(p.canvas)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_min_size(screen.size());
                        ui.set_max_size(screen.size());
                        ui.multiply_opacity(root_opacity);
                        if app.settings_subpage.is_none() {
                            changed |= render_android_root_page(app, ui, p, screen.height());
                        } else {
                            ui.add_enabled_ui(false, |ui| {
                                let _ = render_android_root_page(app, ui, p, screen.height());
                            });
                        }
                    });
                // Subtle depth-dimming veil while subpage glides above
                if sub_t > 0.005 {
                    let dim_a = if p.is_dark {
                        (sub_t * 52.0).round() as u8
                    } else {
                        (sub_t * 24.0).round() as u8
                    };
                    ui.painter().rect_filled(
                        screen,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(15, 23, 42, dim_a),
                    );
                }
            });
        ctx.set_transform_layer(root_area.response.layer_id, root_tf);
    }

    // 2. Subpage GPU-Composited Layer (`translateX(24px -> 0)`, `opacity: 0 -> 1`)
    if let Some(sub_idx) = active_sub {
        if sub_t > 0.002 || app.settings_direct_subpage {
            let eff_t = if app.settings_direct_subpage { 1.0 } else { sub_t };
            let sub_dx = (1.0 - eff_t) * 24.0;
            let sub_dy = (1.0 - anim) * 14.0;
            let sub_opacity = (anim * eff_t).clamp(0.0, 1.0);
            let sub_tf = if sub_dx.abs() < 0.05 && sub_dy.abs() < 0.05 {
                TSTransform::IDENTITY
            } else {
                TSTransform::new(Vec2::new(sub_dx, sub_dy), 1.0)
            };

            let sub_area = egui::Area::new(egui::Id::new("settings_subpage_layer_v9"))
                .order(Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    ui.set_clip_rect(screen);
                    // Reset per-frame stagger card counter for subpage cards
                    let started = app.settings_subpage_entered_at;
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(egui::Id::new("settings_sub_stagger_idx"), 0usize);
                        d.insert_temp(egui::Id::new("settings_sub_stagger_at"), started);
                    });
                    Frame::new()
                        .fill(p.canvas)
                        .stroke(Stroke::NONE)
                        .inner_margin(Margin::ZERO)
                        .show(ui, |ui| {
                            ui.set_min_size(screen.size());
                            ui.set_max_size(screen.size());
                            ui.multiply_opacity(sub_opacity);
                            changed |= render_android_subpage(app, ui, p, sub_idx, screen.height());
                        });
                    // Subtle left-edge depth divider during active Push/Pop glide
                    if eff_t > 0.01 && eff_t < 0.99 {
                        let edge_a = ((1.0 - (eff_t - 0.5).abs() * 2.0) * 26.0).max(0.0) as u8;
                        ui.painter().line_segment(
                            [screen.left_top(), screen.left_bottom()],
                            Stroke::new(
                                1.5_f32,
                                Color32::from_rgba_unmultiplied(15, 23, 42, edge_a),
                            ),
                        );
                    }
                });
            ctx.set_transform_layer(sub_area.response.layer_id, sub_tf);
        }
    }

    if changed {
        app.save_config();
    }
}

/// Native Android Settings Root Screen matching 图四 (no back arrow on first page, large 56dp pill search bar, Expressive segmented cards).
fn render_android_root_page(
    app: &mut ScrcpyDeskApp,
    ui: &mut Ui,
    p: &Palette,
    viewport_h: f32,
) -> bool {
    let lang = app.config.language;
    let changed = false;
    let mut go_home = false;
    let mut go_lock = false;

    Frame::new()
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 12,
            bottom: 18,
        })
        .show(ui, |ui| {
            // iOS 26 Top Bar: `< 主屏` + Large Title `设置`
            ui.horizontal(|ui| {
                let (br, bresp) = ui.allocate_exact_size(Vec2::new(66.0, 28.0), Sense::click());
                if bresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(Pos2::new(br.left() + 8.0, br.center().y), Vec2::splat(15.0)),
                    Icon::Back,
                    p.accent,
                );
                ui.painter().text(
                    Pos2::new(br.left() + 22.0, br.center().y),
                    Align2::LEFT_CENTER,
                    t(lang, "主屏", "Home"),
                    FontId::proportional(14.5),
                    p.accent,
                );
                if bresp.clicked() {
                    go_home = true;
                }
            });
            ui.add_space(2.0);
            ui.label(
                RichText::new(t(lang, "设置", "Settings"))
                    .size(28.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(10.0);

            // Compact iOS 26 Search Box
            Frame::new()
                .fill(p.input_bg)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_min_height(20.0);
                    ui.horizontal(|ui| {
                        let (ic_r, _) =
                            ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        draw_icon(ui.painter(), ic_r, Icon::Search, p.text_muted);
                        ui.add_space(6.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut app.settings_search)
                                .frame(false)
                                .font(FontId::proportional(14.0))
                                .desired_width((ui.available_width() - 24.0).max(120.0))
                                .hint_text(
                                    RichText::new(t(lang, "搜索设置", "Search"))
                                        .size(14.0)
                                        .color(p.text_muted),
                                ),
                        );
                        if !app.settings_search.is_empty() {
                            let (clr_r, clr_resp) =
                                ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                            draw_icon(ui.painter(), clr_r, Icon::Close, p.text_muted);
                            if clr_resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if clr_resp.clicked() {
                                app.settings_search.clear();
                            }
                        }
                    });
                });

            ui.add_space(12.0);

            // Live dynamic summaries for each category
            let vd_sub = format!(
                "{}×{} · {} DPI",
                app.config.virtual_display.default_width,
                app.config.virtual_display.default_height,
                app.config.virtual_display.default_dpi,
            );
            let buf_tag = if app.config.mirror.network_buffer_enabled {
                let secs = app.config.mirror.network_buffer_ms.clamp(100, 1000) as f32 / 1000.0;
                if lang.is_en() {
                    format!(" · Buffer {:.1}s", secs)
                } else {
                    format!(" · 缓冲 {:.1}s", secs)
                }
            } else {
                String::new()
            };
            let video_sub = format!(
                "{} · {} Mbps · {}{}",
                if app.config.mirror.max_fps == 0 {
                    format!("{} Hz", app.monitor_max_fps)
                } else {
                    format!("{} FPS", app.config.mirror.max_fps)
                },
                app.config.mirror.video_bit_rate_mbps,
                app.config.mirror.video_codec.to_uppercase(),
                buf_tag
            );
            let audio_sub = if app.config.mirror.enable_audio {
                format!(
                    "{} · {} Kbps",
                    app.config.mirror.audio_codec.to_uppercase(),
                    app.config.mirror.audio_bit_rate_kbps,
                )
            } else {
                t(lang, "已静音 · 键鼠与剪贴板", "Muted · Input & Clipboard").to_string()
            };
            let cam_sub = format!(
                "{} · {} · {} FPS",
                app.config.camera.facing_label_i18n(lang),
                if app.config.camera.size.is_empty() {
                    t(lang, "最高画质", "Max").to_string()
                } else {
                    app.config.camera.size.replace('x', "×")
                },
                app.config.camera.fps
            );

            // Authentic iOS 26 solid vibrant 29x29 rounded-square icon colors
            let categories: [(usize, usize, Color32, Color32, Icon, &str, String, &str); 6] = [
                (
                    0,
                    0,
                    Color32::from_rgb(0x00, 0x7A, 0xFF), // iOS Blue
                    Color32::WHITE,
                    Icon::AndroidGear,
                    t(lang, "外观、壁纸与连接", "Appearance, Wallpaper & Connection"),
                    t(lang, "深浅色、Liquid Glass 壁纸、托盘与无线", "Theme, wallpaper, tray & Wi-Fi").to_string(),
                    "general language theme wallpaper liquid glass transparency tray wifi notification top sleep fps 常规 语言 主题 壁纸 透明度 托盘 无线 通知 置顶 休眠 帧率",
                ),
                (
                    0,
                    1,
                    Color32::from_rgb(0x58, 0x56, 0xD6), // iOS Indigo
                    Color32::WHITE,
                    Icon::AndroidCast,
                    t(lang, "虚拟显示器", "Virtual Display"),
                    vd_sub,
                    "virtual display resolution dpi flex letterbox override ime icon sound 虚拟 分辨率 缩放 专属 输入法 图标 声音",
                ),
                (
                    1,
                    2,
                    Color32::from_rgb(0xFF, 0x95, 0x00), // iOS Orange
                    Color32::WHITE,
                    Icon::AndroidTune,
                    t(lang, "画质与弱网缓冲", "Video & Network Buffer"),
                    video_sub,
                    "video bitrate fps codec h264 h265 av1 max size orientation buffer delay network lag fullscreen borderless screen off 画质 码率 帧率 编码 分辨率 旋转 熄屏 全屏 延迟 缓冲 弱网 卡顿",
                ),
                (
                    1,
                    3,
                    Color32::from_rgb(0xFF, 0x2D, 0x55), // iOS Pink/Red
                    Color32::WHITE,
                    Icon::AndroidVolume,
                    t(lang, "声音与键鼠控制", "Sound & Input"),
                    audio_sub,
                    "audio sound codec bitrate source keyboard mouse uhid touch clipboard 音频 声音 键鼠 触摸 剪贴板",
                ),
                (
                    1,
                    4,
                    Color32::from_rgb(0x34, 0xC7, 0x59), // iOS Green
                    Color32::WHITE,
                    Icon::Camera,
                    t(lang, "摄像头投屏", "Camera Streaming"),
                    cam_sub,
                    "camera front back mic ratio orientation mirror 摄像头 镜头 麦克风 比例 镜像",
                ),
                (
                    2,
                    5,
                    Color32::from_rgb(0x8E, 0x8E, 0x93), // iOS Gray
                    Color32::WHITE,
                    Icon::AndroidInfo,
                    t(lang, "诊断、日志与关于", "Diagnostics, Logs & About"),
                    format!(
                        "{} · v0.2.1",
                        t(lang, "运行环境、日志与缓存", "Runtime, logs & cache")
                    ),
                    "log adb scrcpy about version cache reset 日志 关于 版本 缓存 重置",
                ),
            ];

            let group_headers = [
                t(lang, "个性化与桌面", "PERSONALIZATION & DESKTOP"),
                t(lang, "影音与外设", "MEDIA & DEVICES"),
                t(lang, "系统与诊断", "SYSTEM & DIAGNOSTICS"),
            ];

            let q = app.settings_search.trim().to_ascii_lowercase();
            let scroll_max_h = (viewport_h - 142.0).max(220.0);
            let entered_at = app.settings_entered_at;

            egui::ScrollArea::vertical()
                .id_salt("android_settings_root_scroll_v9")
                .max_height(scroll_max_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    // iOS 26 Device Profile Card (click to lock & switch/add device)
                    if q.is_empty() {
                        let dev_name = app
                            .selected_device()
                            .map(|d| app.device_display_name(d))
                            .unwrap_or_else(|| t(lang, "未连接设备", "No Device").to_string());
                        let dev_sub = app
                            .selected_device()
                            .map(|d| {
                                let conn = if d.connection == crate::adb::ConnectionKind::Wifi {
                                    "Wi-Fi"
                                } else {
                                    "USB"
                                };
                                let bat = d.battery_level.map(|b| format!(" · {b}%")).unwrap_or_default();
                                format!("{} · {}{}", conn, d.serial, bat)
                            })
                            .unwrap_or_else(|| t(lang, "点击返回锁屏添加设备", "Tap to add device").to_string());

                        let (pr, presp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 68.0),
                            Sense::click(),
                        );
                        if presp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().rect(
                            pr,
                            CornerRadius::same(16),
                            if presp.hovered() { p.surface_hover } else { p.surface },
                            Stroke::new(0.6_f32, p.border),
                            StrokeKind::Inside,
                        );
                        let av_c = Pos2::new(pr.left() + 34.0, pr.center().y);
                        ui.painter().circle_filled(av_c, 22.0, p.accent);
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(av_c, Vec2::splat(22.0)),
                            Icon::Smartphone,
                            Color32::WHITE,
                        );
                        ui.painter().text(
                            Pos2::new(pr.left() + 68.0, pr.center().y - 10.0),
                            Align2::LEFT_CENTER,
                            dev_name,
                            FontId::proportional(15.5),
                            p.text_primary,
                        );
                        ui.painter().text(
                            Pos2::new(pr.left() + 68.0, pr.center().y + 10.0),
                            Align2::LEFT_CENTER,
                            dev_sub,
                            FontId::proportional(11.5),
                            p.text_muted,
                        );
                        ui.painter().text(
                            Pos2::new(pr.right() - 28.0, pr.center().y),
                            Align2::RIGHT_CENTER,
                            t(lang, "切设备", "Switch"),
                            FontId::proportional(11.5),
                            p.accent,
                        );
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(Pos2::new(pr.right() - 16.0, pr.center().y), Vec2::splat(13.0)),
                            Icon::ChevronRight,
                            p.text_muted,
                        );
                        if presp.clicked() {
                            go_lock = true;
                        }
                        ui.add_space(14.0);
                    }

                    let mut matched_any = false;
                    let mut stagger_idx = 0usize;
                    let mut open_sub: Option<usize> = None;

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

                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(group_headers[group_id])
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                        });
                        ui.add_space(5.0);

                        // Authentic iOS 26 grouped list card (16px outer corners, hairline inset dividers)
                        let count = group_items.len();
                        for (i, (_, idx, c_bg, c_fg, icon, title, subtitle, _)) in
                            group_items.iter().enumerate()
                        {
                            let top_r = if i == 0 { 16 } else { 0 };
                            let bot_r = if i + 1 == count { 16 } else { 0 };
                            let cr = CornerRadius {
                                nw: top_r,
                                ne: top_r,
                                sw: bot_r,
                                se: bot_r,
                            };
                            let st = eval_stagger(entered_at, stagger_idx);
                            stagger_idx += 1;
                            if render_android_category_row(
                                ui, p, cr, *c_bg, *c_fg, *icon, title, subtitle, st, i + 1 < count,
                            ) {
                                open_sub = Some(*idx);
                            }
                        }

                        ui.add_space(14.0);
                    }

                    if let Some(sub_idx) = open_sub {
                        app.open_settings_subpage(sub_idx, false);
                    }

                    if !matched_any {
                        ui.add_space(36.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(t(lang, "未找到匹配的设置项", "No matching settings"))
                                    .size(14.0)
                                    .color(p.text_muted),
                            );
                        });
                    }
                });
        });

    if go_home {
        app.close_settings();
    }
    if go_lock {
        app.lock_screen();
    }

    changed
}

fn render_android_category_row(
    ui: &mut Ui,
    p: &Palette,
    cr: CornerRadius,
    badge_bg: Color32,
    icon_fg: Color32,
    icon: Icon,
    title: &str,
    subtitle: &str,
    stagger_t: f32,
    draw_divider: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 60.0), Sense::click());

    // 150ms smooth hover highlight + 120ms tactile `:active` scale(0.985) press feedback
    let hover_t = ui.ctx().animate_value_with_time(
        resp.id.with("cat_hov_v9"),
        if resp.hovered() { 1.0 } else { 0.0 },
        0.15,
    );
    let active_t = ui.ctx().animate_value_with_time(
        resp.id.with("cat_act_v9"),
        if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
        0.12,
    );

    let scale = 1.0 - 0.015 * active_t;
    let stagger_dy = (1.0 - stagger_t) * 6.0;
    let draw_rect = Rect::from_center_size(
        rect.center() + Vec2::new(0.0, stagger_dy),
        rect.size() * scale,
    );

    let opacity = (0.18 + 0.82 * stagger_t).clamp(0.0, 1.0);
    let fade = |c: Color32| {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * opacity).round() as u8)
    };

    let bg: Color32 = if hover_t > 0.01 {
        egui::lerp(egui::Rgba::from(p.surface)..=egui::Rgba::from(p.surface_hover), hover_t).into()
    } else {
        p.surface
    };

    ui.painter().rect_filled(draw_rect, cr, fade(bg));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Authentic iOS 26 29x29 vibrant solid rounded-square icon badge
    let badge_rect = Rect::from_center_size(
        Pos2::new(draw_rect.left() + 28.0 * scale, draw_rect.center().y),
        Vec2::splat(30.0 * scale),
    );
    ui.painter().rect_filled(badge_rect, CornerRadius::same(7), fade(badge_bg));
    draw_icon(
        ui.painter(),
        Rect::from_center_size(badge_rect.center(), Vec2::splat(17.0 * scale)),
        icon,
        fade(icon_fg),
    );

    let text_x = draw_rect.left() + 56.0 * scale;
    ui.painter().text(
        Pos2::new(text_x, draw_rect.center().y - 9.0 * scale),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.5),
        fade(p.text_primary),
    );
    ui.painter().text(
        Pos2::new(text_x, draw_rect.center().y + 9.5 * scale),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(11.5),
        fade(p.text_muted),
    );

    // Subtle iOS right chevron
    draw_icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(draw_rect.right() - 16.0, draw_rect.center().y),
            Vec2::splat(13.0),
        ),
        Icon::ChevronRight,
        fade(p.text_muted),
    );

    // Hairline iOS inset separator
    if draw_divider {
        ui.painter().line_segment(
            [
                Pos2::new(draw_rect.left() + 56.0, draw_rect.bottom() - 0.5),
                Pos2::new(draw_rect.right() - 12.0, draw_rect.bottom() - 0.5),
            ],
            Stroke::new(0.6_f32, fade(p.border)),
        );
    }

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

/// Native Android Subpage with 图二 circular `←` Top App Bar and grouped Material 3 cards.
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
        2 => t(lang, "画质与弱网缓冲", "Video & Buffer"),
        3 => t(lang, "声音与键鼠", "Sound & Input"),
        4 => t(lang, "摄像头投屏", "Camera Streaming"),
        _ => t(lang, "日志与关于", "Logs & About"),
    };

    Frame::new()
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 12,
            bottom: 8,
        })
        .show(ui, |ui| {
            // 图二 Top App Bar: circular tinted back button + bold title
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (back_r, back_resp) =
                    ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                let back_bg = if back_resp.hovered() {
                    p.surface_hover
                } else {
                    p.surface_subtle
                };
                ui.painter().circle_filled(back_r.center(), 20.0, back_bg);
                if back_resp.hovered() {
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
    let (idx, started) = ui.ctx().data_mut(|d| {
        let idx = d
            .get_temp::<usize>(egui::Id::new("settings_sub_stagger_idx"))
            .unwrap_or(0);
        d.insert_temp(egui::Id::new("settings_sub_stagger_idx"), idx + 1);
        let started = d
            .get_temp::<std::time::Instant>(egui::Id::new("settings_sub_stagger_at"))
            .unwrap_or_else(std::time::Instant::now);
        (idx, started)
    });
    let st = eval_stagger(started, idx);
    let card_fill = if p.is_dark {
        p.surface
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 236)
    };
    let card_stroke = if p.is_dark {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 230))
    };

    ui.scope(|ui| {
        ui.multiply_opacity((0.15 + 0.85 * st).clamp(0.0, 1.0));
        Frame::new()
            .fill(card_fill)
            .stroke(card_stroke)
            .corner_radius(CornerRadius::same(22))
            .shadow(if p.is_dark { egui::Shadow::NONE } else { p.card_shadow })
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
        let avail = self.ui.available_width();
        if let Some(sub) = subtitle {
            self.ui.add_space(7.0);
            self.ui.horizontal(|ui| {
                ui.set_min_height(42.0);
                ui.vertical(|ui| {
                    ui.set_max_width((avail - 134.0).max(140.0));
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(title)
                            .size(super::theme::type_scale::BODY)
                            .color(self.p.text_primary),
                    );
                    ui.label(
                        RichText::new(sub)
                            .size(super::theme::type_scale::LABEL)
                            .color(self.p.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    control(ui);
                });
            });
            self.ui.add_space(7.0);
        } else {
            self.ui.add_space(6.0);
            self.ui.allocate_ui_with_layout(
                Vec2::new(avail, 34.0),
                egui::Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(title)
                            .size(super::theme::type_scale::BODY)
                            .color(self.p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        control(ui);
                    });
                },
            );
            self.ui.add_space(6.0);
        }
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

    section_title(ui, p, t(lang, "外观与语言", "Appearance & Language"));
    settings_card(ui, p, |card| {
        card.row(t(lang, "界面语言", "Language"), None, |ui| {
            egui::ComboBox::from_id_salt("set_lang_cb")
                .width(126.0)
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
        card.row(
            t(lang, "降低透明度", "Reduce Transparency"),
            Some(t(lang, "提高毛玻璃卡片与程序坞不透明度以增强可读性", "Use higher-contrast opaque surfaces")),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.reduce_transparency).changed();
            },
        );
        card.block(|ui| {
            ui.label(
                RichText::new(t(lang, "Liquid Glass 锁屏与主屏壁纸", "Liquid Glass Wallpaper"))
                    .size(13.0)
                    .color(p.text_secondary),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let w_each = ((ui.available_width() - 24.0) / 4.0).max(56.0);
                for wp in crate::ui::liquid_glass::WALLPAPERS {
                    let active = app.config.wallpaper == wp.id;
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(w_each, 52.0), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(r, CornerRadius::same(12), wp.preview_mid);
                    ui.painter().rect_filled(
                        Rect::from_min_max(r.min, Pos2::new(r.right(), r.center().y)),
                        CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 },
                        wp.preview_top,
                    );
                    ui.painter().rect_stroke(
                        r,
                        CornerRadius::same(12),
                        Stroke::new(
                            if active { 2.2 } else { 0.8_f32 },
                            if active { p.accent } else { p.border },
                        ),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        if lang.is_en() { wp.name_en } else { wp.name_zh },
                        FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                    if resp.clicked() {
                        app.config.wallpaper = wp.id.to_string();
                        changed = true;
                    }
                    ui.add_space(8.0);
                }
            });
        });
    });

    section_title(ui, p, t(lang, "窗口与托盘", "Window & Tray"));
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
                    .width(126.0)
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
            t(lang, "投屏窗口置顶", "Always on top"),
            Some(t(lang, "投屏与虚拟屏窗口保持在最前方", "Keep mirror windows above others")),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.always_on_top).changed();
            },
        );
        card.row(
            t(lang, "显示实时帧率 (FPS)", "Show live FPS"),
            None,
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.virtual_display.show_live_fps).changed();
            },
        );
        card.row(
            t(lang, "投屏时禁止电脑休眠", "Prevent PC sleep"),
            None,
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.prevent_pc_sleep).changed();
            },
        );
    });

    section_title(ui, p, t(lang, "连接与通知", "Connection & Alerts"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "有线接入自动转无线", "Auto-enable Wi-Fi on USB"),
            Some(t(
                lang,
                "插上数据线自动开启 tcpip:5555 并连接无线",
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
                "点击桌面通知直接以虚拟屏打开对应应用",
                "Click toast to launch app in Virtual Display",
            )),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.notifications_enabled).changed();
            },
        );
        card.row(
            t(lang, "主屏定时截屏预览 (10s)", "Live screen preview (10s)"),
            Some(t(
                lang,
                "手机息屏时自动保留上一帧画面",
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

    section_title(ui, p, t(lang, "核心画质", "Core Video Quality"));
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
            t(lang, "最大帧率", "Max FPS"),
            Some(&hz_sub),
            |ui| {
                egui::ComboBox::from_id_salt("set_fps_cb")
                    .width(126.0)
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
        card.row(
            t(lang, "最大分辨率 (实体屏)", "Max Resolution (Mirror)"),
            Some(t(lang, "降低分辨率可减少无线高刷延迟", "Lower max size reduces wireless latency")),
            |ui| {
                egui::ComboBox::from_id_salt("set_maxsize_cb")
                    .width(126.0)
                    .selected_text(if app.config.mirror.max_size == 0 {
                        t(lang, "原始分辨率", "Native").to_string()
                    } else {
                        format!("{} px", app.config.mirror.max_size)
                    })
                    .show_ui(ui, |ui| {
                        for val in [0u32, 1920, 1600, 1280, 1024, 800] {
                            let lbl = if val == 0 {
                                t(lang, "原始分辨率", "Native").to_string()
                            } else {
                                format!("{} px", val)
                            };
                            changed |= ui
                                .selectable_value(&mut app.config.mirror.max_size, val, lbl)
                                .changed();
                        }
                    });
            },
        );
    });

    section_title(ui, p, t(lang, "弱网缓冲延迟", "Network Buffer Delay"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "开启弱网缓冲延迟", "Enable Buffer Delay"),
            Some(t(
                lang,
                "网络不稳定时增加 0.1~1.0 秒音画同步缓冲，提升观看流畅度（默认关闭）",
                "Adds 0.1–1.0s synced buffer for smoother playback on poor networks (default off)",
            )),
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.mirror.network_buffer_enabled).changed();
            },
        );
        if app.config.mirror.network_buffer_enabled {
            app.config.mirror.network_buffer_ms =
                app.config.mirror.network_buffer_ms.clamp(100, 1000);
            let secs = app.config.mirror.network_buffer_ms as f32 / 1000.0;
            let badge = format!("{:.1} s ({} ms)", secs, app.config.mirror.network_buffer_ms);
            card.block(|ui| {
                changed |= studio_slider_stepped(
                    ui,
                    p,
                    t(lang, "缓冲时长 (0.1s – 1.0s)", "Buffer Duration (0.1s – 1.0s)"),
                    &mut app.config.mirror.network_buffer_ms,
                    100..=1000,
                    100,
                    &badge,
                )
                .changed();

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for (ms, lbl) in [
                        (100u32, "0.1s"),
                        (200u32, "0.2s"),
                        (300u32, "0.3s"),
                        (500u32, "0.5s"),
                        (1000u32, "1.0s"),
                    ] {
                        let active = app.config.mirror.network_buffer_ms == ms;
                        let (cr, cresp) =
                            ui.allocate_exact_size(Vec2::new(50.0, 28.0), Sense::click());
                        let fill = if active {
                            p.accent
                        } else if cresp.hovered() {
                            p.surface_hover
                        } else {
                            p.surface_subtle
                        };
                        let stroke = Stroke::new(
                            1.0_f32,
                            if active { p.accent } else { p.border },
                        );
                        let ink = if active {
                            p.accent_btn_ink
                        } else {
                            p.text_secondary
                        };
                        ui.painter().rect(
                            cr,
                            CornerRadius::same(14),
                            fill,
                            stroke,
                            StrokeKind::Inside,
                        );
                        ui.painter().text(
                            cr.center(),
                            Align2::CENTER_CENTER,
                            lbl,
                            FontId::proportional(12.0),
                            ink,
                        );
                        if cresp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if cresp.clicked() {
                            app.config.mirror.network_buffer_ms = ms;
                            changed = true;
                        }
                    }
                });
            });
        }
    });

    section_title(ui, p, t(lang, "实体屏与窗口", "Mirror Screen & Window"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "实体投屏时关闭手机屏幕", "Turn phone screen off"),
            Some(t(lang, "仅实体主屏生效，省电防烧屏", "Mirror mode only; saves battery")),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.turn_screen_off).changed();
            },
        );
        card.row(
            t(lang, "投屏期间保持手机唤醒", "Keep phone awake"),
            None,
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.stay_awake).changed();
            },
        );
        card.row(
            t(lang, "关闭投屏时熄灭手机屏幕", "Power off screen on close"),
            None,
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.mirror.power_off_on_close).changed();
            },
        );
        card.row(
            t(lang, "无边框投屏窗口", "Borderless window"),
            None,
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.mirror.window_borderless).changed();
            },
        );
        card.row(
            t(lang, "启动时自动全屏", "Start in fullscreen"),
            None,
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.fullscreen).changed();
            },
        );
    });

    section_title(ui, p, t(lang, "编码与渲染 (高级)", "Codec & Renderer (Advanced)"));
    settings_card(ui, p, |card| {
        card.row(t(lang, "视频编码格式", "Video Codec"), None, |ui| {
            egui::ComboBox::from_id_salt("set_vcodec_cb")
                .width(126.0)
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
        card.row(t(lang, "图形渲染引擎", "Render Driver"), None, |ui| {
            egui::ComboBox::from_id_salt("set_rdrv_cb")
                .width(126.0)
                .selected_text(app.config.mirror.render_driver.to_uppercase())
                .show_ui(ui, |ui| {
                    for (val, lbl) in [
                        ("auto", t(lang, "自动", "Auto")),
                        ("direct3d12", "Direct3D 12"),
                        ("direct3d11", "Direct3D 11"),
                        ("vulkan", "Vulkan"),
                        ("opengl", "OpenGL"),
                    ] {
                        changed |= ui
                            .selectable_value(
                                &mut app.config.mirror.render_driver,
                                val.to_string(),
                                lbl,
                            )
                            .changed();
                    }
                });
        });
        card.row(t(lang, "画面方向锁定", "Orientation Lock"), None, |ui| {
            egui::ComboBox::from_id_salt("set_orient_cb")
                .width(126.0)
                .selected_text(match app.config.mirror.orientation.as_str() {
                    "0" => "0°",
                    "90" => "90°",
                    "180" => "180°",
                    "270" => "270°",
                    _ => t(lang, "自动跟随", "Auto"),
                })
                .show_ui(ui, |ui| {
                    for (val, lbl) in [
                        ("auto", t(lang, "自动跟随", "Auto")),
                        ("0", "0°"),
                        ("90", "90°"),
                        ("180", "180°"),
                        ("270", "270°"),
                    ] {
                        changed |= ui
                            .selectable_value(
                                &mut app.config.mirror.orientation,
                                val.to_string(),
                                lbl,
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

    section_title(ui, p, t(lang, "音频传输", "Audio Streaming"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "启用音频传输", "Enable Audio"),
            Some(t(
                lang,
                "多开虚拟屏自动仅主窗发声，关闭虚拟屏自动防外放漏音",
                "Auto-mutes secondary windows and prevents speaker leak on close",
            )),
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.enable_audio).changed();
            },
        );
        if app.config.mirror.enable_audio {
            card.row(t(lang, "音频来源", "Audio Source"), None, |ui| {
                egui::ComboBox::from_id_salt("set_asrc_cb")
                    .width(126.0)
                    .selected_text(match app.config.mirror.audio_source.as_str() {
                        "playback" => t(lang, "应用播放 (Playback)", "Playback"),
                        "mic" => t(lang, "手机麦克风 (Mic)", "Mic"),
                        _ => t(lang, "系统输出 (Output)", "Output"),
                    })
                    .show_ui(ui, |ui| {
                        for (val, lbl) in [
                            ("output", t(lang, "系统输出 (Output)", "Output")),
                            ("playback", t(lang, "应用播放 (Playback)", "Playback")),
                            ("mic", t(lang, "手机麦克风 (Mic)", "Mic")),
                        ] {
                            changed |= ui
                                .selectable_value(
                                    &mut app.config.mirror.audio_source,
                                    val.to_string(),
                                    lbl,
                                )
                                .changed();
                        }
                    });
            });
            card.row(t(lang, "音频编码格式", "Audio Codec"), None, |ui| {
                egui::ComboBox::from_id_salt("set_acodec_cb")
                    .width(126.0)
                    .selected_text(app.config.mirror.audio_codec.to_uppercase())
                    .show_ui(ui, |ui| {
                        for c in ["opus", "aac", "flac"] {
                            changed |= ui
                                .selectable_value(
                                    &mut app.config.mirror.audio_codec,
                                    c.to_string(),
                                    c.to_uppercase(),
                                )
                                .changed();
                        }
                    });
            });
            card.row(t(lang, "音频码率", "Audio Bitrate"), None, |ui| {
                egui::ComboBox::from_id_salt("set_abit_cb")
                    .width(126.0)
                    .selected_text(format!("{} Kbps", app.config.mirror.audio_bit_rate_kbps))
                    .show_ui(ui, |ui| {
                        for kbps in [64u32, 128, 192, 256] {
                            changed |= ui
                                .selectable_value(
                                    &mut app.config.mirror.audio_bit_rate_kbps,
                                    kbps,
                                    format!("{} Kbps", kbps),
                                )
                                .changed();
                        }
                    });
            });
            card.block(|ui| {
                changed |= studio_slider(
                    ui,
                    p,
                    t(lang, "音频缓冲延迟", "Audio Buffer"),
                    &mut app.config.mirror.audio_buffer_ms,
                    20..=200,
                    "ms",
                )
                .changed();
            });
        }
    });

    section_title(ui, p, t(lang, "键鼠与剪贴板", "Input & Clipboard"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "键盘输入模式", "Keyboard Mode"),
            Some(t(lang, "UHID 模拟物理键盘，兼容性更强", "UHID emulates physical keyboard")),
            |ui| {
                egui::ComboBox::from_id_salt("set_kbd_cb")
                    .width(126.0)
                    .selected_text(app.config.mirror.keyboard_mode.to_uppercase())
                    .show_ui(ui, |ui| {
                        for (val, lbl) in [
                            ("sdk", "SDK (默认)"),
                            ("uhid", "UHID (物理模拟)"),
                            ("aoa", "AOA (USB 配件)"),
                        ] {
                            changed |= ui
                                .selectable_value(
                                    &mut app.config.mirror.keyboard_mode,
                                    val.to_string(),
                                    lbl,
                                )
                                .changed();
                        }
                    });
            },
        );
        card.row(t(lang, "鼠标输入模式", "Mouse Mode"), None, |ui| {
            egui::ComboBox::from_id_salt("set_mouse_cb")
                .width(126.0)
                .selected_text(app.config.mirror.mouse_mode.to_uppercase())
                .show_ui(ui, |ui| {
                    for (val, lbl) in [
                        ("sdk", "SDK (默认)"),
                        ("uhid", "UHID (物理鼠标)"),
                        ("aoa", "AOA (USB 配件)"),
                    ] {
                        changed |= ui
                            .selectable_value(
                                &mut app.config.mirror.mouse_mode,
                                val.to_string(),
                                lbl,
                            )
                            .changed();
                    }
                });
        });
        card.row(
            t(lang, "禁用剪贴板自动同步", "Disable clipboard auto-sync"),
            None,
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.mirror.no_clipboard_autosync).changed();
            },
        );
        card.row(t(lang, "显示屏幕触摸点", "Show touches"), None, |ui| {
            changed |= studio_toggle(ui, p, &mut app.config.mirror.show_touches).changed();
        });
        card.row(
            t(lang, "仅观看模式 (禁用键鼠)", "Read-only (No control)"),
            None,
            |ui| {
                changed |= studio_toggle(ui, p, &mut app.config.mirror.no_control).changed();
            },
        );
    });

    changed
}

fn render_vd_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) -> bool {
    let lang = app.config.language;
    let mut changed = false;

    section_title(ui, p, t(lang, "尺寸与缩放", "Size & Scaling"));
    settings_card(ui, p, |card| {
        card.block(|ui| {
            ui.label(
                RichText::new(t(lang, "默认分辨率 (宽 × 高)", "Default Resolution (W × H)"))
                    .size(super::theme::type_scale::BODY)
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new(t(
                    lang,
                    "默认 1240 × 2400 加宽比例，支持快速预设与横竖屏互换",
                    "Default 1240 × 2400 wider portrait; presets & quick swap",
                ))
                .size(super::theme::type_scale::LABEL)
                .color(p.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for (w, h, dpi, lbl) in [
                    (1240u32, 2400u32, 420u32, t(lang, "加宽 1240×2400", "Wide 1240×2400")),
                    (1080u32, 2400u32, 420u32, t(lang, "标准 1080×2400", "Std 1080×2400")),
                    (1920u32, 1080u32, 320u32, t(lang, "横屏 1920×1080", "Land 1920×1080")),
                ] {
                    let active = app.config.virtual_display.default_width == w
                        && app.config.virtual_display.default_height == h;
                    let g = ui
                        .painter()
                        .layout_no_wrap(lbl.to_string(), FontId::proportional(11.5), p.text_primary);
                    let (cr, cresp) = ui.allocate_exact_size(
                        Vec2::new(g.size().x + 18.0, 28.0),
                        Sense::click(),
                    );
                    let fill = if active {
                        p.accent
                    } else if cresp.hovered() {
                        p.surface_hover
                    } else {
                        p.surface_subtle
                    };
                    ui.painter().rect(
                        cr,
                        CornerRadius::same(14),
                        fill,
                        Stroke::new(1.0_f32, if active { p.accent } else { p.border }),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        cr.center(),
                        Align2::CENTER_CENTER,
                        lbl,
                        FontId::proportional(11.5),
                        if active {
                            p.accent_btn_ink
                        } else {
                            p.text_secondary
                        },
                    );
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if cresp.clicked() {
                        app.config.virtual_display.default_width = w;
                        app.config.virtual_display.default_height = h;
                        app.config.virtual_display.default_dpi = dpi;
                        changed = true;
                    }
                }
            });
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
                t(lang, "屏幕密度 (默认 420 DPI)", "Display Density (Default 420 DPI)"),
                &mut app.config.virtual_display.default_dpi,
                80..=640,
                "DPI",
            )
            .changed();
        });
        card.row(
            t(lang, "跟随窗口动态缩放", "Follow window size"),
            Some(t(
                lang,
                "横竖屏始终按比例缩放，不拉伸画面",
                "Scales proportionally without stretching",
            )),
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.virtual_display.flex_display).changed();
            },
        );
    });

    section_title(ui, p, t(lang, "显示与输入行为", "Display & Behavior"));
    settings_card(ui, p, |card| {
        card.row(
            t(lang, "虚拟屏独立输入法 (IME Local)", "Local IME on virtual display"),
            Some(t(lang, "在虚拟屏窗口内直接弹出软键盘", "Show IME inside virtual display")),
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.virtual_display.ime_local).changed();
            },
        );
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
        card.row(
            t(lang, "关闭后保留虚拟屏内容", "Keep content on close"),
            Some(t(lang, "退出时不销毁虚拟屏中的运行应用", "Do not destroy VD apps on close")),
            |ui| {
                changed |= studio_toggle(
                    ui,
                    p,
                    &mut app.config.virtual_display.keep_content_on_close,
                )
                .changed();
            },
        );
        card.row(
            t(lang, "保持虚拟屏后台活跃", "Keep virtual display active"),
            None,
            |ui| {
                changed |=
                    studio_toggle(ui, p, &mut app.config.virtual_display.keep_active).changed();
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

    section_title(ui, p, t(lang, "镜头与画质 (Android 12+)", "Lens & Quality (Android 12+)"));
    settings_card(ui, p, |card| {
        card.row(t(lang, "摄像头镜头", "Camera Facing"), None, |ui| {
            egui::ComboBox::from_id_salt("set_cam_face_cb")
                .width(126.0)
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
            let cur_size = if app.config.camera.size.is_empty() {
                t(lang, "默认最高", "Max Default").to_string()
            } else {
                app.config.camera.size.replace('x', "×")
            };
            egui::ComboBox::from_id_salt("set_cam_size_cb")
                .width(126.0)
                .selected_text(cur_size)
                .show_ui(ui, |ui| {
                    for s in ["", "1280x720", "1920x1080", "2560x1440", "3840x2160"] {
                        let lbl = if s.is_empty() {
                            t(lang, "默认最高", "Max Default").to_string()
                        } else {
                            s.replace('x', "×")
                        };
                        changed |= ui
                            .selectable_value(&mut app.config.camera.size, s.to_string(), lbl)
                            .changed();
                    }
                });
        });
        card.row(t(lang, "摄像头帧率", "Camera FPS"), None, |ui| {
            egui::ComboBox::from_id_salt("set_cam_fps_cb")
                .width(126.0)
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
    });

    section_title(ui, p, t(lang, "画幅与麦克风", "Framing & Microphone"));
    settings_card(ui, p, |card| {
        card.row(t(lang, "画面宽高比", "Aspect Ratio"), None, |ui| {
            egui::ComboBox::from_id_salt("set_cam_ar_cb")
                .width(126.0)
                .selected_text(if app.config.camera.aspect_ratio.is_empty() {
                    t(lang, "默认比例", "Default")
                } else {
                    &app.config.camera.aspect_ratio
                })
                .show_ui(ui, |ui| {
                    for (val, lbl) in [
                        ("", t(lang, "默认比例", "Default")),
                        ("16:9", "16:9"),
                        ("4:3", "4:3"),
                        ("1:1", "1:1"),
                    ] {
                        changed |= ui
                            .selectable_value(
                                &mut app.config.camera.aspect_ratio,
                                val.to_string(),
                                lbl,
                            )
                            .changed();
                    }
                });
        });
        card.row(t(lang, "旋转与水平镜像", "Orientation & Mirror"), None, |ui| {
            egui::ComboBox::from_id_salt("set_cam_ori_cb")
                .width(126.0)
                .selected_text(match app.config.camera.orientation.as_str() {
                    "0" => "0°",
                    "90" => "90°",
                    "180" => "180°",
                    "270" => "270°",
                    "flip0" => t(lang, "水平镜像", "Horizontal Flip"),
                    _ => t(lang, "自动", "Auto"),
                })
                .show_ui(ui, |ui| {
                    for (val, lbl) in [
                        ("auto", t(lang, "自动", "Auto")),
                        ("0", "0°"),
                        ("90", "90°"),
                        ("180", "180°"),
                        ("270", "270°"),
                        ("flip0", t(lang, "水平镜像", "Horizontal Flip")),
                    ] {
                        changed |= ui
                            .selectable_value(
                                &mut app.config.camera.orientation,
                                val.to_string(),
                                lbl,
                            )
                            .changed();
                    }
                });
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

    // 1. Clean App Identity Hero Card
    ui.add_space(6.0);
    Frame::new()
        .fill(p.surface)
        .corner_radius(CornerRadius::same(24))
        .inner_margin(Margin::symmetric(18, 18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(180.0));
            ui.horizontal(|ui| {
                let (badge_r, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                ui.painter().rect_filled(badge_r, CornerRadius::same(14), p.accent);
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(badge_r.center(), Vec2::splat(26.0)),
                    Icon::AndroidCast,
                    p.accent_btn_ink,
                );
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Scrcpy Desk")
                                .size(18.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        Frame::new()
                            .fill(p.accent_soft)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("v0.1.9")
                                        .size(11.5)
                                        .strong()
                                        .color(p.accent_text),
                                );
                            });
                    });
                    ui.label(
                        RichText::new(t(
                            lang,
                            "纯 Rust 原生 Android 投屏与虚拟屏桌面工具",
                            "Pure Rust native Android mirroring & virtual display tool",
                        ))
                        .size(12.5)
                        .color(p.text_secondary),
                    );
                });
            });
            ui.add_space(12.0);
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

    // 2. Runtime Environment Card (tidy status rows + quick actions)
    section_title(ui, p, t(lang, "运行环境", "Runtime Environment"));
    settings_card(ui, p, |card| {
        let scrcpy_p = app.config.resolved_scrcpy_path();
        let scrcpy_ver = app
            .scrcpy_version
            .as_deref()
            .unwrap_or(t(lang, "未检测", "Not detected"));
        let scrcpy_src = if paths::is_bundled_binary(&scrcpy_p) {
            t(lang, "内置单文件运行库", "Bundled runtime")
        } else {
            t(lang, "系统 / 自定义路径", "System / Custom")
        };
        let scrcpy_sub = format!("{} · {}", scrcpy_ver, scrcpy_src);
        let adb_ver = app
            .adb_version
            .as_deref()
            .unwrap_or(t(lang, "未检测", "Not detected"))
            .to_string();

        card.row("scrcpy", Some(&scrcpy_sub), |ui| {
            let ok = app.scrcpy_version.is_some();
            Frame::new()
                .fill(if ok { p.success_soft } else { p.danger_soft })
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(if ok { t(lang, "就绪", "Ready") } else { t(lang, "缺失", "Missing") })
                            .size(11.5)
                            .strong()
                            .color(if ok { p.success } else { p.danger }),
                    );
                });
        });
        card.row("ADB", Some(&adb_ver), |ui| {
            let ok = app.adb_version.is_some();
            Frame::new()
                .fill(if ok { p.success_soft } else { p.danger_soft })
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(if ok { t(lang, "就绪", "Ready") } else { t(lang, "缺失", "Missing") })
                            .size(11.5)
                            .strong()
                            .color(if ok { p.success } else { p.danger }),
                    );
                });
        });
        card.block(|ui| {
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
            });
            ui.add_space(8.0);
            let preview = scrcpy::format_command_preview(
                LaunchMode::VirtualDisplay,
                &app.config.mirror,
                &app.config.virtual_display,
                &app.config.camera,
            );
            Frame::new()
                .fill(p.surface_subtle)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(preview)
                            .monospace()
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                });
        });
    });

    // 3. Organized Live Logs Card with Level Filter Chips
    section_title(ui, p, t(lang, "实时运行日志", "Live Logs"));
    settings_card(ui, p, |card| {
        card.block(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (id, lbl) in [
                    (0u8, t(lang, "全部", "All")),
                    (1u8, t(lang, "错误", "Errors")),
                    (2u8, t(lang, "警告", "Warnings")),
                ] {
                    let active = app.settings_log_filter == id;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(56.0, 28.0), Sense::click());
                    ui.painter().rect_filled(
                        r,
                        CornerRadius::same(14),
                        if active { p.accent_soft } else { p.surface_subtle },
                    );
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        lbl,
                        FontId::proportional(12.0),
                        if active { p.accent_text } else { p.text_secondary },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        app.settings_log_filter = id;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if studio_button(
                        ui,
                        p,
                        t(lang, "清空", "Clear"),
                        Some(Icon::Trash),
                        ButtonVariant::Subtle,
                        !app.logs.is_empty(),
                    )
                    .clicked()
                    {
                        app.logs.clear();
                    }
                });
            });
            ui.add_space(10.0);

            Frame::new()
                .fill(p.surface_subtle)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("clean_logs_scroll_v2")
                        .max_height(190.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            let mut shown = 0usize;
                            for entry in app.logs.iter().rev().take(150) {
                                let keep = match app.settings_log_filter {
                                    1 => entry.level == LogLevel::Error,
                                    2 => entry.level == LogLevel::Warn || entry.level == LogLevel::Error,
                                    _ => true,
                                };
                                if !keep {
                                    continue;
                                }
                                shown += 1;
                                let col = match entry.level {
                                    LogLevel::Error => p.danger,
                                    LogLevel::Warn => p.warning,
                                    LogLevel::Success => p.success,
                                    LogLevel::Info => p.text_secondary,
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "{}  [{}]  {}",
                                        entry.timestamp, entry.source, entry.message
                                    ))
                                    .monospace()
                                    .size(11.5)
                                    .color(col),
                                );
                            }
                            if shown == 0 {
                                ui.label(
                                    RichText::new(t(lang, "暂无符合条件的日志记录", "No matching log entries"))
                                        .size(12.0)
                                        .color(p.text_muted),
                                );
                            }
                        });
                });
        });
    });

    changed
}

fn render_about_section(app: &mut ScrcpyDeskApp, ui: &mut Ui, p: &Palette) {
    let lang = app.config.language;

    section_title(ui, p, t(lang, "缓存与重置", "Cache & Reset"));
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
