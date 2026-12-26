//! 22 Live Editable Vector Shapes rendered with anti-aliased tiny-skia.

use crate::buffer::PixelBuffer;
use crate::color::Rgba;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, StrokeDash,
    Transform,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Curve,
    Rectangle,
    RoundedRect,
    Ellipse,
    Triangle,
    RightTriangle,
    Diamond,
    Pentagon,
    Hexagon,
    ArrowRight,
    ArrowLeft,
    ArrowUp,
    ArrowDown,
    Star4,
    Star5,
    Star6,
    CalloutRect,
    CalloutOval,
    Heart,
    Lightning,
    Polygon,
}

impl ShapeKind {
    pub const ALL: &'static [ShapeKind] = &[
        ShapeKind::Line,
        ShapeKind::Curve,
        ShapeKind::Rectangle,
        ShapeKind::RoundedRect,
        ShapeKind::Ellipse,
        ShapeKind::Triangle,
        ShapeKind::RightTriangle,
        ShapeKind::Diamond,
        ShapeKind::Pentagon,
        ShapeKind::Hexagon,
        ShapeKind::ArrowRight,
        ShapeKind::ArrowLeft,
        ShapeKind::ArrowUp,
        ShapeKind::ArrowDown,
        ShapeKind::Star4,
        ShapeKind::Star5,
        ShapeKind::Star6,
        ShapeKind::CalloutRect,
        ShapeKind::CalloutOval,
        ShapeKind::Heart,
        ShapeKind::Lightning,
        ShapeKind::Polygon,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineStyle {
    None,
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillStyle {
    None,
    Solid,
}

#[derive(Debug, Clone)]
pub struct LiveShape {
    pub kind: ShapeKind,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// Optional quadratic/cubic control point for `ShapeKind::Curve`.
    pub ctrl_x: Option<f32>,
    pub ctrl_y: Option<f32>,
    /// Optional vertices for `ShapeKind::Polygon`.
    pub points: Vec<(f32, f32)>,
    pub rotation_deg: f32,
    pub stroke_width: f32,
    pub outline_style: OutlineStyle,
    pub fill_style: FillStyle,
    pub outline_color: Rgba,
    pub fill_color: Rgba,
}

impl LiveShape {
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        if self.kind == ShapeKind::Polygon && !self.points.is_empty() {
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = f32::MIN;
            let mut max_y = f32::MIN;
            for &(px, py) in &self.points {
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px);
                max_y = max_y.max(py);
            }
            return (min_x, min_y, max_x, max_y);
        }
        (
            self.x0.min(self.x1),
            self.y0.min(self.y1),
            self.x0.max(self.x1),
            self.y0.max(self.y1),
        )
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.x0 += dx;
        self.y0 += dy;
        self.x1 += dx;
        self.y1 += dy;
        if let Some(cx) = self.ctrl_x.as_mut() {
            *cx += dx;
        }
        if let Some(cy) = self.ctrl_y.as_mut() {
            *cy += dy;
        }
        for p in &mut self.points {
            p.0 += dx;
            p.1 += dy;
        }
    }

    pub fn build_path(&self) -> Option<Path> {
        let mut pb = PathBuilder::new();
        let (lx, ty, rx, by) = self.bounds();
        let w = (rx - lx).max(1.0);
        let h = (by - ty).max(1.0);
        let cx = (lx + rx) * 0.5;
        let cy = (ty + by) * 0.5;

        match self.kind {
            ShapeKind::Line => {
                pb.move_to(self.x0, self.y0);
                pb.line_to(self.x1, self.y1);
            }
            ShapeKind::Curve => {
                pb.move_to(self.x0, self.y0);
                let mx = self.ctrl_x.unwrap_or((self.x0 + self.x1) * 0.5);
                let my = self.ctrl_y.unwrap_or((self.y0 + self.y1) * 0.5);
                pb.quad_to(mx, my, self.x1, self.y1);
            }
            ShapeKind::Rectangle => {
                if let Some(r) = tiny_skia::Rect::from_ltrb(lx, ty, rx.max(lx + 1.0), by.max(ty + 1.0)) {
                    pb.push_rect(r);
                }
            }
            ShapeKind::RoundedRect => {
                let rad = (w.min(h) * 0.18).min(36.0);
                let k = 0.5522848 * rad;
                pb.move_to(lx + rad, ty);
                pb.line_to(rx - rad, ty);
                pb.cubic_to(rx - rad + k, ty, rx, ty + rad - k, rx, ty + rad);
                pb.line_to(rx, by - rad);
                pb.cubic_to(rx, by - rad + k, rx - rad + k, by, rx - rad, by);
                pb.line_to(lx + rad, by);
                pb.cubic_to(lx + rad - k, by, lx, by - rad + k, lx, by - rad);
                pb.line_to(lx, ty + rad);
                pb.cubic_to(lx, ty + rad - k, lx + rad - k, ty, lx + rad, ty);
                pb.close();
            }
            ShapeKind::Ellipse => {
                if let Some(r) = tiny_skia::Rect::from_ltrb(lx, ty, rx.max(lx + 1.0), by.max(ty + 1.0)) {
                    pb.push_oval(r);
                }
            }
            ShapeKind::Triangle => {
                pb.move_to(cx, ty);
                pb.line_to(rx, by);
                pb.line_to(lx, by);
                pb.close();
            }
            ShapeKind::RightTriangle => {
                pb.move_to(lx, ty);
                pb.line_to(rx, by);
                pb.line_to(lx, by);
                pb.close();
            }
            ShapeKind::Diamond => {
                pb.move_to(cx, ty);
                pb.line_to(rx, cy);
                pb.line_to(cx, by);
                pb.line_to(lx, cy);
                pb.close();
            }
            ShapeKind::Pentagon => push_regular_polygon(&mut pb, cx, cy, w * 0.5, h * 0.5, 5, -std::f32::consts::FRAC_PI_2),
            ShapeKind::Hexagon => push_regular_polygon(&mut pb, cx, cy, w * 0.5, h * 0.5, 6, -std::f32::consts::FRAC_PI_2),
            ShapeKind::ArrowRight => {
                let shaft_t = ty + h * 0.28;
                let shaft_b = by - h * 0.28;
                let head_x = lx + w * 0.56;
                pb.move_to(lx, shaft_t);
                pb.line_to(head_x, shaft_t);
                pb.line_to(head_x, ty);
                pb.line_to(rx, cy);
                pb.line_to(head_x, by);
                pb.line_to(head_x, shaft_b);
                pb.line_to(lx, shaft_b);
                pb.close();
            }
            ShapeKind::ArrowLeft => {
                let shaft_t = ty + h * 0.28;
                let shaft_b = by - h * 0.28;
                let head_x = rx - w * 0.56;
                pb.move_to(rx, shaft_t);
                pb.line_to(head_x, shaft_t);
                pb.line_to(head_x, ty);
                pb.line_to(lx, cy);
                pb.line_to(head_x, by);
                pb.line_to(head_x, shaft_b);
                pb.line_to(rx, shaft_b);
                pb.close();
            }
            ShapeKind::ArrowUp => {
                let shaft_l = lx + w * 0.28;
                let shaft_r = rx - w * 0.28;
                let head_y = by - h * 0.56;
                pb.move_to(shaft_l, by);
                pb.line_to(shaft_l, head_y);
                pb.line_to(lx, head_y);
                pb.line_to(cx, ty);
                pb.line_to(rx, head_y);
                pb.line_to(shaft_r, head_y);
                pb.line_to(shaft_r, by);
                pb.close();
            }
            ShapeKind::ArrowDown => {
                let shaft_l = lx + w * 0.28;
                let shaft_r = rx - w * 0.28;
                let head_y = ty + h * 0.56;
                pb.move_to(shaft_l, ty);
                pb.line_to(shaft_l, head_y);
                pb.line_to(lx, head_y);
                pb.line_to(cx, by);
                pb.line_to(rx, head_y);
                pb.line_to(shaft_r, head_y);
                pb.line_to(shaft_r, ty);
                pb.close();
            }
            ShapeKind::Star4 => push_star(&mut pb, cx, cy, w * 0.5, h * 0.5, 4, 0.40),
            ShapeKind::Star5 => push_star(&mut pb, cx, cy, w * 0.5, h * 0.5, 5, 0.39),
            ShapeKind::Star6 => push_star(&mut pb, cx, cy, w * 0.5, h * 0.5, 6, 0.50),
            ShapeKind::CalloutRect => {
                let body_b = ty + h * 0.76;
                let rad = (w.min(h * 0.76) * 0.14).min(20.0);
                pb.move_to(lx + rad, ty);
                pb.line_to(rx - rad, ty);
                pb.quad_to(rx, ty, rx, ty + rad);
                pb.line_to(rx, body_b - rad);
                pb.quad_to(rx, body_b, rx - rad, body_b);
                pb.line_to(lx + w * 0.42, body_b);
                pb.line_to(lx + w * 0.20, by);
                pb.line_to(lx + w * 0.25, body_b);
                pb.line_to(lx + rad, body_b);
                pb.quad_to(lx, body_b, lx, body_b - rad);
                pb.line_to(lx, ty + rad);
                pb.quad_to(lx, ty, lx + rad, ty);
                pb.close();
            }
            ShapeKind::CalloutOval => {
                let body_h = h * 0.78;
                let cy_b = ty + body_h * 0.5;
                let rx_b = w * 0.5;
                let ry_b = body_h * 0.5;
                let steps = 40;
                for i in 0..=steps {
                    let ang = (i as f32 / steps as f32) * std::f32::consts::TAU;
                    let px = cx + ang.cos() * rx_b;
                    let py = cy_b + ang.sin() * ry_b;
                    if i == 0 {
                        pb.move_to(px, py);
                    } else if i == 14 {
                        pb.line_to(lx + w * 0.18, by);
                        pb.line_to(px, py);
                    } else {
                        pb.line_to(px, py);
                    }
                }
                pb.close();
            }
            ShapeKind::Heart => {
                pb.move_to(cx, by);
                pb.cubic_to(lx - w * 0.05, ty + h * 0.62, lx, ty + h * 0.05, lx + w * 0.27, ty + h * 0.06);
                pb.cubic_to(lx + w * 0.42, ty + h * 0.06, cx, ty + h * 0.22, cx, ty + h * 0.30);
                pb.cubic_to(cx, ty + h * 0.22, rx - w * 0.42, ty + h * 0.06, rx - w * 0.27, ty + h * 0.06);
                pb.cubic_to(rx, ty + h * 0.05, rx + w * 0.05, ty + h * 0.62, cx, by);
                pb.close();
            }
            ShapeKind::Lightning => {
                pb.move_to(lx + w * 0.42, ty);
                pb.line_to(lx + w * 0.80, ty);
                pb.line_to(lx + w * 0.54, ty + h * 0.42);
                pb.line_to(rx, ty + h * 0.42);
                pb.line_to(lx + w * 0.26, by);
                pb.line_to(lx + w * 0.44, ty + h * 0.54);
                pb.line_to(lx, ty + h * 0.54);
                pb.close();
            }
            ShapeKind::Polygon => {
                if self.points.len() < 2 {
                    return None;
                }
                pb.move_to(self.points[0].0, self.points[0].1);
                for &(px, py) in &self.points[1..] {
                    pb.line_to(px, py);
                }
                if self.points.len() >= 3 {
                    pb.close();
                }
            }
        }
        pb.finish()
    }

    /// Rasterize this shape onto a straight-RGBA PixelBuffer.
    pub fn render_into(&self, target: &mut PixelBuffer) {
        let Some(path) = self.build_path() else {
            return;
        };
        let Some(mut pixmap) = Pixmap::new(target.width, target.height) else {
            return;
        };
        let (lx, ty, rx, by) = self.bounds();
        let cx = (lx + rx) * 0.5;
        let cy = (ty + by) * 0.5;
        let transform = if self.rotation_deg.abs() > 0.01 {
            Transform::from_translate(-cx, -cy)
                .post_rotate(self.rotation_deg)
                .post_translate(cx, cy)
        } else {
            Transform::identity()
        };

        let is_closed = !matches!(self.kind, ShapeKind::Line | ShapeKind::Curve);
        if is_closed && self.fill_style == FillStyle::Solid && self.fill_color.a > 0 {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(
                self.fill_color.r,
                self.fill_color.g,
                self.fill_color.b,
                self.fill_color.a,
            ));
            paint.anti_alias = true;
            pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
        }

        if self.outline_style != OutlineStyle::None && self.outline_color.a > 0 {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(
                self.outline_color.r,
                self.outline_color.g,
                self.outline_color.b,
                self.outline_color.a,
            ));
            paint.anti_alias = true;
            let sw = self.stroke_width.clamp(1.0, 200.0);
            let dash = match self.outline_style {
                OutlineStyle::Dashed => StrokeDash::new(vec![sw * 3.0, sw * 2.0], 0.0),
                OutlineStyle::Dotted => StrokeDash::new(vec![sw, sw * 1.8], 0.0),
                _ => None,
            };
            let stroke = Stroke {
                width: sw,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                dash,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, transform, None);
        }

        // Un-premultiply tiny-skia pixmap and composite over target
        let raw = pixmap.data();
        for y in 0..target.height {
            for x in 0..target.width {
                let idx = ((y as usize) * (target.width as usize) + (x as usize)) * 4;
                let a = raw[idx + 3];
                if a == 0 {
                    continue;
                }
                let af = a as f32 / 255.0;
                let r = ((raw[idx] as f32 / af).round()).clamp(0.0, 255.0) as u8;
                let g = ((raw[idx + 1] as f32 / af).round()).clamp(0.0, 255.0) as u8;
                let b = ((raw[idx + 2] as f32 / af).round()).clamp(0.0, 255.0) as u8;
                target.blend_pixel(x, y, Rgba::new(r, g, b, a));
            }
        }
    }
}

fn push_regular_polygon(
    pb: &mut PathBuilder,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    sides: usize,
    start_angle: f32,
) {
    for i in 0..sides {
        let ang = start_angle + (i as f32 / sides as f32) * std::f32::consts::TAU;
        let px = cx + ang.cos() * rx;
        let py = cy + ang.sin() * ry;
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
}

fn push_star(
    pb: &mut PathBuilder,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    points: usize,
    inner_ratio: f32,
) {
    let total = points * 2;
    for i in 0..total {
        let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / total as f32) * std::f32::consts::TAU;
        let scale = if i % 2 == 0 { 1.0 } else { inner_ratio };
        let px = cx + ang.cos() * rx * scale;
        let py = cy + ang.sin() * ry * scale;
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
}
