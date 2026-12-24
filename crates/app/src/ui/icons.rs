//! Crisp, pixel-snapped `egui::Painter` geometric icons (1.5px stroke, 14–16px).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke};

use crate::config::ThemeMode;

const STROKE_WIDTH: f32 = 1.5;

fn snap(p: Pos2) -> Pos2 {
    pos2(p.x.round(), p.y.round())
}

fn arc_points(center: Pos2, radius: f32, start_angle: f32, end_angle: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start_angle + (end_angle - start_angle) * t;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

/// Left arrow (Back).
pub fn paint_arrow_left(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.36).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], s);
    painter.add(Shape::line(
        vec![
            pos2(c.x - 1.0, c.y - r * 0.85),
            pos2(c.x - r, c.y),
            pos2(c.x - 1.0, c.y + r * 0.85),
        ],
        s,
    ));
}

/// Right arrow (Forward).
pub fn paint_arrow_right(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.36).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], s);
    painter.add(Shape::line(
        vec![
            pos2(c.x + 1.0, c.y - r * 0.85),
            pos2(c.x + r, c.y),
            pos2(c.x + 1.0, c.y + r * 0.85),
        ],
        s,
    ));
}

/// Circular reload arrow.
pub fn paint_reload(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.34).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    let pts = arc_points(c, r, -FRAC_PI_2 + 0.35, -FRAC_PI_2 + TAU - 0.55, 16);
    if let Some(&tip) = pts.last() {
        painter.add(Shape::line(pts, s));
        painter.add(Shape::line(
            vec![
                pos2(tip.x - 3.5, tip.y - 1.0),
                tip,
                pos2(tip.x + 0.5, tip.y - 3.8),
            ],
            s,
        ));
    }
}

/// Sidebar panel toggle icon.
pub fn paint_sidebar_toggle(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let half_w = (size * 0.42).round();
    let half_h = (size * 0.34).round();
    let rect = Rect::from_min_max(
        pos2(c.x - half_w, c.y - half_h),
        pos2(c.x + half_w, c.y + half_h),
    );
    let s = Stroke::new(STROKE_WIDTH, color);
    painter.rect_stroke(rect, CornerRadius::same(2), s, egui::StrokeKind::Inside);
    let split_x = (rect.left() + rect.width() * 0.36).round();
    painter.line_segment(
        [pos2(split_x, rect.top() + 1.0), pos2(split_x, rect.bottom() - 1.0)],
        s,
    );
}

/// Compact padlock icon for HTTPS URLs.
pub fn paint_lock(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let s = Stroke::new(STROKE_WIDTH, color);
    let bw = (size * 0.62).round();
    let bh = (size * 0.42).round();
    let body = Rect::from_min_size(pos2(c.x - bw * 0.5, c.y - 0.5), vec2(bw, bh));
    painter.rect_stroke(body, CornerRadius::same(2), s, egui::StrokeKind::Inside);

    let shackle_r = (bw * 0.30).round();
    let shackle = arc_points(pos2(c.x, body.top()), shackle_r, PI, TAU, 10);
    painter.add(Shape::line(shackle, s));
}

/// Crisp globe icon for non-HTTPS / generic live tabs.
pub fn paint_globe(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.38).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    painter.circle_stroke(c, r, s);
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], s);
    painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], s);
}

/// Plus (`+`) icon.
pub fn paint_plus(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.34).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], s);
    painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], s);
}

/// Close (`×`) icon.
pub fn paint_close(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.28).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    painter.line_segment([pos2(c.x - r, c.y - r), pos2(c.x + r, c.y + r)], s);
    painter.line_segment([pos2(c.x - r, c.y + r), pos2(c.x + r, c.y - r)], s);
}

/// Speaker + wave arc icon for tabs playing audio.
pub fn paint_speaker(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let s = Stroke::new(STROKE_WIDTH, color);
    let cone = vec![
        pos2(c.x - 5.0, c.y - 2.0),
        pos2(c.x - 2.5, c.y - 2.0),
        pos2(c.x + 0.5, c.y - 4.5),
        pos2(c.x + 0.5, c.y + 4.5),
        pos2(c.x - 2.5, c.y + 2.0),
        pos2(c.x - 5.0, c.y + 2.0),
        pos2(c.x - 5.0, c.y - 2.0),
    ];
    painter.add(Shape::line(cone, s));
    let wave = arc_points(pos2(c.x + 1.0, c.y), (size * 0.28).round(), -0.75, 0.75, 8);
    painter.add(Shape::line(wave, s));
}

/// Crescent moon icon for discarded tabs or dark mode.
pub fn paint_moon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.34).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    let outer = arc_points(c, r, -FRAC_PI_2 + 0.4, PI + FRAC_PI_2 - 0.1, 12);
    painter.add(Shape::line(outer, s));
    let inner = arc_points(
        pos2(c.x + r * 0.42, c.y - r * 0.22),
        r * 0.75,
        PI * 0.65,
        PI * 1.45,
        8,
    );
    painter.add(Shape::line(inner, s));
}

/// Loading spinner arc.
pub fn paint_spinner(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.34).round();
    let pts = arc_points(c, r, -FRAC_PI_2, PI, 12);
    painter.add(Shape::line(pts, Stroke::new(STROKE_WIDTH, color)));
}

/// Adblock shield icon (checked when enabled, slashed when disabled).
pub fn paint_shield(painter: &Painter, center: Pos2, size: f32, color: Color32, enabled: bool) {
    let c = snap(center);
    let hw = (size * 0.34).round();
    let hh = (size * 0.40).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    let outline = vec![
        pos2(c.x, c.y - hh),
        pos2(c.x + hw, c.y - hh * 0.6),
        pos2(c.x + hw * 0.85, c.y + hh * 0.25),
        pos2(c.x, c.y + hh),
        pos2(c.x - hw * 0.85, c.y + hh * 0.25),
        pos2(c.x - hw, c.y - hh * 0.6),
        pos2(c.x, c.y - hh),
    ];
    painter.add(Shape::line(outline, s));
    if enabled {
        painter.add(Shape::line(
            vec![
                pos2(c.x - 2.2, c.y + 0.2),
                pos2(c.x - 0.3, c.y + 2.2),
                pos2(c.x + 2.6, c.y - 1.8),
            ],
            s,
        ));
    } else {
        painter.line_segment([pos2(c.x - 3.0, c.y - 3.0), pos2(c.x + 3.0, c.y + 3.0)], s);
    }
}

/// Theme icon for PureBlack (half-circle), Dark (moon), or Light (sun).
pub fn paint_theme(painter: &Painter, center: Pos2, size: f32, color: Color32, mode: ThemeMode) {
    let c = snap(center);
    let r = (size * 0.34).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    match mode {
        ThemeMode::PureBlack => {
            painter.circle_stroke(c, r, s);
            let half = arc_points(c, r - 0.5, -FRAC_PI_2, FRAC_PI_2, 10);
            painter.add(Shape::convex_polygon(half, color, Stroke::NONE));
        }
        ThemeMode::Dark => paint_moon(painter, c, size, color),
        ThemeMode::Light => {
            painter.circle_stroke(c, r * 0.58, s);
            for i in 0..8 {
                let a = i as f32 * (TAU / 8.0);
                let p0 = pos2(c.x + r * 0.85 * a.cos(), c.y + r * 0.85 * a.sin());
                let p1 = pos2(c.x + r * 1.15 * a.cos(), c.y + r * 1.15 * a.sin());
                painter.line_segment([p0, p1], s);
            }
        }
    }
}

/// Broom / trim icon for LRU discard pass.
pub fn paint_broom(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let c = snap(center);
    let r = (size * 0.36).round();
    let s = Stroke::new(STROKE_WIDTH, color);
    // Handle
    painter.line_segment([pos2(c.x + r * 0.8, c.y - r * 0.8), pos2(c.x - 0.5, c.y + 0.5)], s);
    // Bristle head
    painter.add(Shape::line(
        vec![
            pos2(c.x - 3.5, c.y - 1.0),
            pos2(c.x + 1.0, c.y + 3.5),
            pos2(c.x - 4.5, c.y + 4.8),
            pos2(c.x - 5.2, c.y + 1.5),
            pos2(c.x - 3.5, c.y - 1.0),
        ],
        s,
    ));
}
