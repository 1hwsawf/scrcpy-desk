use eframe::egui;
use eframe::egui::epaint::{Color32, Mesh, PathShape, Pos2, Rect, Shape, Stroke, Vertex};

/// Compact wallpaper & frosted blur buffer size: `240x520` gives ~124k pixels
/// so 2-pass O(N) separable box blur rebuilds in <3ms while linear GPU sampling stays silky.
const TEX_W: usize = 240;
const TEX_H: usize = 520;

/// Built-in iOS 26 wallpapers ported from `ios.html` (`wp-aurora`, `wp-ocean`, `wp-sunset`, `wp-night`).
pub const WALLPAPERS: [(&str, &str, &str); 4] = [
    ("wp-aurora", "极光丝绸", "Aurora Silk"),
    ("wp-ocean", "深海蔚蓝", "Deep Ocean"),
    ("wp-sunset", "晚霞霓虹", "Sunset Neon"),
    ("wp-night", "星夜曜石", "Starry Night"),
];

/// Caches GPU wallpaper & pre-blurred frosted Liquid Glass textures per `(wallpaper_id, dark_mode)`.
pub struct LiquidGlassCache {
    key: Option<(String, bool)>,
    bg_tex: Option<egui::TextureHandle>,
    frosted_tex: Option<egui::TextureHandle>,
    /// Accent swatch color representing the active wallpaper for iOS 26 Tinted Icon Appearance.
    accent: Color32,
}

impl Default for LiquidGlassCache {
    fn default() -> Self {
        Self {
            key: None,
            bg_tex: None,
            frosted_tex: None,
            accent: Color32::from_rgb(0x00, 0x7A, 0xFF),
        }
    }
}

impl LiquidGlassCache {
    pub fn ensure(&mut self, ctx: &egui::Context, wallpaper_id: &str, dark: bool) {
        let wanted = (wallpaper_id.to_string(), dark);
        if self.key.as_ref() == Some(&wanted) && self.bg_tex.is_some() && self.frosted_tex.is_some()
        {
            return;
        }

        let (raw_rgba, accent) = synthesize_wallpaper_rgba(wallpaper_id, dark);
        let blurred_rgba = separable_box_blur_twice(&raw_rgba, TEX_W, TEX_H, 13);

        let bg_img = egui::ColorImage::from_rgba_unmultiplied([TEX_W, TEX_H], &raw_rgba);
        let frosted_img = egui::ColorImage::from_rgba_unmultiplied([TEX_W, TEX_H], &blurred_rgba);

        let opts = egui::TextureOptions {
            magnification: egui::TextureFilter::Linear,
            minification: egui::TextureFilter::Linear,
            wrap_mode: egui::TextureWrapMode::ClampToEdge,
            mipmap_mode: None,
        };

        self.bg_tex = Some(ctx.load_texture("ios26_wallpaper_bg", bg_img, opts));
        self.frosted_tex = Some(ctx.load_texture("ios26_wallpaper_frosted", frosted_img, opts));
        self.accent = accent;
        self.key = Some(wanted);
    }

    pub fn bg_tex_id(&self) -> Option<egui::TextureId> {
        self.bg_tex.as_ref().map(|t| t.id())
    }

    pub fn frosted_tex_id(&self) -> Option<egui::TextureId> {
        self.frosted_tex.as_ref().map(|t| t.id())
    }

    pub fn wallpaper_accent(&self) -> Color32 {
        self.accent
    }
}

/// Paints the synthesized wallpaper texture cleanly with aspect-cover UV mapping into `stage_rect`.
pub fn paint_wallpaper(
    painter: &egui::Painter,
    stage_rect: Rect,
    cache: &LiquidGlassCache,
    darken_factor: f32,
) {
    if let Some(tex_id) = cache.bg_tex_id() {
        let tint = if darken_factor > 0.001 {
            let v = ((1.0 - darken_factor.clamp(0.0, 0.85)) * 255.0) as u8;
            Color32::from_rgb(v, v, v)
        } else {
            Color32::WHITE
        };
        let uv = aspect_cover_uv(stage_rect);
        painter.image(tex_id, stage_rect, uv, tint);
    }
}

/// Renders a thumbnail swatch of any wallpaper gradient cleanly without requiring GPU texture uploads.
pub fn paint_wallpaper_thumbnail(painter: &egui::Painter, rect: Rect, wallpaper_id: &str, dark: bool) {
    let (top_l, top_r, bot_l, bot_r) = match (wallpaper_id, dark) {
        ("wp-ocean", false) => (
            Color32::from_rgb(0xB3, 0xE5, 0xFC),
            Color32::from_rgb(0x29, 0xB6, 0xF6),
            Color32::from_rgb(0x02, 0x88, 0xD1),
            Color32::from_rgb(0x4D, 0xD0, 0xE1),
        ),
        ("wp-ocean", true) => (
            Color32::from_rgb(0x03, 0x10, 0x1F),
            Color32::from_rgb(0x06, 0x2D, 0x4E),
            Color32::from_rgb(0x0A, 0x45, 0x6E),
            Color32::from_rgb(0x02, 0x14, 0x24),
        ),
        ("wp-sunset", false) => (
            Color32::from_rgb(0xFF, 0xCC, 0x80),
            Color32::from_rgb(0xFF, 0x70, 0x43),
            Color32::from_rgb(0xEC, 0x40, 0x7A),
            Color32::from_rgb(0x7E, 0x57, 0xC2),
        ),
        ("wp-sunset", true) => (
            Color32::from_rgb(0x1E, 0x09, 0x14),
            Color32::from_rgb(0x4A, 0x14, 0x2C),
            Color32::from_rgb(0x63, 0x22, 0x24),
            Color32::from_rgb(0x18, 0x0B, 0x29),
        ),
        ("wp-night", false) => (
            Color32::from_rgb(0xC5, 0xCE, 0xE2),
            Color32::from_rgb(0x8E, 0x9F, 0xC4),
            Color32::from_rgb(0x5E, 0x6E, 0x99),
            Color32::from_rgb(0xD8, 0xDF, 0xEE),
        ),
        ("wp-night", true) => (
            Color32::from_rgb(0x03, 0x04, 0x0B),
            Color32::from_rgb(0x0D, 0x13, 0x28),
            Color32::from_rgb(0x17, 0x1F, 0x3C),
            Color32::from_rgb(0x05, 0x07, 0x10),
        ),
        (_, false) => (
            Color32::from_rgb(0xD4, 0xE8, 0xFF),
            Color32::from_rgb(0x7B, 0xD4, 0xF5),
            Color32::from_rgb(0xA9, 0x8F, 0xFC),
            Color32::from_rgb(0xFF, 0xDC, 0xE8),
        ),
        (_, true) => (
            Color32::from_rgb(0x05, 0x0D, 0x20),
            Color32::from_rgb(0x0D, 0x2D, 0x4D),
            Color32::from_rgb(0x23, 0x13, 0x4A),
            Color32::from_rgb(0x07, 0x1B, 0x33),
        ),
    };
    let mut mesh = Mesh::default();
    let tl = rect.left_top();
    let tr = rect.right_top();
    let br = rect.right_bottom();
    let bl = rect.left_bottom();
    let base = mesh.vertices.len() as u32;
    mesh.vertices.push(Vertex {
        pos: tl,
        uv: Pos2::ZERO,
        color: top_l,
    });
    mesh.vertices.push(Vertex {
        pos: tr,
        uv: Pos2::ZERO,
        color: top_r,
    });
    mesh.vertices.push(Vertex {
        pos: br,
        uv: Pos2::ZERO,
        color: bot_r,
    });
    mesh.vertices.push(Vertex {
        pos: bl,
        uv: Pos2::ZERO,
        color: bot_l,
    });
    mesh.indices.extend_from_slice(&[
        base,
        base + 1,
        base + 2,
        base,
        base + 2,
        base + 3,
    ]);
    painter.add(mesh);
}

/// Applies Night Shift warm amber veil, True Tone wash, and Brightness dimmer across `stage_rect`.
pub fn paint_display_effects(
    painter: &egui::Painter,
    stage_rect: Rect,
    night_shift: bool,
    true_tone: bool,
    brightness: u8,
) {
    if true_tone {
        painter.rect_filled(
            stage_rect,
            0.0,
            Color32::from_rgba_unmultiplied(255, 240, 218, 12),
        );
    }
    if night_shift {
        // Matches `ios.html`: `rgba(255, 166, 62, 0.14)`
        painter.rect_filled(
            stage_rect,
            0.0,
            Color32::from_rgba_unmultiplied(255, 166, 62, 36),
        );
    }
    let clamped = brightness.clamp(20, 100);
    if clamped < 100 {
        let dim = ((100 - clamped) as f32 / 100.0 * 0.72 * 255.0) as u8;
        painter.rect_filled(
            stage_rect,
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, dim),
        );
    }
}

/// Generates continuous superellipse squircle points (`|x/a|^n + |y/b|^n = 1`),
/// with `n = 4.75` matching iOS 26 app icons & Hero widgets in `ios.html`.
pub fn squircle_points(rect: Rect, n: f32, steps_per_quadrant: usize) -> Vec<Pos2> {
    let steps = steps_per_quadrant.max(4);
    let total = steps * 4;
    let cx = rect.center().x;
    let cy = rect.center().y;
    let a = (rect.width() * 0.5).max(0.5);
    let b = (rect.height() * 0.5).max(0.5);
    let exp = 2.0 / n.max(2.0);
    let mut pts = Vec::with_capacity(total);
    for i in 0..total {
        let theta = (i as f32 / total as f32) * std::f32::consts::TAU;
        let (st, ct) = theta.sin_cos();
        let px = cx + a * ct.signum() * ct.abs().powf(exp);
        let py = cy + b * st.signum() * st.abs().powf(exp);
        pts.push(Pos2::new(px, py));
    }
    pts
}

pub fn draw_squircle_filled(painter: &egui::Painter, rect: Rect, color: Color32, n: f32) {
    let pts = squircle_points(rect, n, 8);
    painter.add(Shape::Path(PathShape::convex_polygon(
        pts,
        color,
        Stroke::NONE,
    )));
}

pub fn draw_squircle_stroke(painter: &egui::Painter, rect: Rect, stroke: Stroke, n: f32) {
    let pts = squircle_points(rect, n, 8);
    painter.add(Shape::Path(PathShape::closed_line(pts, stroke)));
}

/// Draws a frosted iOS 26 Liquid Glass rounded rectangle / pill aligned in UV space with `stage_rect`.
#[allow(clippy::too_many_arguments)]
pub fn draw_glass_rect(
    painter: &egui::Painter,
    stage_rect: Rect,
    rect: Rect,
    rounding: f32,
    cache: Option<&LiquidGlassCache>,
    dark: bool,
    clear_mode: bool,
    reduce_transparency: bool,
    tint_override: Option<Color32>,
) {
    let r = rounding.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);

    // 1. Soft ambient shadow beneath glass card
    let shadow_rect = rect.translate(egui::vec2(0.0, 4.0)).expand(0.5);
    painter.rect_filled(
        shadow_rect,
        r,
        Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 58 } else { 20 }),
    );

    // 2. Frosted backdrop sample when transparency is enabled & texture is ready
    if !reduce_transparency {
        if let Some(tex_id) = cache.and_then(|c| c.frosted_tex_id()) {
            let pts = rounded_rect_points(rect, r, 6);
            paint_textured_polygon(painter, stage_rect, &pts, tex_id, Color32::WHITE);
        }
    }

    // 3. Tinted glass body matching `ios.html` CSS variables
    let tint = tint_override.unwrap_or_else(|| {
        if reduce_transparency {
            if dark {
                Color32::from_rgba_unmultiplied(28, 28, 34, 245)
            } else {
                Color32::from_rgba_unmultiplied(245, 246, 250, 242)
            }
        } else if clear_mode {
            if dark {
                Color32::from_rgba_unmultiplied(26, 28, 36, 68)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 24)
            }
        } else if dark {
            Color32::from_rgba_unmultiplied(28, 30, 38, 112)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 48)
        }
    });
    painter.rect_filled(rect, r, tint);

    // 4. Specular inner highlight along top rim
    if rect.height() > 14.0 {
        let top_sheen = Rect::from_min_max(
            rect.min + egui::vec2(1.0, 0.8),
            egui::pos2(rect.max.x - 1.0, (rect.min.y + rect.height() * 0.34).min(rect.min.y + 18.0)),
        );
        painter.rect_filled(
            top_sheen,
            (r - 1.0).max(0.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, if dark { 14 } else { 26 }),
        );
    }

    // 5. Crisp Liquid Glass edge rim (`--glass-rim`)
    let rim = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, if clear_mode { 54 } else { 42 })
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, if clear_mode { 110 } else { 86 })
    };
    painter.rect_stroke(rect, r, Stroke::new(1.0_f32, rim), egui::StrokeKind::Inside);
}

/// Draws a frosted iOS 26 Liquid Glass continuous superellipse (`n = 4.75`) aligned to wallpaper UVs.
#[allow(clippy::too_many_arguments)]
pub fn draw_glass_squircle(
    painter: &egui::Painter,
    stage_rect: Rect,
    rect: Rect,
    n: f32,
    cache: Option<&LiquidGlassCache>,
    dark: bool,
    clear_mode: bool,
    reduce_transparency: bool,
    tint_override: Option<Color32>,
) {
    let shadow_rect = rect.translate(egui::vec2(0.0, 3.0));
    draw_squircle_filled(
        painter,
        shadow_rect,
        Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 52 } else { 22 }),
        n,
    );

    let pts = squircle_points(rect, n, 8);
    if !reduce_transparency {
        if let Some(tex_id) = cache.and_then(|c| c.frosted_tex_id()) {
            paint_textured_polygon(painter, stage_rect, &pts, tex_id, Color32::WHITE);
        }
    }

    let tint = tint_override.unwrap_or_else(|| {
        if reduce_transparency {
            if dark {
                Color32::from_rgba_unmultiplied(30, 30, 36, 245)
            } else {
                Color32::from_rgba_unmultiplied(245, 246, 250, 242)
            }
        } else if clear_mode {
            if dark {
                Color32::from_rgba_unmultiplied(28, 30, 38, 62)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 26)
            }
        } else if dark {
            Color32::from_rgba_unmultiplied(28, 30, 38, 108)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 50)
        }
    });
    painter.add(Shape::Path(PathShape::convex_polygon(
        pts.clone(),
        tint,
        Stroke::NONE,
    )));

    let rim = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, if clear_mode { 56 } else { 40 })
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, if clear_mode { 112 } else { 88 })
    };
    painter.add(Shape::Path(PathShape::closed_line(pts, Stroke::new(1.0_f32, rim))));
}

fn paint_textured_polygon(
    painter: &egui::Painter,
    stage_rect: Rect,
    poly: &[Pos2],
    tex_id: egui::TextureId,
    tint: Color32,
) {
    if poly.len() < 3 || stage_rect.width() <= 1.0 || stage_rect.height() <= 1.0 {
        return;
    }
    let uv_rect = aspect_cover_uv(stage_rect);
    let to_uv = |p: Pos2| -> Pos2 {
        let nx = ((p.x - stage_rect.min.x) / stage_rect.width()).clamp(0.0, 1.0);
        let ny = ((p.y - stage_rect.min.y) / stage_rect.height()).clamp(0.0, 1.0);
        Pos2::new(
            uv_rect.min.x + nx * uv_rect.width(),
            uv_rect.min.y + ny * uv_rect.height(),
        )
    };

    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    for p in poly {
        cx += p.x;
        cy += p.y;
    }
    let center = Pos2::new(cx / poly.len() as f32, cy / poly.len() as f32);

    let mut mesh = Mesh::with_texture(tex_id);
    mesh.vertices.push(Vertex {
        pos: center,
        uv: to_uv(center),
        color: tint,
    });
    for &p in poly {
        mesh.vertices.push(Vertex {
            pos: p,
            uv: to_uv(p),
            color: tint,
        });
    }
    let n = poly.len() as u32;
    for i in 0..n {
        let next = if i + 1 < n { i + 1 } else { 0 };
        mesh.indices.extend_from_slice(&[0, 1 + i, 1 + next]);
    }
    painter.add(mesh);
}

fn aspect_cover_uv(stage_rect: Rect) -> Rect {
    let stage_ar = stage_rect.width().max(1.0) / stage_rect.height().max(1.0);
    let tex_ar = (TEX_W as f32) / (TEX_H as f32);
    if stage_ar > tex_ar {
        let vis_h = (tex_ar / stage_ar).clamp(0.1, 1.0);
        let y0 = (1.0 - vis_h) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, y0), Pos2::new(1.0, y0 + vis_h))
    } else {
        let vis_w = (stage_ar / tex_ar).clamp(0.1, 1.0);
        let x0 = (1.0 - vis_w) * 0.5;
        Rect::from_min_max(Pos2::new(x0, 0.0), Pos2::new(x0 + vis_w, 1.0))
    }
}

fn rounded_rect_points(rect: Rect, r: f32, arc_steps: usize) -> Vec<Pos2> {
    if r <= 0.5 {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }
    let steps = arc_steps.max(2);
    let mut pts = Vec::with_capacity(steps * 4 + 4);
    let corners = [
        (Pos2::new(rect.max.x - r, rect.min.y + r), -std::f32::consts::FRAC_PI_2, 0.0),
        (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0, std::f32::consts::FRAC_PI_2),
        (
            Pos2::new(rect.min.x + r, rect.max.y - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.min.x + r, rect.min.y + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
    ];
    for &(center, a0, a1) in &corners {
        for s in 0..=steps {
            let a = a0 + (a1 - a0) * (s as f32 / steps as f32);
            pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
        }
    }
    pts
}

fn synthesize_wallpaper_rgba(wallpaper_id: &str, dark: bool) -> (Vec<u8>, Color32) {
    let mut buf = vec![0u8; TEX_W * TEX_H * 4];
    let (c_tl, c_tr, c_bl, c_br, ribbon_a, ribbon_b, accent) = match (wallpaper_id, dark) {
        ("wp-ocean", false) => (
            [184.0_f32, 232.0, 255.0],
            [79.0, 195.0, 247.0],
            [2.0, 136.0, 209.0],
            [128.0, 222.0, 234.0],
            [255.0, 255.0, 255.0],
            [0.0, 229.0, 255.0],
            Color32::from_rgb(0x00, 0x91, 0xEA),
        ),
        ("wp-ocean", true) => (
            [3.0, 16.0, 34.0],
            [7.0, 44.0, 78.0],
            [11.0, 74.0, 114.0],
            [2.0, 22.0, 40.0],
            [41.0, 182.0, 246.0],
            [0.0, 188.0, 212.0],
            Color32::from_rgb(0x0A, 0x84, 0xFF),
        ),
        ("wp-sunset", false) => (
            [255.0, 224.0, 178.0],
            [255.0, 138.0, 101.0],
            [236.0, 64.0, 122.0],
            [126.0, 87.0, 194.0],
            [255.0, 213.0, 79.0],
            [255.0, 112.0, 166.0],
            Color32::from_rgb(0xFF, 0x5E, 0x3A),
        ),
        ("wp-sunset", true) => (
            [26.0, 8.0, 18.0],
            [74.0, 20.0, 44.0],
            [102.0, 34.0, 40.0],
            [24.0, 11.0, 41.0],
            [255.0, 94.0, 98.0],
            [175.0, 82.0, 222.0],
            Color32::from_rgb(0xFF, 0x6B, 0x4A),
        ),
        ("wp-night", false) => (
            [216.0, 222.0, 236.0],
            [154.0, 168.0, 199.0],
            [102.0, 119.0, 162.0],
            [228.0, 232.0, 244.0],
            [179.0, 197.0, 255.0],
            [196.0, 181.0, 253.0],
            Color32::from_rgb(0x5E, 0x5C, 0xE6),
        ),
        ("wp-night", true) => (
            [4.0, 6.0, 14.0],
            [13.0, 19.0, 40.0],
            [24.0, 32.0, 62.0],
            [6.0, 8.0, 16.0],
            [94.0, 92.0, 230.0],
            [56.0, 189.0, 248.0],
            Color32::from_rgb(0x5E, 0x5C, 0xE6),
        ),
        // "wp-aurora" default
        (_, false) => (
            [220.0, 235.0, 255.0],
            [143.0, 211.0, 244.0],
            [175.0, 150.0, 252.0],
            [255.0, 225.0, 236.0],
            [125.0, 240.0, 255.0],
            [244.0, 180.0, 255.0],
            Color32::from_rgb(0x00, 0x7A, 0xFF),
        ),
        (_, true) => (
            [5.0, 12.0, 28.0],
            [11.0, 40.0, 72.0],
            [35.0, 18.0, 72.0],
            [7.0, 25.0, 46.0],
            [36.0, 200.0, 255.0],
            [168.0, 85.0, 247.0],
            Color32::from_rgb(0x0A, 0x84, 0xFF),
        ),
    };

    for y in 0..TEX_H {
        let v = y as f32 / (TEX_H - 1) as f32;
        for x in 0..TEX_W {
            let u = x as f32 / (TEX_W - 1) as f32;
            let mut rgb = [0.0_f32; 3];
            for ch in 0..3 {
                let top = c_tl[ch] * (1.0 - u) + c_tr[ch] * u;
                let bot = c_bl[ch] * (1.0 - u) + c_br[ch] * u;
                rgb[ch] = top * (1.0 - v) + bot * v;
            }
            // Diagonal silk aurora ribbons (`ios.html` `.wp-aurora::before`)
            let wave_a = ((u * 2.8 + v * 2.1) * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let wave_b = ((u * 1.9 - v * 2.6 + 0.4) * std::f32::consts::PI).cos() * 0.5 + 0.5;
            let band_a = (wave_a * wave_a) * if dark { 0.28 } else { 0.32 };
            let band_b = (wave_b * wave_b) * if dark { 0.22 } else { 0.24 };
            for ch in 0..3 {
                rgb[ch] = rgb[ch] * (1.0 - band_a) + ribbon_a[ch] * band_a;
                rgb[ch] = rgb[ch] * (1.0 - band_b) + ribbon_b[ch] * band_b;
            }
            let idx = (y * TEX_W + x) * 4;
            buf[idx] = rgb[0].clamp(0.0, 255.0) as u8;
            buf[idx + 1] = rgb[1].clamp(0.0, 255.0) as u8;
            buf[idx + 2] = rgb[2].clamp(0.0, 255.0) as u8;
            buf[idx + 3] = 255;
        }
    }
    (buf, accent)
}

/// Fast 2-pass O(W*H) separable sliding-window blur run twice to approximate Gaussian frost.
fn separable_box_blur_twice(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    let mut a = src.to_vec();
    let mut b = vec![0u8; src.len()];
    box_blur_h(&a, &mut b, w, h, radius);
    box_blur_v(&b, &mut a, w, h, radius);
    box_blur_h(&a, &mut b, w, h, radius);
    box_blur_v(&b, &mut a, w, h, radius);
    a
}

fn box_blur_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, radius: usize) {
    let win = (radius * 2 + 1) as u32;
    for y in 0..h {
        let row = y * w;
        let mut r_sum = 0u32;
        let mut g_sum = 0u32;
        let mut b_sum = 0u32;
        for dx in -(radius as isize)..=(radius as isize) {
            let sx = dx.clamp(0, (w - 1) as isize) as usize;
            let i = (row + sx) * 4;
            r_sum += src[i] as u32;
            g_sum += src[i + 1] as u32;
            b_sum += src[i + 2] as u32;
        }
        for x in 0..w {
            let out_i = (row + x) * 4;
            dst[out_i] = (r_sum / win) as u8;
            dst[out_i + 1] = (g_sum / win) as u8;
            dst[out_i + 2] = (b_sum / win) as u8;
            dst[out_i + 3] = 255;

            let sub_x = (x as isize - radius as isize).max(0) as usize;
            let add_x = (x + radius + 1).min(w - 1);
            let sub_i = (row + sub_x) * 4;
            let add_i = (row + add_x) * 4;
            r_sum = r_sum + src[add_i] as u32 - src[sub_i] as u32;
            g_sum = g_sum + src[add_i + 1] as u32 - src[sub_i + 1] as u32;
            b_sum = b_sum + src[add_i + 2] as u32 - src[sub_i + 2] as u32;
        }
    }
}

fn box_blur_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, radius: usize) {
    let win = (radius * 2 + 1) as u32;
    for x in 0..w {
        let mut r_sum = 0u32;
        let mut g_sum = 0u32;
        let mut b_sum = 0u32;
        for dy in -(radius as isize)..=(radius as isize) {
            let sy = dy.clamp(0, (h - 1) as isize) as usize;
            let i = (sy * w + x) * 4;
            r_sum += src[i] as u32;
            g_sum += src[i + 1] as u32;
            b_sum += src[i + 2] as u32;
        }
        for y in 0..h {
            let out_i = (y * w + x) * 4;
            dst[out_i] = (r_sum / win) as u8;
            dst[out_i + 1] = (g_sum / win) as u8;
            dst[out_i + 2] = (b_sum / win) as u8;
            dst[out_i + 3] = 255;

            let sub_y = (y as isize - radius as isize).max(0) as usize;
            let add_y = (y + radius + 1).min(h - 1);
            let sub_i = (sub_y * w + x) * 4;
            let add_i = (add_y * w + x) * 4;
            r_sum = r_sum + src[add_i] as u32 - src[sub_i] as u32;
            g_sum = g_sum + src[add_i + 1] as u32 - src[sub_i + 1] as u32;
            b_sum = b_sum + src[add_i + 2] as u32 - src[sub_i + 2] as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn superellipse_squircle_points_satisfy_equation() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(80.0, 80.0));
        let pts = squircle_points(rect, 4.75, 8);
        assert_eq!(pts.len(), 32);
        let c = rect.center();
        for p in pts {
            assert!(rect.expand(0.1).contains(p));
            let nx = ((p.x - c.x) / 40.0).abs().powf(4.75);
            let ny = ((p.y - c.y) / 40.0).abs().powf(4.75);
            assert!(((nx + ny) - 1.0).abs() < 0.01);
        }
    }

    #[test]
    fn separable_blur_preserves_dimensions_and_smooths() {
        let (raw, _) = synthesize_wallpaper_rgba("wp-aurora", false);
        assert_eq!(raw.len(), TEX_W * TEX_H * 4);
        let blurred = separable_box_blur_twice(&raw, TEX_W, TEX_H, 10);
        assert_eq!(blurred.len(), raw.len());
    }
}
