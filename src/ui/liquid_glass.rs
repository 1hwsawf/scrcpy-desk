use std::f32::consts::{FRAC_PI_2, PI};

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Mesh, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureId, TextureOptions, Vec2,
};

use crate::ui::icons::{draw_icon, Icon};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassStyle {
    Card,
    CardStrong,
    Dock,
    Pill,
    ActivePill,
    ControlTile,
}

#[derive(Debug, Clone, Copy)]
pub struct WallpaperInfo {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub preview_top: Color32,
    pub preview_mid: Color32,
    pub preview_bot: Color32,
}

pub const WALLPAPERS: &[WallpaperInfo] = &[
    WallpaperInfo {
        id: "wp-aurora",
        name_zh: "极光琉璃",
        name_en: "Aurora Glass",
        preview_top: Color32::from_rgb(0x1E, 0xA8, 0xD8),
        preview_mid: Color32::from_rgb(0x62, 0x4C, 0xF5),
        preview_bot: Color32::from_rgb(0xEC, 0x4E, 0x98),
    },
    WallpaperInfo {
        id: "wp-ocean",
        name_zh: "深海蔚蓝",
        name_en: "Deep Ocean",
        preview_top: Color32::from_rgb(0x38, 0xBD, 0xF8),
        preview_mid: Color32::from_rgb(0x0E, 0x74, 0x90),
        preview_bot: Color32::from_rgb(0x03, 0x15, 0x24),
    },
    WallpaperInfo {
        id: "wp-sunset",
        name_zh: "日落霞光",
        name_en: "Sunset Silk",
        preview_top: Color32::from_rgb(0xFB, 0x92, 0x3C),
        preview_mid: Color32::from_rgb(0xEC, 0x48, 0x99),
        preview_bot: Color32::from_rgb(0x4C, 0x1D, 0x95),
    },
    WallpaperInfo {
        id: "wp-night",
        name_zh: "午夜星河",
        name_en: "Midnight",
        preview_top: Color32::from_rgb(0x1E, 0x3A, 0x8A),
        preview_mid: Color32::from_rgb(0x0F, 0x17, 0x2A),
        preview_bot: Color32::from_rgb(0x02, 0x06, 0x17),
    },
];

pub struct LiquidGlassCache {
    active_id: String,
    pub sharp: Option<TextureHandle>,
    pub frosted: Option<TextureHandle>,
}

impl Default for LiquidGlassCache {
    fn default() -> Self {
        Self {
            active_id: String::new(),
            sharp: None,
            frosted: None,
        }
    }
}

impl LiquidGlassCache {
    pub fn ensure(&mut self, ctx: &egui::Context, wallpaper_id: &str) {
        let normalized = match wallpaper_id {
            "wp-ocean" | "wp-sunset" | "wp-night" => wallpaper_id,
            _ => "wp-aurora",
        };
        if self.active_id == normalized && self.sharp.is_some() && self.frosted.is_some() {
            return;
        }
        let w = 360usize;
        let h = 780usize;
        let sharp_rgba = synthesize_wallpaper(w, h, normalized);
        let frosted_rgba = blur_and_saturate(&sharp_rgba, w, h, 16);

        let sharp_img = ColorImage::from_rgba_unmultiplied([w, h], &sharp_rgba);
        let frosted_img = ColorImage::from_rgba_unmultiplied([w, h], &frosted_rgba);

        self.sharp = Some(ctx.load_texture(
            format!("ios26_wp_sharp_{normalized}"),
            sharp_img,
            TextureOptions::LINEAR,
        ));
        self.frosted = Some(ctx.load_texture(
            format!("ios26_wp_frosted_{normalized}"),
            frosted_img,
            TextureOptions::LINEAR,
        ));
        self.active_id = normalized.to_string();
    }
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = clamp01((x - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn blend_radial(
    dst: &mut [f32; 3],
    u: f32,
    v: f32,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    col: [f32; 3],
    strength: f32,
) {
    let dx = (u - cx) / rx;
    let dy = (v - cy) / ry;
    let d = (dx * dx + dy * dy).sqrt();
    if d < 1.0 {
        let a = (1.0 - smoothstep(0.0, 1.0, d)) * strength;
        dst[0] = dst[0] * (1.0 - a) + col[0] * a;
        dst[1] = dst[1] * (1.0 - a) + col[1] * a;
        dst[2] = dst[2] * (1.0 - a) + col[2] * a;
    }
}

/// Synthesizes authentic iOS 26 layered radial + flowing silk ribbon wallpaper buffers.
fn synthesize_wallpaper(w: usize, h: usize, id: &str) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let v = y as f32 / (h - 1) as f32;
        for x in 0..w {
            let u = x as f32 / (w - 1) as f32;

            let mut c = match id {
                "wp-ocean" => {
                    let base = if v < 0.55 {
                        lerp3([8.0, 47.0, 73.0], [12.0, 74.0, 110.0], v / 0.55)
                    } else {
                        lerp3([12.0, 74.0, 110.0], [3.0, 21.0, 36.0], (v - 0.55) / 0.45)
                    };
                    let mut col = base;
                    blend_radial(&mut col, u, v, 0.22, 0.14, 0.72, 0.46, [56.0, 189.0, 248.0], 0.88);
                    blend_radial(&mut col, u, v, 0.84, 0.38, 0.68, 0.48, [14.0, 116.0, 144.0], 0.84);
                    blend_radial(&mut col, u, v, 0.45, 0.86, 0.78, 0.44, [2.0, 132.0, 199.0], 0.82);
                    blend_radial(&mut col, u, v, 0.78, 0.88, 0.50, 0.28, [103.0, 232.0, 249.0], 0.48);
                    col
                }
                "wp-sunset" => {
                    let base = if v < 0.55 {
                        lerp3([67.0, 20.0, 7.0], [59.0, 7.0, 100.0], v / 0.55)
                    } else {
                        lerp3([59.0, 7.0, 100.0], [18.0, 6.0, 32.0], (v - 0.55) / 0.45)
                    };
                    let mut col = base;
                    blend_radial(&mut col, u, v, 0.20, 0.16, 0.76, 0.48, [251.0, 146.0, 60.0], 0.90);
                    blend_radial(&mut col, u, v, 0.82, 0.32, 0.68, 0.50, [236.0, 72.0, 153.0], 0.86);
                    blend_radial(&mut col, u, v, 0.48, 0.88, 0.76, 0.45, [126.0, 34.0, 206.0], 0.84);
                    blend_radial(&mut col, u, v, 0.24, 0.82, 0.52, 0.26, [253.0, 186.0, 116.0], 0.50);
                    col
                }
                "wp-night" => {
                    let base = if v < 0.55 {
                        lerp3([7.0, 11.0, 20.0], [15.0, 23.0, 42.0], v / 0.55)
                    } else {
                        lerp3([15.0, 23.0, 42.0], [2.0, 6.0, 23.0], (v - 0.55) / 0.45)
                    };
                    let mut col = base;
                    blend_radial(&mut col, u, v, 0.75, 0.18, 0.70, 0.46, [59.0, 130.0, 246.0], 0.48);
                    blend_radial(&mut col, u, v, 0.24, 0.82, 0.72, 0.46, [99.0, 102.0, 241.0], 0.44);
                    blend_radial(&mut col, u, v, 0.55, 0.46, 0.54, 0.32, [56.0, 189.0, 248.0], 0.20);
                    col
                }
                _ => {
                    // Authentic iOS 26 Aurora Glass (`wp-aurora`)
                    let base = if v < 0.52 {
                        lerp3([11.0, 25.0, 54.0], [23.0, 24.0, 72.0], v / 0.52)
                    } else {
                        lerp3([23.0, 24.0, 72.0], [8.0, 12.0, 28.0], (v - 0.52) / 0.48)
                    };
                    let mut col = base;
                    blend_radial(&mut col, u, v, 0.18, 0.12, 0.76, 0.48, [44.0, 212.0, 235.0], 0.84);
                    blend_radial(&mut col, u, v, 0.86, 0.24, 0.70, 0.50, [98.0, 76.0, 245.0], 0.86);
                    blend_radial(&mut col, u, v, 0.52, 0.68, 0.76, 0.46, [236.0, 78.0, 152.0], 0.74);
                    blend_radial(&mut col, u, v, 0.82, 0.92, 0.72, 0.42, [56.0, 189.0, 248.0], 0.72);
                    blend_radial(&mut col, u, v, 0.22, 0.84, 0.56, 0.26, [255.0, 198.0, 118.0], 0.42);
                    col
                }
            };

            // Silky flowing iOS 26 liquid ribbons (creates crisp contrast behind frosted glass!)
            let wave1 = 0.34 + 0.085 * (u * PI * 1.65 + 0.4).sin();
            let d1 = (v - wave1).abs();
            if d1 < 0.14 {
                let ribbon = (1.0 - smoothstep(0.0, 0.14, d1)) * 0.26;
                let rcol = match id {
                    "wp-sunset" => [255.0, 212.0, 170.0],
                    "wp-night" => [125.0, 170.0, 255.0],
                    _ => [168.0, 236.0, 255.0],
                };
                c[0] = c[0] * (1.0 - ribbon) + rcol[0] * ribbon;
                c[1] = c[1] * (1.0 - ribbon) + rcol[1] * ribbon;
                c[2] = c[2] * (1.0 - ribbon) + rcol[2] * ribbon;
            }

            let wave2 = 0.64 + 0.095 * (u * PI * 1.45 - 1.1).cos();
            let d2 = (v - wave2).abs();
            if d2 < 0.16 {
                let ribbon = (1.0 - smoothstep(0.0, 0.16, d2)) * 0.22;
                let rcol = match id {
                    "wp-ocean" => [72.0, 224.0, 240.0],
                    "wp-night" => [130.0, 120.0, 245.0],
                    _ => [244.0, 152.0, 214.0],
                };
                c[0] = c[0] * (1.0 - ribbon) + rcol[0] * ribbon;
                c[1] = c[1] * (1.0 - ribbon) + rcol[1] * ribbon;
                c[2] = c[2] * (1.0 - ribbon) + rcol[2] * ribbon;
            }

            let dither = (((x.wrapping_mul(7) ^ y.wrapping_mul(13)) & 3) as f32 - 1.5) * 0.45;
            let idx = (y * w + x) * 4;
            out[idx] = (c[0] + dither).clamp(0.0, 255.0) as u8;
            out[idx + 1] = (c[1] + dither).clamp(0.0, 255.0) as u8;
            out[idx + 2] = (c[2] + dither).clamp(0.0, 255.0) as u8;
            out[idx + 3] = 255;
        }
    }
    out
}

/// Fast 2-pass separable box blur + iOS vibrancy saturation boost for real frosted glass surfaces.
fn blur_and_saturate(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    let mut buf = src.to_vec();
    let mut tmp = vec![0u8; src.len()];

    for _ in 0..2 {
        // Horizontal pass
        for y in 0..h {
            let row = y * w;
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            let win = (radius * 2 + 1) as u32;
            for dx in -(radius as isize)..=(radius as isize) {
                let sx = dx.clamp(0, (w - 1) as isize) as usize;
                let idx = (row + sx) * 4;
                sr += buf[idx] as u32;
                sg += buf[idx + 1] as u32;
                sb += buf[idx + 2] as u32;
            }
            for x in 0..w {
                let dst = (row + x) * 4;
                tmp[dst] = (sr / win) as u8;
                tmp[dst + 1] = (sg / win) as u8;
                tmp[dst + 2] = (sb / win) as u8;
                tmp[dst + 3] = 255;

                let old_x = (x as isize - radius as isize).clamp(0, (w - 1) as isize) as usize;
                let new_x = (x as isize + radius as isize + 1).clamp(0, (w - 1) as isize) as usize;
                let oi = (row + old_x) * 4;
                let ni = (row + new_x) * 4;
                sr = sr + buf[ni] as u32 - buf[oi] as u32;
                sg = sg + buf[ni + 1] as u32 - buf[oi + 1] as u32;
                sb = sb + buf[ni + 2] as u32 - buf[oi + 2] as u32;
            }
        }
        // Vertical pass
        for x in 0..w {
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            let win = (radius * 2 + 1) as u32;
            for dy in -(radius as isize)..=(radius as isize) {
                let sy = dy.clamp(0, (h - 1) as isize) as usize;
                let idx = (sy * w + x) * 4;
                sr += tmp[idx] as u32;
                sg += tmp[idx + 1] as u32;
                sb += tmp[idx + 2] as u32;
            }
            for y in 0..h {
                let dst = (y * w + x) * 4;
                buf[dst] = (sr / win) as u8;
                buf[dst + 1] = (sg / win) as u8;
                buf[dst + 2] = (sb / win) as u8;
                buf[dst + 3] = 255;

                let old_y = (y as isize - radius as isize).clamp(0, (h - 1) as isize) as usize;
                let new_y = (y as isize + radius as isize + 1).clamp(0, (h - 1) as isize) as usize;
                let oi = (old_y * w + x) * 4;
                let ni = (new_y * w + x) * 4;
                sr = sr + tmp[ni] as u32 - tmp[oi] as u32;
                sg = sg + tmp[ni + 1] as u32 - tmp[oi + 1] as u32;
                sb = sb + tmp[ni + 2] as u32 - tmp[oi + 2] as u32;
            }
        }
    }

    // Subtle iOS Liquid Glass vibrancy saturation + brightness lift (1.24x saturation)
    for px in buf.chunks_exact_mut(4) {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        let sat = 1.24;
        px[0] = (luma + (r - luma) * sat + 6.0).clamp(0.0, 255.0) as u8;
        px[1] = (luma + (g - luma) * sat + 6.0).clamp(0.0, 255.0) as u8;
        px[2] = (luma + (b - luma) * sat + 8.0).clamp(0.0, 255.0) as u8;
    }
    buf
}

/// Paints the full-bleed iOS 26 Liquid Glass wallpaper.
pub fn draw_wallpaper(
    painter: &egui::Painter,
    screen_rect: Rect,
    cache: &LiquidGlassCache,
    is_dark: bool,
) {
    if let Some(tex) = &cache.sharp {
        painter.image(
            tex.id(),
            screen_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.rect_filled(screen_rect, CornerRadius::ZERO, Color32::from_rgb(14, 24, 52));
    }
    if is_dark {
        painter.rect_filled(
            screen_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(4, 6, 14, 56),
        );
    }
}

/// GPU-clipped rounded-rectangle textured quad via triangle fan (zero edge aliasing, arbitrary corner radius).
pub fn draw_rounded_textured_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    tex_id: TextureId,
    uv_rect: Rect,
    tint: Color32,
) {
    if rect.width() <= 0.5 || rect.height() <= 0.5 {
        return;
    }
    let r = radius.clamp(0.0, (rect.width().min(rect.height())) * 0.5);
    let segs: usize = if r < 1.0 { 1 } else { 7 };

    let mut mesh = Mesh::with_texture(tex_id);
    let map_uv = |p: Pos2| -> Pos2 {
        let tx = ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let ty = ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        Pos2::new(
            uv_rect.left() + tx * uv_rect.width(),
            uv_rect.top() + ty * uv_rect.height(),
        )
    };

    let center = rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: map_uv(center),
        color: tint,
    });

    // 4 corners in clockwise order: TL, TR, BR, BL
    let corners = [
        (Pos2::new(rect.left() + r, rect.top() + r), PI, PI + FRAC_PI_2),
        (Pos2::new(rect.right() - r, rect.top() + r), -FRAC_PI_2, 0.0),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0, FRAC_PI_2),
        (Pos2::new(rect.left() + r, rect.bottom() - r), FRAC_PI_2, PI),
    ];

    let mut ring_count = 0u32;
    for (c, a0, a1) in corners {
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let ang = a0 + (a1 - a0) * t;
            let p = Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin());
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p,
                uv: map_uv(p),
                color: tint,
            });
            ring_count += 1;
        }
    }

    for i in 0..ring_count {
        let cur = 1 + i;
        let next = 1 + ((i + 1) % ring_count);
        mesh.add_triangle(0, cur, next);
    }

    painter.add(Shape::mesh(mesh));
}

/// Paints an authentic iOS 26 Liquid Glass panel by sampling the exact screen-space UV region
/// of the pre-blurred wallpaper texture + translucent glass tint + crisp specular rim.
pub fn draw_glass_surface(
    painter: &egui::Painter,
    screen_rect: Rect,
    rect: Rect,
    radius: f32,
    cache: &LiquidGlassCache,
    is_dark: bool,
    reduce_transparency: bool,
    style: GlassStyle,
) {
    let cr = CornerRadius::same(radius.round() as u8);

    // 1. Ambient soft drop shadow
    let shadow_alpha = match style {
        GlassStyle::Dock => 56,
        GlassStyle::CardStrong => 48,
        GlassStyle::ActivePill => 44,
        _ => 32,
    };
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 5.0)).expand(1.0),
        cr,
        Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
    );

    // 2. Real Gaussian-frosted backdrop sampling (skipped if reduce_transparency is enabled)
    if !reduce_transparency {
        if let Some(frosted) = &cache.frosted {
            let sw = screen_rect.width().max(1.0);
            let sh = screen_rect.height().max(1.0);
            let uv = Rect::from_min_max(
                Pos2::new(
                    ((rect.left() - screen_rect.left()) / sw).clamp(0.0, 1.0),
                    ((rect.top() - screen_rect.top()) / sh).clamp(0.0, 1.0),
                ),
                Pos2::new(
                    ((rect.right() - screen_rect.left()) / sw).clamp(0.0, 1.0),
                    ((rect.bottom() - screen_rect.top()) / sh).clamp(0.0, 1.0),
                ),
            );
            draw_rounded_textured_rect(painter, rect, radius, frosted.id(), uv, Color32::WHITE);
        }
    }

    // 3. Liquid Glass translucent tint & specular rim
    let (tint, rim) = if reduce_transparency {
        if is_dark {
            (
                Color32::from_rgba_unmultiplied(28, 28, 32, 240),
                Color32::from_rgba_unmultiplied(255, 255, 255, 42),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(242, 244, 248, 236),
                Color32::from_rgba_unmultiplied(255, 255, 255, 110),
            )
        }
    } else {
        match (style, is_dark) {
            (GlassStyle::Dock, false) => (
                Color32::from_rgba_unmultiplied(242, 245, 255, 38),
                Color32::from_rgba_unmultiplied(255, 255, 255, 68),
            ),
            (GlassStyle::Dock, true) => (
                Color32::from_rgba_unmultiplied(22, 24, 34, 118),
                Color32::from_rgba_unmultiplied(255, 255, 255, 46),
            ),
            (GlassStyle::CardStrong, false) => (
                Color32::from_rgba_unmultiplied(20, 26, 44, 110),
                Color32::from_rgba_unmultiplied(255, 255, 255, 66),
            ),
            (GlassStyle::CardStrong, true) => (
                Color32::from_rgba_unmultiplied(16, 18, 28, 148),
                Color32::from_rgba_unmultiplied(255, 255, 255, 44),
            ),
            (GlassStyle::ActivePill, _) => (
                Color32::from_rgba_unmultiplied(255, 255, 255, 62),
                Color32::from_rgba_unmultiplied(255, 255, 255, 130),
            ),
            (GlassStyle::ControlTile, _) => (
                Color32::from_rgba_unmultiplied(16, 18, 24, 152),
                Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            ),
            (GlassStyle::Pill, false) => (
                Color32::from_rgba_unmultiplied(242, 245, 255, 40),
                Color32::from_rgba_unmultiplied(255, 255, 255, 68),
            ),
            (GlassStyle::Pill, true) => (
                Color32::from_rgba_unmultiplied(24, 26, 36, 116),
                Color32::from_rgba_unmultiplied(255, 255, 255, 44),
            ),
            (GlassStyle::Card, false) => (
                Color32::from_rgba_unmultiplied(255, 255, 255, 40),
                Color32::from_rgba_unmultiplied(255, 255, 255, 68),
            ),
            (GlassStyle::Card, true) => (
                Color32::from_rgba_unmultiplied(22, 24, 34, 124),
                Color32::from_rgba_unmultiplied(255, 255, 255, 44),
            ),
        }
    };

    painter.rect_filled(rect, cr, tint);
    painter.rect_stroke(rect, cr, Stroke::new(0.65_f32, rim), StrokeKind::Inside);

    // Subtle top liquid specular sheen
    let sheen = Rect::from_min_max(
        Pos2::new(rect.left() + radius * 0.45, rect.top() + 1.0),
        Pos2::new(rect.right() - radius * 0.45, rect.top() + 2.0),
    );
    if sheen.width() > 8.0 {
        painter.rect_filled(
            sheen,
            CornerRadius::same(1),
            Color32::from_rgba_unmultiplied(255, 255, 255, if is_dark { 42 } else { 74 }),
        );
    }
}

/// Paints a smooth vertex-interpolated vertical linear gradient squircle (zero two-tone horizontal cut).
pub fn draw_gradient_squircle(
    painter: &egui::Painter,
    rect: Rect,
    top_col: Color32,
    bot_col: Color32,
    radius: f32,
) {
    if rect.width() <= 0.5 || rect.height() <= 0.5 {
        return;
    }
    let r = radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);
    let segs: usize = if r < 1.0 { 1 } else { 7 };

    let sample_col = |p: Pos2| -> Color32 {
        let t = ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        // Subtle 160-degree top-left specular highlight baked smoothly into vertex colors
        let u = ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let sheen = (1.0 - (t * 0.9 + u * 0.35)).clamp(0.0, 1.0) * 0.08;
        let mix = |a: u8, b: u8| -> u8 {
            let base = a as f32 + (b as f32 - a as f32) * t;
            (base + (255.0 - base) * sheen).round().clamp(0.0, 255.0) as u8
        };
        Color32::from_rgb(
            mix(top_col.r(), bot_col.r()),
            mix(top_col.g(), bot_col.g()),
            mix(top_col.b(), bot_col.b()),
        )
    };

    let mut mesh = Mesh::default();
    let center = rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: sample_col(center),
    });

    let corners = [
        (Pos2::new(rect.left() + r, rect.top() + r), PI, PI + FRAC_PI_2),
        (Pos2::new(rect.right() - r, rect.top() + r), -FRAC_PI_2, 0.0),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0, FRAC_PI_2),
        (Pos2::new(rect.left() + r, rect.bottom() - r), FRAC_PI_2, PI),
    ];
    let mut ring_count = 0u32;
    for (c, a0, a1) in corners {
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let ang = a0 + (a1 - a0) * t;
            let p = Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin());
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p,
                uv: Pos2::ZERO,
                color: sample_col(p),
            });
            ring_count += 1;
        }
    }
    for i in 0..ring_count {
        mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % ring_count));
    }
    painter.add(Shape::mesh(mesh));
}

/// Paints an authentic iOS 26 gradient squircle app icon with smooth Mesh gradient & vector glyph.
pub fn draw_ios_squircle_icon(
    painter: &egui::Painter,
    rect: Rect,
    top_col: Color32,
    bot_col: Color32,
    icon: Icon,
    glyph_col: Color32,
) {
    let radius = rect.width() * 0.24;
    let cr = CornerRadius::same(radius.round() as u8);

    // Soft drop shadow
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 3.0)),
        cr,
        Color32::from_rgba_unmultiplied(0, 0, 0, 48),
    );

    // Smooth vertex-interpolated gradient squircle (zero horizontal cut!)
    draw_gradient_squircle(painter, rect, top_col, bot_col, radius);

    // Subtle specular rim
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(0.55_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 52)),
        StrokeKind::Inside,
    );

    // Centered crisp glyph
    let glyph_sz = rect.width() * 0.48;
    draw_icon(
        painter,
        Rect::from_center_size(rect.center(), Vec2::splat(glyph_sz)),
        icon,
        glyph_col,
    );
}

/// Paints the classic iOS 26 Settings App 29x29 colorful rounded-square icon badge.
#[allow(dead_code)]
pub fn draw_ios_settings_badge(painter: &egui::Painter, rect: Rect, bg: Color32, icon: Icon) {
    let cr = CornerRadius::same(7);
    painter.rect_filled(rect, cr, bg);
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(0.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 48)),
        StrokeKind::Inside,
    );
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.58));
    draw_icon(painter, glyph, icon, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesizes_all_four_liquid_glass_wallpapers_and_frosted_blur() {
        for wp in WALLPAPERS {
            let sharp = synthesize_wallpaper(40, 80, wp.id);
            assert_eq!(sharp.len(), 40 * 80 * 4);
            assert!(sharp.chunks_exact(4).all(|px| px[3] == 255));
            let frosted = blur_and_saturate(&sharp, 40, 80, 4);
            assert_eq!(frosted.len(), sharp.len());
            assert!(frosted.chunks_exact(4).all(|px| px[3] == 255));
        }
    }
}
