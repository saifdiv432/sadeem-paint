//! Fast image adjustments, filters, and smart one-click background removal.

use crate::buffer::PixelBuffer;
use crate::color::Rgba;
use crate::selection::SelectionMask;
use rayon::prelude::*;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy)]
pub struct ColorAdjustments {
    /// -1.0 .. 1.0 (0.0 = unchanged)
    pub brightness: f32,
    /// -1.0 .. 1.0 (0.0 = unchanged)
    pub contrast: f32,
    /// -1.0 .. 1.0 (0.0 = unchanged)
    pub saturation: f32,
    /// -180.0 .. 180.0 degrees
    pub hue_shift: f32,
}

impl Default for ColorAdjustments {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            hue_shift: 0.0,
        }
    }
}

pub fn adjust_colors(buf: &mut PixelBuffer, adj: ColorAdjustments, sel: Option<&SelectionMask>) {
    let contrast_factor = ((1.0 + adj.contrast.clamp(-0.95, 2.0)).powi(2)).max(0.05);
    let bright = adj.brightness.clamp(-1.0, 1.0) * 255.0;
    let sat_scale = (1.0 + adj.saturation.clamp(-1.0, 2.0)).max(0.0);
    let hue = adj.hue_shift;
    let w = buf.width as usize;

    buf.data
        .par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                if let Some(m) = sel {
                    if !m.contains(x as u32, y as u32) {
                        continue;
                    }
                }
                let i = x * 4;
                if row[i + 3] == 0 {
                    continue;
                }
                let mut r = ((row[i] as f32 - 128.0) * contrast_factor + 128.0 + bright).clamp(0.0, 255.0);
                let mut g = ((row[i + 1] as f32 - 128.0) * contrast_factor + 128.0 + bright).clamp(0.0, 255.0);
                let mut b = ((row[i + 2] as f32 - 128.0) * contrast_factor + 128.0 + bright).clamp(0.0, 255.0);

                if (sat_scale - 1.0).abs() > 1e-3 || hue.abs() > 0.1 {
                    let (h, s, v) = Rgba::new(r as u8, g as u8, b as u8, row[i + 3]).to_hsv();
                    let nc = Rgba::from_hsv(h + hue, (s * sat_scale).clamp(0.0, 1.0), v, row[i + 3]);
                    r = nc.r as f32;
                    g = nc.g as f32;
                    b = nc.b as f32;
                }
                row[i] = r.round().clamp(0.0, 255.0) as u8;
                row[i + 1] = g.round().clamp(0.0, 255.0) as u8;
                row[i + 2] = b.round().clamp(0.0, 255.0) as u8;
            }
        });
}

pub fn invert_colors(buf: &mut PixelBuffer, sel: Option<&SelectionMask>) {
    let w = buf.width as usize;
    buf.data
        .par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                if let Some(m) = sel {
                    if !m.contains(x as u32, y as u32) {
                        continue;
                    }
                }
                let i = x * 4;
                if row[i + 3] == 0 {
                    continue;
                }
                row[i] = 255 - row[i];
                row[i + 1] = 255 - row[i + 1];
                row[i + 2] = 255 - row[i + 2];
            }
        });
}

pub fn grayscale(buf: &mut PixelBuffer, sel: Option<&SelectionMask>) {
    let w = buf.width as usize;
    buf.data
        .par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                if let Some(m) = sel {
                    if !m.contains(x as u32, y as u32) {
                        continue;
                    }
                }
                let i = x * 4;
                if row[i + 3] == 0 {
                    continue;
                }
                let lum = (0.299 * row[i] as f32 + 0.587 * row[i + 1] as f32 + 0.114 * row[i + 2] as f32)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                row[i] = lum;
                row[i + 1] = lum;
                row[i + 2] = lum;
            }
        });
}

pub fn sepia(buf: &mut PixelBuffer, sel: Option<&SelectionMask>) {
    let w = buf.width as usize;
    buf.data
        .par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                if let Some(m) = sel {
                    if !m.contains(x as u32, y as u32) {
                        continue;
                    }
                }
                let i = x * 4;
                if row[i + 3] == 0 {
                    continue;
                }
                let r = row[i] as f32;
                let g = row[i + 1] as f32;
                let b = row[i + 2] as f32;
                row[i] = (0.393 * r + 0.769 * g + 0.189 * b).round().clamp(0.0, 255.0) as u8;
                row[i + 1] = (0.349 * r + 0.686 * g + 0.168 * b).round().clamp(0.0, 255.0) as u8;
                row[i + 2] = (0.272 * r + 0.534 * g + 0.131 * b).round().clamp(0.0, 255.0) as u8;
            }
        });
}

/// Fast separable Gaussian-like blur (2-pass box approximation) with radius in pixels.
pub fn gaussian_blur(buf: &mut PixelBuffer, radius: u32, sel: Option<&SelectionMask>) {
    let r = radius.clamp(1, 48) as i32;
    let orig = buf.clone();
    let w = buf.width as i32;
    let h = buf.height as i32;
    let mut temp = PixelBuffer::transparent(buf.width, buf.height);

    // Horizontal pass
    for y in 0..h {
        for x in 0..w {
            let mut sr = 0u64;
            let mut sg = 0u64;
            let mut sb = 0u64;
            let mut sa = 0u64;
            let mut cnt = 0u64;
            for kx in -r..=r {
                let sx = (x + kx).clamp(0, w - 1) as u32;
                let p = orig.get_pixel(sx, y as u32);
                sr += p.r as u64;
                sg += p.g as u64;
                sb += p.b as u64;
                sa += p.a as u64;
                cnt += 1;
            }
            temp.set_pixel(
                x as u32,
                y as u32,
                Rgba::new((sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8, (sa / cnt) as u8),
            );
        }
    }

    // Vertical pass
    for y in 0..h {
        for x in 0..w {
            if let Some(m) = sel {
                if !m.contains(x as u32, y as u32) {
                    continue;
                }
            }
            let mut sr = 0u64;
            let mut sg = 0u64;
            let mut sb = 0u64;
            let mut sa = 0u64;
            let mut cnt = 0u64;
            for ky in -r..=r {
                let sy = (y + ky).clamp(0, h - 1) as u32;
                let p = temp.get_pixel(x as u32, sy);
                sr += p.r as u64;
                sg += p.g as u64;
                sb += p.b as u64;
                sa += p.a as u64;
                cnt += 1;
            }
            buf.set_pixel(
                x as u32,
                y as u32,
                Rgba::new((sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8, (sa / cnt) as u8),
            );
        }
    }
}

/// Unsharp-mask sharpen filter.
pub fn sharpen(buf: &mut PixelBuffer, amount: f32, sel: Option<&SelectionMask>) {
    let amt = amount.clamp(0.1, 2.5);
    let mut blurred = buf.clone();
    gaussian_blur(&mut blurred, 2, None);
    for y in 0..buf.height {
        for x in 0..buf.width {
            if let Some(m) = sel {
                if !m.contains(x, y) {
                    continue;
                }
            }
            let o = buf.get_pixel(x, y);
            if o.a == 0 {
                continue;
            }
            let b = blurred.get_pixel(x, y);
            let nr = (o.r as f32 + amt * (o.r as f32 - b.r as f32)).round().clamp(0.0, 255.0) as u8;
            let ng = (o.g as f32 + amt * (o.g as f32 - b.g as f32)).round().clamp(0.0, 255.0) as u8;
            let nb = (o.b as f32 + amt * (o.b as f32 - b.b as f32)).round().clamp(0.0, 255.0) as u8;
            buf.set_pixel(x, y, Rgba::new(nr, ng, nb, o.a));
        }
    }
}

/// Smart built-in one-click Background Removal (border-seeded adaptive color + gradient flood
/// with 1px soft edge anti-aliasing feathering). Works 100% offline with zero external model needed!
pub fn remove_background_smart(buf: &mut PixelBuffer, sensitivity: u8) -> u64 {
    let w = buf.width;
    let h = buf.height;
    if w < 2 || h < 2 {
        return 0;
    }
    let tol = sensitivity.clamp(8, 120) as i32;
    let step_tol = (tol / 2).max(6);

    // Collect perimeter seed colors (handles studio backdrops, gradients, screenshots, logos)
    let mut bg_mask = vec![0u8; (w as usize) * (h as usize)];
    let mut visited = vec![false; (w as usize) * (h as usize)];
    let mut q: VecDeque<(u32, u32, Rgba)> = VecDeque::new();

    // Seed all 4 borders
    for x in 0..w {
        for &y in &[0u32, h - 1] {
            let idx = (y as usize) * (w as usize) + (x as usize);
            if !visited[idx] {
                visited[idx] = true;
                let c = buf.get_pixel(x, y);
                bg_mask[idx] = 255;
                q.push_back((x, y, c));
            }
        }
    }
    for y in 1..h - 1 {
        for &x in &[0u32, w - 1] {
            let idx = (y as usize) * (w as usize) + (x as usize);
            if !visited[idx] {
                visited[idx] = true;
                let c = buf.get_pixel(x, y);
                bg_mask[idx] = 255;
                q.push_back((x, y, c));
            }
        }
    }

    while let Some((x, y, seed_col)) = q.pop_front() {
        let cur = buf.get_pixel(x, y);
        let neighbors = [
            (x.wrapping_sub(1), y, x > 0),
            (x + 1, y, x + 1 < w),
            (x, y.wrapping_sub(1), y > 0),
            (x, y + 1, y + 1 < h),
        ];
        for (nx, ny, ok) in neighbors {
            if !ok {
                continue;
            }
            let nidx = (ny as usize) * (w as usize) + (nx as usize);
            if visited[nidx] {
                continue;
            }
            let nc = buf.get_pixel(nx, ny);
            // Match either close to original border seed OR smooth gradient step without crossing sharp edge
            let d_seed = nc.distance(seed_col) as i32;
            let d_step = nc.distance(cur) as i32;
            if nc.a == 0 || (d_seed <= tol && d_step <= step_tol) {
                visited[nidx] = true;
                bg_mask[nidx] = 255;
                q.push_back((nx, ny, seed_col));
            }
        }
    }

    // Apply removal + gentle 1px edge feathering to prevent harsh jagged halos
    let mut removed = 0u64;
    for y in 0..h {
        for x in 0..w {
            let idx = (y as usize) * (w as usize) + (x as usize);
            if bg_mask[idx] == 255 {
                let p = buf.get_pixel(x, y);
                if p.a > 0 {
                    buf.set_pixel(x, y, Rgba::TRANSPARENT);
                    removed += 1;
                }
            } else {
                // Count adjacent background neighbors for subtle edge anti-aliasing
                let mut bg_adj = 0u8;
                if x > 0 && bg_mask[idx - 1] == 255 { bg_adj += 1; }
                if x + 1 < w && bg_mask[idx + 1] == 255 { bg_adj += 1; }
                if y > 0 && bg_mask[idx - w as usize] == 255 { bg_adj += 1; }
                if y + 1 < h && bg_mask[idx + w as usize] == 255 { bg_adj += 1; }
                if bg_adj >= 2 {
                    let p = buf.get_pixel(x, y);
                    let factor = if bg_adj >= 3 { 0.45 } else { 0.78 };
                    let na = ((p.a as f32) * factor).round().clamp(0.0, 255.0) as u8;
                    buf.set_pixel(x, y, p.with_alpha(na));
                }
            }
        }
    }
    removed
}
