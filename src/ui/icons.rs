use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::f32::consts::PI;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Smartphone,
    Monitor,
    Wifi,
    Usb,
    Sliders,
    Terminal,
    Sun,
    Moon,
    Play,
    Stop,
    Record,
    Camera,
    Package,
    Upload,
    Refresh,
    Plus,
    Trash,
    Power,
    VolUp,
    VolDown,
    Home,
    Back,
    Recents,
    Rotate,
    Copy,
    Folder,
    Check,
    Warning,
    Unplug,
    Edit,
    Bell,
    GitHub,
    Bookmark,
    Download,
    File,
    Close,
    MinimizeMode,
    ExpandMode,
    GridView,
    ListView,
    Mic,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    ArrowBack,
    Search,
    Bolt,
    Sort,
    AndroidGear,
    AndroidCast,
    AndroidTune,
    AndroidVolume,
    AndroidInfo,
    Lock,
    Unlock,
    Volume,
    VolumeMute,
    Brightness,
    Flashlight,
    Eye,
    Keyboard,
    Pause,
    SkipNext,
    SkipPrev,
    Layers,
    Sparkles,
    Clock,
}

/// Draws a crisp Lucide-style anti-aliased vector icon scaled cleanly into `rect`.
pub fn draw_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let origin = rect.center() - Vec2::splat(s * 0.5);
    let sw = (s * 0.085).clamp(1.3, 2.2);
    let stroke = Stroke::new(sw, color);

    let pt = |x: f32, y: f32| Pos2::new(origin.x + x / 24.0 * s, origin.y + y / 24.0 * s);
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pt(x, y), Vec2::new(w / 24.0 * s, h / 24.0 * s));

    match icon {
        Icon::Smartphone => {
            painter.rect_stroke(r(5.5, 2.5, 13.0, 19.0), CornerRadius::same((s * 0.12) as u8), stroke, StrokeKind::Middle);
            painter.line_segment([pt(10.0, 18.5), pt(14.0, 18.5)], stroke);
        }
        Icon::Monitor => {
            painter.rect_stroke(r(2.5, 4.0, 19.0, 12.5), CornerRadius::same((s * 0.11) as u8), stroke, StrokeKind::Middle);
            painter.line_segment([pt(12.0, 16.5), pt(12.0, 20.0)], stroke);
            painter.line_segment([pt(8.0, 20.0), pt(16.0, 20.0)], stroke);
        }
        Icon::Wifi => {
            draw_arc(painter, pt(12.0, 19.0), s * 0.40, -PI * 0.77, -PI * 0.23, stroke);
            draw_arc(painter, pt(12.0, 19.0), s * 0.26, -PI * 0.75, -PI * 0.25, stroke);
            draw_arc(painter, pt(12.0, 19.0), s * 0.13, -PI * 0.72, -PI * 0.28, stroke);
            painter.circle_filled(pt(12.0, 19.0), sw * 0.85, color);
        }
        Icon::Usb => {
            painter.line_segment([pt(12.0, 4.0), pt(12.0, 19.5)], stroke);
            painter.line_segment([pt(9.5, 6.5), pt(12.0, 4.0)], stroke);
            painter.line_segment([pt(14.5, 6.5), pt(12.0, 4.0)], stroke);
            painter.line_segment([pt(12.0, 14.5), pt(7.5, 11.5)], stroke);
            painter.line_segment([pt(7.5, 11.5), pt(7.5, 9.5)], stroke);
            painter.circle_filled(pt(7.5, 9.0), sw * 0.9, color);
            painter.line_segment([pt(12.0, 12.5), pt(16.5, 10.0)], stroke);
            painter.rect_filled(r(15.2, 8.2, 2.6, 2.6), CornerRadius::same(1), color);
            painter.circle_filled(pt(12.0, 19.5), sw * 1.0, color);
        }
        Icon::Sliders => {
            for &(y, knob_x) in &[(6.0, 9.0), (12.0, 16.0), (18.0, 11.0)] {
                painter.line_segment([pt(3.5, y), pt(knob_x - 2.3, y)], stroke);
                painter.line_segment([pt(knob_x + 2.3, y), pt(20.5, y)], stroke);
                painter.circle_stroke(pt(knob_x, y), s * 0.09, stroke);
            }
        }
        Icon::Terminal => {
            painter.rect_stroke(r(3.0, 4.0, 18.0, 16.0), CornerRadius::same((s * 0.12) as u8), stroke, StrokeKind::Middle);
            painter.line_segment([pt(7.0, 9.5), pt(10.0, 12.0)], stroke);
            painter.line_segment([pt(10.0, 12.0), pt(7.0, 14.5)], stroke);
            painter.line_segment([pt(12.5, 14.5), pt(17.0, 14.5)], stroke);
        }
        Icon::Sun => {
            painter.circle_stroke(pt(12.0, 12.0), s * 0.18, stroke);
            for i in 0..8 {
                let a = (i as f32) * PI / 4.0;
                let p1 = Pos2::new(
                    origin.x + s * (0.5 + a.cos() * 0.30),
                    origin.y + s * (0.5 + a.sin() * 0.30),
                );
                let p2 = Pos2::new(
                    origin.x + s * (0.5 + a.cos() * 0.41),
                    origin.y + s * (0.5 + a.sin() * 0.41),
                );
                painter.line_segment([p1, p2], stroke);
            }
        }
        Icon::Moon => {
            draw_arc(painter, pt(12.5, 12.0), s * 0.34, PI * 0.30, PI * 1.68, stroke);
            draw_arc(painter, pt(16.0, 9.2), s * 0.25, PI * 0.50, PI * 1.18, stroke);
        }
        Icon::Play => {
            let pts = vec![pt(7.5, 5.2), pt(19.0, 12.0), pt(7.5, 18.8)];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Stop => {
            painter.rect_filled(r(6.2, 6.2, 11.6, 11.6), CornerRadius::same((s * 0.12) as u8), color);
        }
        Icon::Record => {
            painter.circle_stroke(pt(12.0, 12.0), s * 0.36, stroke);
            painter.circle_filled(pt(12.0, 12.0), s * 0.17, color);
        }
        Icon::Camera => {
            painter.rect_stroke(r(3.0, 7.0, 18.0, 12.5), CornerRadius::same((s * 0.12) as u8), stroke, StrokeKind::Middle);
            painter.line_segment([pt(8.0, 7.0), pt(9.5, 4.5)], stroke);
            painter.line_segment([pt(9.5, 4.5), pt(14.5, 4.5)], stroke);
            painter.line_segment([pt(14.5, 4.5), pt(16.0, 7.0)], stroke);
            painter.circle_stroke(pt(12.0, 13.2), s * 0.14, stroke);
        }
        Icon::Package => {
            painter.add(Shape::closed_line(
                vec![
                    pt(12.0, 3.0),
                    pt(20.0, 7.5),
                    pt(20.0, 16.5),
                    pt(12.0, 21.0),
                    pt(4.0, 16.5),
                    pt(4.0, 7.5),
                ],
                stroke,
            ));
            painter.line_segment([pt(4.0, 7.5), pt(12.0, 12.0)], stroke);
            painter.line_segment([pt(20.0, 7.5), pt(12.0, 12.0)], stroke);
            painter.line_segment([pt(12.0, 12.0), pt(12.0, 21.0)], stroke);
        }
        Icon::Upload => {
            painter.line_segment([pt(12.0, 15.5), pt(12.0, 4.5)], stroke);
            painter.line_segment([pt(8.0, 8.5), pt(12.0, 4.5)], stroke);
            painter.line_segment([pt(16.0, 8.5), pt(12.0, 4.5)], stroke);
            painter.add(Shape::line(
                vec![pt(4.5, 15.0), pt(4.5, 19.0), pt(19.5, 19.0), pt(19.5, 15.0)],
                stroke,
            ));
        }
        Icon::Refresh => {
            draw_arc(painter, pt(12.0, 12.0), s * 0.33, -PI * 0.2, PI * 1.45, stroke);
            painter.line_segment([pt(16.2, 4.5), pt(19.0, 7.8)], stroke);
            painter.line_segment([pt(19.0, 7.8), pt(15.0, 8.5)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([pt(12.0, 5.0), pt(12.0, 19.0)], stroke);
            painter.line_segment([pt(5.0, 12.0), pt(19.0, 12.0)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([pt(4.5, 6.5), pt(19.5, 6.5)], stroke);
            painter.line_segment([pt(9.0, 6.5), pt(9.5, 4.0)], stroke);
            painter.line_segment([pt(9.5, 4.0), pt(14.5, 4.0)], stroke);
            painter.line_segment([pt(14.5, 4.0), pt(15.0, 6.5)], stroke);
            painter.add(Shape::line(
                vec![pt(6.5, 6.5), pt(7.5, 19.5), pt(16.5, 19.5), pt(17.5, 6.5)],
                stroke,
            ));
            painter.line_segment([pt(10.0, 10.5), pt(10.0, 16.0)], stroke);
            painter.line_segment([pt(14.0, 10.5), pt(14.0, 16.0)], stroke);
        }
        Icon::Power => {
            painter.line_segment([pt(12.0, 3.5), pt(12.0, 11.5)], stroke);
            draw_arc(painter, pt(12.0, 12.5), s * 0.32, -PI * 0.25, PI * 1.25, stroke);
        }
        Icon::VolUp => {
            painter.add(Shape::closed_line(
                vec![pt(4.0, 9.5), pt(8.0, 9.5), pt(12.5, 5.5), pt(12.5, 18.5), pt(8.0, 14.5), pt(4.0, 14.5)],
                stroke,
            ));
            painter.line_segment([pt(15.5, 12.0), pt(20.5, 12.0)], stroke);
            painter.line_segment([pt(18.0, 9.5), pt(18.0, 14.5)], stroke);
        }
        Icon::VolDown => {
            painter.add(Shape::closed_line(
                vec![pt(4.0, 9.5), pt(8.0, 9.5), pt(12.5, 5.5), pt(12.5, 18.5), pt(8.0, 14.5), pt(4.0, 14.5)],
                stroke,
            ));
            painter.line_segment([pt(15.5, 12.0), pt(20.5, 12.0)], stroke);
        }
        Icon::Home => {
            painter.add(Shape::line(
                vec![pt(3.5, 11.0), pt(12.0, 4.0), pt(20.5, 11.0)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(6.0, 9.5), pt(6.0, 19.5), pt(18.0, 19.5), pt(18.0, 9.5)],
                stroke,
            ));
        }
        Icon::Back => {
            painter.line_segment([pt(19.0, 12.0), pt(5.5, 12.0)], stroke);
            painter.line_segment([pt(11.0, 6.5), pt(5.5, 12.0)], stroke);
            painter.line_segment([pt(11.0, 17.5), pt(5.5, 12.0)], stroke);
        }
        Icon::Recents => {
            painter.rect_stroke(r(5.0, 5.0, 14.0, 14.0), CornerRadius::same((s * 0.14) as u8), stroke, StrokeKind::Middle);
        }
        Icon::Rotate => {
            painter.rect_stroke(r(5.5, 7.5, 9.0, 12.5), CornerRadius::same((s * 0.10) as u8), stroke, StrokeKind::Middle);
            draw_arc(painter, pt(13.0, 11.5), s * 0.30, -PI * 0.55, PI * 0.05, stroke);
            painter.line_segment([pt(18.5, 8.8), pt(20.2, 11.8)], stroke);
            painter.line_segment([pt(20.2, 11.8), pt(17.2, 11.8)], stroke);
        }
        Icon::Copy => {
            painter.rect_stroke(r(8.5, 8.5, 11.0, 11.5), CornerRadius::same((s * 0.10) as u8), stroke, StrokeKind::Middle);
            painter.add(Shape::line(
                vec![pt(15.5, 8.5), pt(15.5, 4.5), pt(4.5, 4.5), pt(4.5, 15.5), pt(8.5, 15.5)],
                stroke,
            ));
        }
        Icon::Folder => {
            painter.add(Shape::closed_line(
                vec![
                    pt(3.5, 6.0),
                    pt(9.5, 6.0),
                    pt(11.5, 8.5),
                    pt(20.5, 8.5),
                    pt(20.5, 19.0),
                    pt(3.5, 19.0),
                ],
                stroke,
            ));
        }
        Icon::Check => {
            painter.add(Shape::line(vec![pt(5.0, 12.5), pt(9.8, 17.2), pt(19.2, 7.2)], stroke));
        }
        Icon::Warning => {
            painter.add(Shape::closed_line(
                vec![pt(12.0, 3.8), pt(20.8, 19.5), pt(3.2, 19.5)],
                stroke,
            ));
            painter.line_segment([pt(12.0, 9.8), pt(12.0, 14.2)], stroke);
            painter.circle_filled(pt(12.0, 16.8), sw * 0.75, color);
        }
        Icon::Unplug => {
            painter.line_segment([pt(5.0, 19.0), pt(9.0, 15.0)], stroke);
            painter.line_segment([pt(15.0, 9.0), pt(19.0, 5.0)], stroke);
            painter.line_segment([pt(8.0, 11.0), pt(13.0, 16.0)], stroke);
            painter.line_segment([pt(11.0, 8.0), pt(16.0, 13.0)], stroke);
        }
        Icon::Edit => {
            painter.add(Shape::closed_line(
                vec![pt(15.5, 4.5), pt(19.5, 8.5), pt(8.5, 19.5), pt(4.5, 19.5), pt(4.5, 15.5)],
                stroke,
            ));
        }
        Icon::Bell => {
            draw_arc(painter, pt(12.0, 10.5), s * 0.26, -PI, 0.0, stroke);
            painter.line_segment([pt(5.8, 10.5), pt(5.0, 16.5)], stroke);
            painter.line_segment([pt(18.2, 10.5), pt(19.0, 16.5)], stroke);
            painter.line_segment([pt(4.0, 16.5), pt(20.0, 16.5)], stroke);
            painter.line_segment([pt(10.5, 19.5), pt(13.5, 19.5)], stroke);
        }
        Icon::GitHub => {
            // Minimalist Octocat mark
            painter.circle_stroke(pt(12.0, 11.5), s * 0.34, stroke);
            // Cat ears
            painter.add(Shape::line(vec![pt(6.2, 7.6), pt(5.5, 4.0), pt(9.0, 5.4)], stroke));
            painter.add(Shape::line(vec![pt(17.8, 7.6), pt(18.5, 4.0), pt(15.0, 5.4)], stroke));
            // Subtle tail / base
            painter.line_segment([pt(9.5, 19.5), pt(9.5, 21.5)], stroke);
            painter.line_segment([pt(14.5, 19.5), pt(14.5, 21.5)], stroke);
            painter.add(Shape::line(vec![pt(5.0, 17.5), pt(7.0, 19.5), pt(9.5, 19.5)], stroke));
        }
        Icon::Bookmark => {
            painter.add(Shape::closed_line(
                vec![
                    pt(6.0, 3.8),
                    pt(18.0, 3.8),
                    pt(18.0, 20.5),
                    pt(12.0, 16.2),
                    pt(6.0, 20.5),
                ],
                stroke,
            ));
        }
        Icon::Download => {
            painter.line_segment([pt(12.0, 4.5), pt(12.0, 15.5)], stroke);
            painter.line_segment([pt(8.0, 11.5), pt(12.0, 15.5)], stroke);
            painter.line_segment([pt(16.0, 11.5), pt(12.0, 15.5)], stroke);
            painter.add(Shape::line(
                vec![pt(4.5, 15.0), pt(4.5, 19.0), pt(19.5, 19.0), pt(19.5, 15.0)],
                stroke,
            ));
        }
        Icon::File => {
            painter.add(Shape::closed_line(
                vec![
                    pt(6.0, 3.5),
                    pt(14.0, 3.5),
                    pt(18.5, 8.0),
                    pt(18.5, 20.5),
                    pt(6.0, 20.5),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(14.0, 3.5), pt(14.0, 8.0), pt(18.5, 8.0)],
                stroke,
            ));
        }
        Icon::Close => {
            painter.line_segment([pt(6.5, 6.5), pt(17.5, 17.5)], stroke);
            painter.line_segment([pt(17.5, 6.5), pt(6.5, 17.5)], stroke);
        }
        Icon::MinimizeMode => {
            // Inward diagonal arrows (collapse to Mini Mode)
            painter.line_segment([pt(4.0, 20.0), pt(10.0, 14.0)], stroke);
            painter.add(Shape::line(vec![pt(5.0, 14.0), pt(10.0, 14.0), pt(10.0, 19.0)], stroke));
            painter.line_segment([pt(20.0, 4.0), pt(14.0, 10.0)], stroke);
            painter.add(Shape::line(vec![pt(19.0, 10.0), pt(14.0, 10.0), pt(14.0, 5.0)], stroke));
        }
        Icon::ExpandMode => {
            // Outward diagonal arrows (expand to Full Mode)
            painter.line_segment([pt(14.5, 9.5), pt(20.0, 4.0)], stroke);
            painter.add(Shape::line(vec![pt(15.0, 4.0), pt(20.0, 4.0), pt(20.0, 9.0)], stroke));
            painter.line_segment([pt(9.5, 14.5), pt(4.0, 20.0)], stroke);
            painter.add(Shape::line(vec![pt(9.0, 20.0), pt(4.0, 20.0), pt(4.0, 15.0)], stroke));
        }
        Icon::GridView => {
            let rad = CornerRadius::same((s * 0.08) as u8);
            painter.rect_stroke(r(3.5, 3.5, 7.0, 7.0), rad, stroke, StrokeKind::Middle);
            painter.rect_stroke(r(13.5, 3.5, 7.0, 7.0), rad, stroke, StrokeKind::Middle);
            painter.rect_stroke(r(3.5, 13.5, 7.0, 7.0), rad, stroke, StrokeKind::Middle);
            painter.rect_stroke(r(13.5, 13.5, 7.0, 7.0), rad, stroke, StrokeKind::Middle);
        }
        Icon::ListView => {
            for &y in &[6.5, 12.0, 17.5] {
                painter.circle_filled(pt(4.8, y), sw * 0.75, color);
                painter.line_segment([pt(8.5, y), pt(20.0, y)], stroke);
            }
        }
        Icon::Mic => {
            painter.rect_stroke(r(9.0, 3.0, 6.0, 10.0), CornerRadius::same((s * 0.14) as u8), stroke, StrokeKind::Middle);
            draw_arc(painter, pt(12.0, 11.5), s * 0.27, 0.0, PI, stroke);
            painter.line_segment([pt(12.0, 18.0), pt(12.0, 21.0)], stroke);
            painter.line_segment([pt(8.5, 21.0), pt(15.5, 21.0)], stroke);
        }
        Icon::ChevronDown => {
            painter.add(Shape::line(vec![pt(6.0, 9.0), pt(12.0, 15.0), pt(18.0, 9.0)], stroke));
        }
        Icon::ChevronUp => {
            painter.add(Shape::line(vec![pt(6.0, 15.0), pt(12.0, 9.0), pt(18.0, 15.0)], stroke));
        }
        Icon::Search => {
            painter.circle_stroke(pt(10.8, 10.8), s * 0.27, stroke);
            painter.line_segment([pt(15.6, 15.6), pt(20.2, 20.2)], stroke);
        }
        Icon::Bolt => {
            painter.add(Shape::line(
                vec![pt(13.5, 3.0), pt(6.5, 13.0), pt(12.0, 13.0), pt(10.5, 21.0), pt(17.5, 11.0), pt(12.0, 11.0)],
                stroke,
            ));
        }
        Icon::ChevronRight => {
            painter.add(Shape::line(vec![pt(9.0, 6.0), pt(15.0, 12.0), pt(9.0, 18.0)], stroke));
        }
        Icon::ArrowBack => {
            painter.line_segment([pt(19.0, 12.0), pt(5.5, 12.0)], stroke);
            painter.add(Shape::line(vec![pt(11.5, 6.0), pt(5.5, 12.0), pt(11.5, 18.0)], stroke));
        }
        Icon::Sort => {
            painter.line_segment([pt(4.0, 7.0), pt(20.0, 7.0)], stroke);
            painter.line_segment([pt(4.0, 12.0), pt(15.0, 12.0)], stroke);
            painter.line_segment([pt(4.0, 17.0), pt(10.0, 17.0)], stroke);
        }
        // Native Android Material 6-tooth Settings Gear (solid Material style)
        Icon::AndroidGear => {
            let c = pt(12.0, 12.0);
            let outer_r = s * 0.36;
            let tooth_len = s * 0.16;
            let tooth_w = (s * 0.14).max(2.2);
            // 6 distinct evenly spaced teeth (classic Android Material Settings gear)
            for i in 0..6 {
                let a = (i as f32) * PI / 3.0;
                let p1 = Pos2::new(c.x + a.cos() * (outer_r - tooth_len * 0.5), c.y + a.sin() * (outer_r - tooth_len * 0.5));
                let p2 = Pos2::new(c.x + a.cos() * (outer_r + tooth_len * 0.55), c.y + a.sin() * (outer_r + tooth_len * 0.55));
                painter.line_segment([p1, p2], Stroke::new(tooth_w, color));
            }
            painter.circle_stroke(c, s * 0.24, Stroke::new((s * 0.13).max(2.0), color));
        }
        // Native Android Material Cast / Virtual Display icon (screen + bottom-left broadcast waves)
        Icon::AndroidCast => {
            painter.add(Shape::line(
                vec![pt(3.0, 9.0), pt(3.0, 5.5), pt(21.0, 5.5), pt(21.0, 18.5), pt(14.0, 18.5)],
                stroke,
            ));
            painter.circle_filled(pt(4.2, 18.0), (s * 0.065).max(1.3), color);
            draw_arc(painter, pt(3.5, 18.5), s * 0.17, -PI * 0.5, 0.0, stroke);
            draw_arc(painter, pt(3.5, 18.5), s * 0.30, -PI * 0.5, 0.0, stroke);
        }
        // Native Android Material Tune / Display Quality icon
        Icon::AndroidTune => {
            for &(y, kx) in &[(6.5, 15.0), (12.0, 8.5), (17.5, 14.5)] {
                painter.line_segment([pt(3.5, y), pt(kx - 2.4, y)], stroke);
                painter.line_segment([pt(kx + 2.4, y), pt(20.5, y)], stroke);
                painter.circle_filled(pt(kx, y), (s * 0.095).max(1.8), color);
            }
        }
        // Native Android Material Volume / Sound speaker + arcs
        Icon::AndroidVolume => {
            painter.add(Shape::convex_polygon(
                vec![pt(3.5, 9.2), pt(7.8, 9.2), pt(12.2, 5.2), pt(12.2, 18.8), pt(7.8, 14.8), pt(3.5, 14.8)],
                color,
                Stroke::NONE,
            ));
            draw_arc(painter, pt(13.2, 12.0), s * 0.15, -PI * 0.34, PI * 0.34, stroke);
            draw_arc(painter, pt(13.2, 12.0), s * 0.28, -PI * 0.38, PI * 0.38, stroke);
        }
        // Native Android Material Info circle (i)
        Icon::AndroidInfo => {
            painter.circle_stroke(pt(12.0, 12.0), s * 0.38, stroke);
            painter.circle_filled(pt(12.0, 8.2), (s * 0.055).max(1.2), color);
            painter.line_segment([pt(12.0, 11.0), pt(12.0, 16.5)], Stroke::new((sw * 1.15).max(1.6), color));
        }
        Icon::Lock => {
            painter.rect_stroke(r(5.0, 10.5, 14.0, 10.0), CornerRadius::same((s * 0.14) as u8), stroke, StrokeKind::Middle);
            draw_arc(painter, pt(12.0, 10.5), s * 0.18, PI, 0.0, stroke);
            painter.line_segment([pt(7.7, 8.5), pt(7.7, 10.5)], stroke);
            painter.line_segment([pt(16.3, 8.5), pt(16.3, 10.5)], stroke);
        }
        Icon::Unlock => {
            painter.rect_stroke(r(5.0, 10.5, 14.0, 10.0), CornerRadius::same((s * 0.14) as u8), stroke, StrokeKind::Middle);
            draw_arc(painter, pt(12.0, 9.8), s * 0.18, PI, -0.25, stroke);
            painter.line_segment([pt(7.7, 8.2), pt(7.7, 10.5)], stroke);
        }
        Icon::Volume => {
            painter.add(Shape::convex_polygon(
                vec![pt(3.5, 9.2), pt(7.8, 9.2), pt(12.2, 5.2), pt(12.2, 18.8), pt(7.8, 14.8), pt(3.5, 14.8)],
                color,
                Stroke::NONE,
            ));
            draw_arc(painter, pt(13.2, 12.0), s * 0.15, -PI * 0.34, PI * 0.34, stroke);
            draw_arc(painter, pt(13.2, 12.0), s * 0.28, -PI * 0.38, PI * 0.38, stroke);
        }
        Icon::VolumeMute => {
            painter.add(Shape::convex_polygon(
                vec![pt(3.5, 9.2), pt(7.5, 9.2), pt(11.8, 5.4), pt(11.8, 18.6), pt(7.5, 14.8), pt(3.5, 14.8)],
                color,
                Stroke::NONE,
            ));
            painter.line_segment([pt(15.0, 9.0), pt(20.5, 15.0)], stroke);
            painter.line_segment([pt(20.5, 9.0), pt(15.0, 15.0)], stroke);
        }
        Icon::Brightness => {
            painter.circle_filled(pt(12.0, 12.0), s * 0.17, color);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let (sa, ca) = a.sin_cos();
                painter.line_segment(
                    [pt(12.0 + ca * 6.5, 12.0 + sa * 6.5), pt(12.0 + ca * 9.5, 12.0 + sa * 9.5)],
                    stroke,
                );
            }
        }
        Icon::Flashlight => {
            painter.add(Shape::convex_polygon(
                vec![pt(7.0, 4.0), pt(17.0, 4.0), pt(15.2, 8.8), pt(8.8, 8.8)],
                Color32::TRANSPARENT,
                stroke,
            ));
            painter.rect_stroke(r(9.0, 8.8, 6.0, 11.5), CornerRadius::same((s * 0.08) as u8), stroke, StrokeKind::Middle);
            painter.circle_filled(pt(12.0, 13.5), (s * 0.06).max(1.2), color);
        }
        Icon::Eye => {
            draw_arc(painter, pt(12.0, 14.5), s * 0.34, -PI * 0.82, -PI * 0.18, stroke);
            draw_arc(painter, pt(12.0, 9.5), s * 0.34, PI * 0.18, PI * 0.82, stroke);
            painter.circle_stroke(pt(12.0, 12.0), s * 0.13, stroke);
        }
        Icon::Keyboard => {
            painter.rect_stroke(r(2.8, 5.8, 18.4, 12.4), CornerRadius::same((s * 0.12) as u8), stroke, StrokeKind::Middle);
            for x in [6.5, 10.0, 14.0, 17.5] {
                painter.circle_filled(pt(x, 10.0), (s * 0.04).max(1.0), color);
            }
            painter.line_segment([pt(7.2, 14.8), pt(16.8, 14.8)], stroke);
        }
        Icon::Pause => {
            painter.rect_filled(r(6.2, 5.2, 3.8, 13.6), CornerRadius::same((s * 0.06) as u8), color);
            painter.rect_filled(r(14.0, 5.2, 3.8, 13.6), CornerRadius::same((s * 0.06) as u8), color);
        }
        Icon::SkipNext => {
            painter.add(Shape::convex_polygon(
                vec![pt(5.0, 5.5), pt(14.5, 12.0), pt(5.0, 18.5)],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(r(16.5, 5.8, 2.6, 12.4), CornerRadius::same(1), color);
        }
        Icon::SkipPrev => {
            painter.add(Shape::convex_polygon(
                vec![pt(19.0, 5.5), pt(9.5, 12.0), pt(19.0, 18.5)],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(r(4.9, 5.8, 2.6, 12.4), CornerRadius::same(1), color);
        }
        Icon::Layers => {
            painter.line_segment([pt(12.0, 4.0), pt(20.5, 8.5)], stroke);
            painter.line_segment([pt(20.5, 8.5), pt(12.0, 13.0)], stroke);
            painter.line_segment([pt(12.0, 13.0), pt(3.5, 8.5)], stroke);
            painter.line_segment([pt(3.5, 8.5), pt(12.0, 4.0)], stroke);
            painter.line_segment([pt(4.0, 13.0), pt(12.0, 17.2)], stroke);
            painter.line_segment([pt(12.0, 17.2), pt(20.0, 13.0)], stroke);
            painter.line_segment([pt(4.0, 16.8), pt(12.0, 20.8)], stroke);
            painter.line_segment([pt(12.0, 20.8), pt(20.0, 16.8)], stroke);
        }
        Icon::Sparkles => {
            painter.line_segment([pt(12.0, 3.2), pt(12.0, 20.8)], stroke);
            painter.line_segment([pt(3.2, 12.0), pt(20.8, 12.0)], stroke);
            painter.line_segment([pt(6.2, 6.2), pt(17.8, 17.8)], stroke);
            painter.line_segment([pt(17.8, 6.2), pt(6.2, 17.8)], stroke);
        }
        Icon::Clock => {
            painter.circle_stroke(pt(12.0, 12.0), s * 0.38, stroke);
            painter.line_segment([pt(12.0, 7.2), pt(12.0, 12.0)], stroke);
            painter.line_segment([pt(12.0, 12.0), pt(15.6, 14.0)], stroke);
        }
    }
}

/// Draws a crisp continuous superellipse app icon for `投屏设置` (Desk Settings) inside `rect`.
pub fn draw_android_settings_app_icon(painter: &egui::Painter, rect: Rect) {
    let top_col = Color32::from_rgb(0x63, 0x70, 0x85);
    let bot_col = Color32::from_rgb(0x3A, 0x42, 0x52);
    crate::ui::liquid_glass::draw_squircle_filled(painter, rect, bot_col, 4.75);
    let inner = rect.shrink(1.5);
    let top_half = Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.center().y + 2.0));
    let r = (inner.width() * 0.22).round() as u8;
    painter.rect_filled(
        top_half,
        CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        },
        Color32::from_rgba_unmultiplied(top_col.r(), top_col.g(), top_col.b(), 140),
    );
    painter.circle_filled(
        rect.center(),
        rect.width() * 0.34,
        Color32::from_rgba_unmultiplied(255, 255, 255, 26),
    );
    let gear_rect = Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.60));
    draw_icon(painter, gear_rect, Icon::AndroidGear, Color32::WHITE);
}

#[allow(dead_code)]
/// Draws the minimalist Scrcpy Desk brand emblem inside `rect`.
pub fn draw_brand_emblem(painter: &egui::Painter, rect: Rect, accent: Color32) {
    let r = (rect.width() * 0.24) as u8;
    painter.rect_filled(rect, CornerRadius::same(r), accent);

    let s = rect.width();
    let origin = rect.min;
    let white = Color32::WHITE;
    let soft_white = Color32::from_rgba_unmultiplied(255, 255, 255, 185);
    let sw = (s * 0.075).max(1.4);

    // Outer display frame
    let display_rect = Rect::from_min_size(
        Pos2::new(origin.x + s * 0.19, origin.y + s * 0.22),
        Vec2::new(s * 0.44, s * 0.56),
    );
    painter.rect_stroke(
        display_rect,
        CornerRadius::same((s * 0.10) as u8),
        Stroke::new(sw, white),
        StrokeKind::Middle,
    );

    // Floating mirrored screen card overlapping on right
    let mirror_rect = Rect::from_min_size(
        Pos2::new(origin.x + s * 0.47, origin.y + s * 0.30),
        Vec2::new(s * 0.34, s * 0.42),
    );
    painter.rect_filled(mirror_rect, CornerRadius::same((s * 0.08) as u8), soft_white);
    painter.rect_stroke(
        mirror_rect,
        CornerRadius::same((s * 0.08) as u8),
        Stroke::new(sw * 0.85, accent),
        StrokeKind::Outside,
    );
}

fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    stroke: Stroke,
) {
    let steps = 18;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let angle = start_angle + (end_angle - start_angle) * t;
            Pos2::new(center.x + radius * angle.cos(), center.y + radius * angle.sin())
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}
