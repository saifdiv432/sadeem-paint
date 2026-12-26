//! Scanline flood fill (with tolerance & selection clipping) and Linear/Radial gradients.

use crate::buffer::PixelBuffer;
use crate::color::Rgba;
use crate::selection::SelectionMask;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientKind {
    Linear,
    Radial,
}

/// Fast scanline-based flood fill supporting tolerance (0..=255) and optional selection clipping.
pub fn flood_fill(
    buf: &mut PixelBuffer,
    sx: u32,
    sy: u32,
    replacement: Rgba,
    tolerance: u8,
    selection: Option<&SelectionMask>,
) -> bool {
    if sx >= buf.width || sy >= buf.height {
        return false;
    }
    if let Some(sel) = selection {
        if !sel.contains(sx, sy) {
            return false;
        }
    }
    let target = buf.get_pixel(sx, sy);
    if target == replacement {
        return false;
    }

    let w = buf.width as usize;
    let h = buf.height as usize;
    let mut visited = vec![false; w * h];
    let mut q = VecDeque::new();
    q.push_back((sx, sy));
    visited[sy as usize * w + sx as usize] = true;
    let mut changed = false;

    while let Some((x, y)) = q.pop_front() {
        let mut lx = x;
        while lx > 0 {
            let nx = lx - 1;
            let idx = y as usize * w + nx as usize;
            if visited[idx] {
                break;
            }
            if let Some(sel) = selection {
                if !sel.contains(nx, y) {
                    break;
                }
            }
            if buf.get_pixel(nx, y).max_channel_diff(target) > tolerance {
                break;
            }
            visited[idx] = true;
            lx = nx;
        }

        let mut rx = x;
        while rx + 1 < buf.width {
            let nx = rx + 1;
            let idx = y as usize * w + nx as usize;
            if visited[idx] {
                break;
            }
            if let Some(sel) = selection {
                if !sel.contains(nx, y) {
                    break;
                }
            }
            if buf.get_pixel(nx, y).max_channel_diff(target) > tolerance {
                break;
            }
            visited[idx] = true;
            rx = nx;
        }

        for px in lx..=rx {
            buf.set_pixel(px, y, replacement);
            changed = true;
            if y > 0 {
                let ny = y - 1;
                let nidx = ny as usize * w + px as usize;
                if !visited[nidx]
                    && selection.map_or(true, |s| s.contains(px, ny))
                    && buf.get_pixel(px, ny).max_channel_diff(target) <= tolerance
                {
                    visited[nidx] = true;
                    q.push_back((px, ny));
                }
            }
            if y + 1 < buf.height {
                let ny = y + 1;
                let nidx = ny as usize * w + px as usize;
                if !visited[nidx]
                    && selection.map_or(true, |s| s.contains(px, ny))
                    && buf.get_pixel(px, ny).max_channel_diff(target) <= tolerance
                {
                    visited[nidx] = true;
                    q.push_back((px, ny));
                }
            }
        }
    }
    changed
}

/// Draw a smooth linear or radial gradient from `(x0, y0)` to `(x1, y1)`.
pub fn apply_gradient(
    buf: &mut PixelBuffer,
    kind: GradientKind,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    c0: Rgba,
    c1: Rgba,
    selection: Option<&SelectionMask>,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len_sq = (dx * dx + dy * dy).max(1.0);
    let len = len_sq.sqrt();

    for y in 0..buf.height {
        for x in 0..buf.width {
            if let Some(sel) = selection {
                if !sel.contains(x, y) {
                    continue;
                }
            }
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let t = match kind {
                GradientKind::Linear => (((px - x0) * dx + (py - y0) * dy) / len_sq).clamp(0.0, 1.0),
                GradientKind::Radial => (((px - x0).hypot(py - y0)) / len).clamp(0.0, 1.0),
            };
            let inv = 1.0 - t;
            let c = Rgba::new(
                (c0.r as f32 * inv + c1.r as f32 * t).round().clamp(0.0, 255.0) as u8,
                (c0.g as f32 * inv + c1.g as f32 * t).round().clamp(0.0, 255.0) as u8,
                (c0.b as f32 * inv + c1.b as f32 * t).round().clamp(0.0, 255.0) as u8,
                (c0.a as f32 * inv + c1.a as f32 * t).round().clamp(0.0, 255.0) as u8,
            );
            buf.blend_pixel(x, y, c);
        }
    }
}
