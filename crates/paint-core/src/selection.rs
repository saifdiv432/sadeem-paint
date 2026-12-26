//! Selection masks (Rectangle, Free-form Lasso, Magic Wand) and Floating Selections.

use crate::buffer::{PixelBuffer, ResizeFilter};
use crate::color::Rgba;
use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct SelectionMask {
    pub width: u32,
    pub height: u32,
    /// 0 = unselected, 255 = selected.
    pub mask: Vec<u8>,
}

impl SelectionMask {
    pub fn empty(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            mask: vec![0; (width as usize) * (height as usize)],
        }
    }

    pub fn full(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            mask: vec![255; (width as usize) * (height as usize)],
        }
    }

    /// Paint a filled circular brush dab onto this selection mask (used by AI Magic Eraser).
    pub fn paint_circle(&mut self, cx: f32, cy: f32, radius: f32) {
        let r = radius.max(1.0);
        let r2 = r * r;
        let x0 = ((cx - r).floor() as i32).clamp(0, self.width as i32 - 1);
        let x1 = ((cx + r).ceil() as i32).clamp(0, self.width as i32 - 1);
        let y0 = ((cy - r).floor() as i32).clamp(0, self.height as i32 - 1);
        let y1 = ((cy + r).ceil() as i32).clamp(0, self.height as i32 - 1);
        let w = self.width as usize;
        for y in y0..=y1 {
            let dy = y as f32 + 0.5 - cy;
            let row = (y as usize) * w;
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cx;
                if dx * dx + dy * dy <= r2 {
                    self.mask[row + x as usize] = 255;
                }
            }
        }
    }

    /// Paint a smooth capsule stroke between two points onto this selection mask.
    pub fn paint_stroke(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) {
        let dist = (x1 - x0).hypot(y1 - y0);
        let step = (radius * 0.35).max(1.0);
        let n = (dist / step).ceil().max(1.0) as u32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.paint_circle(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, radius);
        }
    }

    pub fn from_rect(width: u32, height: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> Self {
        let mut s = Self::empty(width, height);
        let lx = x0.min(x1).min(width.saturating_sub(1));
        let rx = x0.max(x1).min(width.saturating_sub(1));
        let ty = y0.min(y1).min(height.saturating_sub(1));
        let by = y0.max(y1).min(height.saturating_sub(1));
        for y in ty..=by {
            let row = (y as usize) * (width as usize);
            for x in lx..=rx {
                s.mask[row + x as usize] = 255;
            }
        }
        s
    }

    /// Rasterize a free-form lasso polygon using scanline even-odd fill.
    pub fn from_lasso(width: u32, height: u32, points: &[(f32, f32)]) -> Self {
        let mut s = Self::empty(width, height);
        if points.len() < 3 {
            return s;
        }
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for &(_, py) in points {
            min_y = min_y.min(py);
            max_y = max_y.max(py);
        }
        let y_start = (min_y.floor() as i32).clamp(0, height as i32 - 1) as u32;
        let y_end = (max_y.ceil() as i32).clamp(0, height as i32 - 1) as u32;
        let n = points.len();
        let mut nodes = Vec::with_capacity(16);

        for y in y_start..=y_end {
            let sy = y as f32 + 0.5;
            nodes.clear();
            let mut j = n - 1;
            for i in 0..n {
                let (xi, yi) = points[i];
                let (xj, yj) = points[j];
                if (yi < sy && yj >= sy) || (yj < sy && yi >= sy) {
                    let ix = xi + (sy - yi) / (yj - yi) * (xj - xi);
                    nodes.push(ix);
                }
                j = i;
            }
            nodes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let row = (y as usize) * (width as usize);
            let mut k = 0;
            while k + 1 < nodes.len() {
                let x0 = (nodes[k].floor() as i32).clamp(0, width as i32 - 1) as u32;
                let x1 = (nodes[k + 1].ceil() as i32).clamp(0, width as i32 - 1) as u32;
                for x in x0..=x1 {
                    s.mask[row + x as usize] = 255;
                }
                k += 2;
            }
        }
        s
    }

    /// Magic Wand contiguous flood-selection from `(sx, sy)` within color tolerance `0..=255`.
    pub fn from_magic_wand(buf: &PixelBuffer, sx: u32, sy: u32, tolerance: u8) -> Self {
        let mut s = Self::empty(buf.width, buf.height);
        if sx >= buf.width || sy >= buf.height {
            return s;
        }
        let target = buf.get_pixel(sx, sy);
        let w = buf.width as usize;
        let h = buf.height as usize;
        let mut visited = vec![false; w * h];
        let mut q = VecDeque::new();
        q.push_back((sx, sy));
        visited[sy as usize * w + sx as usize] = true;

        while let Some((x, y)) = q.pop_front() {
            let idx = y as usize * w + x as usize;
            s.mask[idx] = 255;
            let neighbors = [
                (x.wrapping_sub(1), y, x > 0),
                (x + 1, y, x + 1 < buf.width),
                (x, y.wrapping_sub(1), y > 0),
                (x, y + 1, y + 1 < buf.height),
            ];
            for (nx, ny, ok) in neighbors {
                if !ok {
                    continue;
                }
                let nidx = ny as usize * w + nx as usize;
                if visited[nidx] {
                    continue;
                }
                if buf.get_pixel(nx, ny).max_channel_diff(target) <= tolerance {
                    visited[nidx] = true;
                    q.push_back((nx, ny));
                }
            }
        }
        s
    }

    #[inline]
    pub fn contains(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        self.mask[(y as usize) * (self.width as usize) + (x as usize)] > 0
    }

    pub fn is_empty(&self) -> bool {
        !self.mask.iter().any(|&v| v > 0)
    }

    pub fn invert(&mut self) {
        for v in &mut self.mask {
            *v = if *v > 0 { 0 } else { 255 };
        }
    }

    /// Bounding box `(x0, y0, width, height)` of selected pixels, if any.
    pub fn bounds(&self) -> Option<(u32, u32, u32, u32)> {
        let mut min_x = u32::MAX;
        let mut min_y = u32::MAX;
        let mut max_x = 0u32;
        let mut max_y = 0u32;
        let mut any = false;
        for y in 0..self.height {
            let row = (y as usize) * (self.width as usize);
            for x in 0..self.width {
                if self.mask[row + x as usize] > 0 {
                    any = true;
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        if any {
            Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
        } else {
            None
        }
    }

    /// Extract exact pixel boundary segments `(x0, y0, x1, y1)` in document coordinates
    /// so Free-form Lasso and Magic Wand render their TRUE contour instead of a bounding box!
    pub fn contour_segments(&self) -> Vec<(u32, u32, u32, u32)> {
        let mut segs = Vec::new();
        let w = self.width;
        let h = self.height;
        // Horizontal boundary runs (top & bottom edges)
        for y in 0..=h {
            let mut x = 0u32;
            while x < w {
                let above = y > 0 && self.contains(x, y - 1);
                let below = y < h && self.contains(x, y);
                if above != below {
                    let start = x;
                    x += 1;
                    while x < w {
                        let a2 = y > 0 && self.contains(x, y - 1);
                        let b2 = y < h && self.contains(x, y);
                        if a2 != b2 {
                            x += 1;
                        } else {
                            break;
                        }
                    }
                    segs.push((start, y, x, y));
                } else {
                    x += 1;
                }
            }
        }
        // Vertical boundary runs (left & right edges)
        for x in 0..=w {
            let mut y = 0u32;
            while y < h {
                let left = x > 0 && self.contains(x - 1, y);
                let right = x < w && self.contains(x, y);
                if left != right {
                    let start = y;
                    y += 1;
                    while y < h {
                        let l2 = x > 0 && self.contains(x - 1, y);
                        let r2 = x < w && self.contains(x, y);
                        if l2 != r2 {
                            y += 1;
                        } else {
                            break;
                        }
                    }
                    segs.push((x, start, x, y));
                } else {
                    y += 1;
                }
            }
        }
        segs
    }

    /// Convert this selection mask directly into a grayscale Layer Mask (selected=white, unselected=black).
    pub fn to_layer_mask(&self) -> PixelBuffer {
        let mut out = PixelBuffer::new(self.width, self.height, Rgba::BLACK);
        for y in 0..self.height {
            let row = (y as usize) * (self.width as usize);
            for x in 0..self.width {
                if self.mask[row + x as usize] > 0 {
                    out.set_pixel(x, y, Rgba::WHITE);
                }
            }
        }
        out
    }
}

/// Floating movable/scalable/rotatable selection lifted from a layer or pasted from clipboard.
#[derive(Debug, Clone)]
pub struct FloatingSelection {
    pub buffer: PixelBuffer,
    pub x: i32,
    pub y: i32,
    pub transparent_bg: bool,
    pub bg_color: Rgba,
}

impl FloatingSelection {
    pub fn lift_from_layer(
        layer_buf: &mut PixelBuffer,
        mask: &SelectionMask,
        clear_fill: Rgba,
        transparent_bg: bool,
        bg_color: Rgba,
    ) -> Option<Self> {
        let (bx, by, bw, bh) = mask.bounds()?;
        let mut lifted = PixelBuffer::transparent(bw, bh);
        for ly in 0..bh {
            for lx in 0..bw {
                let sx = bx + lx;
                let sy = by + ly;
                if mask.contains(sx, sy) {
                    lifted.set_pixel(lx, ly, layer_buf.get_pixel(sx, sy));
                    layer_buf.set_pixel(sx, sy, clear_fill);
                }
            }
        }
        Some(Self {
            buffer: lifted,
            x: bx as i32,
            y: by as i32,
            transparent_bg,
            bg_color,
        })
    }

    pub fn copy_from_layer(layer_buf: &PixelBuffer, mask: &SelectionMask) -> Option<PixelBuffer> {
        let (bx, by, bw, bh) = mask.bounds()?;
        let mut out = PixelBuffer::transparent(bw, bh);
        for ly in 0..bh {
            for lx in 0..bw {
                let sx = bx + lx;
                let sy = by + ly;
                if mask.contains(sx, sy) {
                    out.set_pixel(lx, ly, layer_buf.get_pixel(sx, sy));
                }
            }
        }
        Some(out)
    }

    pub fn render_into(&self, dst: &mut PixelBuffer) {
        for sy in 0..self.buffer.height {
            let ty = self.y + sy as i32;
            if ty < 0 || ty >= dst.height as i32 {
                continue;
            }
            for sx in 0..self.buffer.width {
                let tx = self.x + sx as i32;
                if tx < 0 || tx >= dst.width as i32 {
                    continue;
                }
                let px = self.buffer.get_pixel(sx, sy);
                if px.a == 0 {
                    continue;
                }
                if self.transparent_bg && px.max_channel_diff(self.bg_color) <= 12 {
                    continue;
                }
                dst.blend_pixel(tx as u32, ty as u32, px);
            }
        }
    }

    pub fn scale_to(&mut self, new_w: u32, new_h: u32) {
        self.buffer = self.buffer.scale(new_w.max(1), new_h.max(1), ResizeFilter::Bilinear);
    }

    pub fn rotate_90_cw(&mut self) {
        self.buffer = self.buffer.rotate_90_cw();
    }

    pub fn rotate_90_ccw(&mut self) {
        self.buffer = self.buffer.rotate_90_ccw();
    }

    pub fn flip_horizontal(&mut self) {
        self.buffer = self.buffer.flip_horizontal();
    }

    pub fn flip_vertical(&mut self) {
        self.buffer = self.buffer.flip_vertical();
    }
}
