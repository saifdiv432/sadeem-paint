//! Complete Paint brush engine (12 brush types + stroke smoothing + pressure/velocity support).

use crate::buffer::PixelBuffer;
use crate::color::{blend_over, Rgba};
use crate::history::TileTransaction;
use crate::selection::SelectionMask;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushKind {
    Pencil,
    Brush,
    Calligraphy1, // 45-degree slant (Arabic / oblique nib)
    Calligraphy2, // -45-degree slant
    Airbrush,
    Oil,
    Crayon,
    Marker,
    Watercolor,
    Eraser,
    BlurPixelate,
    Highlighter,
}

impl BrushKind {
    pub const ALL: &'static [BrushKind] = &[
        BrushKind::Pencil,
        BrushKind::Brush,
        BrushKind::Calligraphy1,
        BrushKind::Calligraphy2,
        BrushKind::Airbrush,
        BrushKind::Oil,
        BrushKind::Crayon,
        BrushKind::Marker,
        BrushKind::Watercolor,
        BrushKind::Eraser,
        BrushKind::BlurPixelate,
        BrushKind::Highlighter,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlurMode {
    Gaussian,
    Pixelate,
    Smudge,
}

#[derive(Debug, Clone, Copy)]
pub struct BrushSettings {
    pub kind: BrushKind,
    pub size: f32,      // diameter in px (1.0 .. 250.0)
    pub opacity: f32,   // 0.05 .. 1.0
    pub hardness: f32,  // 0.0 .. 1.0
    pub color: Rgba,
    pub blur_mode: BlurMode,
    pub blur_strength: f32, // 0.1 .. 1.0
}

impl Default for BrushSettings {
    fn default() -> Self {
        Self {
            kind: BrushKind::Brush,
            size: 8.0,
            opacity: 1.0,
            hardness: 0.85,
            color: Rgba::BLACK,
            blur_mode: BlurMode::Gaussian,
            blur_strength: 0.65,
        }
    }
}

/// Deterministic fast hash for textured brushes (airbrush, crayon, oil bristles).
#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
fn hash_f32(seed: u32) -> f32 {
    (hash_u32(seed) & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[derive(Debug, Clone)]
pub struct StrokeState {
    pub last_x: f32,
    pub last_y: f32,
    pub last_pressure: f32,
    pub dist_remainder: f32,
    pub step_counter: u32,
}

impl StrokeState {
    pub fn begin(
        buf: &mut PixelBuffer,
        tx: Option<&mut TileTransaction>,
        selection: Option<&SelectionMask>,
        settings: &BrushSettings,
        x: f32,
        y: f32,
        pressure: f32,
    ) -> Self {
        let mut st = Self {
            last_x: x,
            last_y: y,
            last_pressure: pressure.clamp(0.15, 1.0),
            dist_remainder: 0.0,
            step_counter: 1,
        };
        stamp_dab(buf, tx, selection, settings, x, y, st.last_pressure, st.step_counter);
        st.step_counter = st.step_counter.wrapping_add(1);
        st
    }

    pub fn stroke_to(
        &mut self,
        buf: &mut PixelBuffer,
        mut tx: Option<&mut TileTransaction>,
        selection: Option<&SelectionMask>,
        settings: &BrushSettings,
        x: f32,
        y: f32,
        pressure: f32,
    ) {
        let p_end = pressure.clamp(0.15, 1.0);
        let dx = x - self.last_x;
        let dy = y - self.last_y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 0.01 {
            return;
        }
        let eff_size = (settings.size * p_end).max(1.0);
        let spacing = match settings.kind {
            BrushKind::Pencil => 0.5,
            BrushKind::Airbrush => (eff_size * 0.22).max(1.5),
            BrushKind::Watercolor | BrushKind::Oil => (eff_size * 0.16).max(1.0),
            _ => (eff_size * 0.15).max(0.75),
        };

        let mut d = spacing - self.dist_remainder;
        if d <= 0.0 {
            d = spacing;
        }
        while d <= dist {
            let t = d / dist;
            let px = self.last_x + dx * t;
            let py = self.last_y + dy * t;
            let pr = self.last_pressure + (p_end - self.last_pressure) * t;
            stamp_dab(
                buf,
                tx.as_deref_mut(),
                selection,
                settings,
                px,
                py,
                pr,
                self.step_counter,
            );
            self.step_counter = self.step_counter.wrapping_add(1);
            d += spacing;
        }
        self.dist_remainder = (dist - (d - spacing)).max(0.0);
        self.last_x = x;
        self.last_y = y;
        self.last_pressure = p_end;
    }
}

pub fn stamp_dab(
    buf: &mut PixelBuffer,
    tx: Option<&mut TileTransaction>,
    selection: Option<&SelectionMask>,
    settings: &BrushSettings,
    cx: f32,
    cy: f32,
    pressure: f32,
    seed: u32,
) {
    let diam = match settings.kind {
        BrushKind::Pencil => settings.size.clamp(1.0, 64.0),
        _ => (settings.size * (0.45 + 0.55 * pressure)).clamp(1.0, 300.0),
    };
    let radius = (diam * 0.5).max(0.5);
    let pad = radius.ceil() as i32 + 2;
    let x0 = (cx.floor() as i32 - pad).max(0);
    let y0 = (cy.floor() as i32 - pad).max(0);
    let x1 = (cx.ceil() as i32 + pad).min(buf.width as i32 - 1);
    let y1 = (cy.ceil() as i32 + pad).min(buf.height as i32 - 1);
    if x0 > x1 || y0 > y1 {
        return;
    }

    if let Some(t) = tx {
        t.touch_rect(buf, x0, y0, x1, y1);
    }

    let base_alpha = (settings.color.a as f32 / 255.0) * settings.opacity.clamp(0.02, 1.0);

    match settings.kind {
        BrushKind::Pencil => {
            // Crisp aliased pixel-art / classic Paint pencil
            let r_sq = radius * radius;
            for py in y0..=y1 {
                for px in x0..=x1 {
                    if let Some(sel) = selection {
                        if !sel.contains(px as u32, py as u32) {
                            continue;
                        }
                    }
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    if diam <= 1.5 || dx * dx + dy * dy <= r_sq {
                        let c = settings
                            .color
                            .with_alpha((base_alpha * 255.0).round().clamp(0.0, 255.0) as u8);
                        buf.blend_pixel(px as u32, py as u32, c);
                    }
                }
            }
        }
        BrushKind::Brush | BrushKind::Marker | BrushKind::Watercolor | BrushKind::Highlighter => {
            let hardness = match settings.kind {
                BrushKind::Marker => 0.92,
                BrushKind::Watercolor => 0.25,
                BrushKind::Highlighter => 0.88,
                _ => settings.hardness.clamp(0.0, 1.0),
            };
            let flow = match settings.kind {
                BrushKind::Watercolor => 0.14,
                BrushKind::Marker => 0.55,
                BrushKind::Highlighter => 0.16,
                _ => 1.0,
            };
            let inner = radius * hardness;
            let falloff = (radius - inner).max(0.75);

            for py in y0..=y1 {
                for px in x0..=x1 {
                    if let Some(sel) = selection {
                        if !sel.contains(px as u32, py as u32) {
                            continue;
                        }
                    }
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    // Highlighter uses a tall chisel shape
                    let dist = if settings.kind == BrushKind::Highlighter {
                        let rx = (dx * 2.2).abs();
                        let ry = dy.abs();
                        rx.max(ry)
                    } else {
                        (dx * dx + dy * dy).sqrt()
                    };
                    if dist > radius {
                        continue;
                    }
                    let edge = if dist <= inner {
                        1.0
                    } else {
                        let t = ((radius - dist) / falloff).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    };
                    let mut a = base_alpha * edge * flow;
                    if settings.kind == BrushKind::Watercolor {
                        // Subtle edge darkening + paper grain
                        let edge_ring = if dist > radius * 0.72 { 1.35 } else { 0.85 };
                        let grain = 0.75 + 0.25 * hash_f32((px as u32).wrapping_mul(374761393) ^ (py as u32).wrapping_mul(668265263));
                        a *= edge_ring * grain;
                    }
                    let alpha_u8 = (a * 255.0).round().clamp(0.0, 255.0) as u8;
                    if alpha_u8 == 0 {
                        continue;
                    }
                    if settings.kind == BrushKind::Highlighter {
                        // Multiply-like highlight so black text beneath stays crisp
                        let dst = buf.get_pixel(px as u32, py as u32);
                        if dst.a > 0 {
                            let f = a.clamp(0.0, 0.45);
                            let nr = ((dst.r as f32 * (1.0 - f)) + (dst.r as f32 * settings.color.r as f32 / 255.0) * f)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            let ng = ((dst.g as f32 * (1.0 - f)) + (dst.g as f32 * settings.color.g as f32 / 255.0) * f)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            let nb = ((dst.b as f32 * (1.0 - f)) + (dst.b as f32 * settings.color.b as f32 / 255.0) * f)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            buf.set_pixel(px as u32, py as u32, Rgba::new(nr, ng, nb, dst.a));
                        } else {
                            buf.blend_pixel(px as u32, py as u32, settings.color.with_alpha(alpha_u8));
                        }
                    } else {
                        buf.blend_pixel(px as u32, py as u32, settings.color.with_alpha(alpha_u8));
                    }
                }
            }
        }
        BrushKind::Calligraphy1 | BrushKind::Calligraphy2 => {
            // Rotated calligraphic chisel nib (+45 deg for Arabic reed pen, -45 deg for oblique)
            let angle: f32 = if settings.kind == BrushKind::Calligraphy1 {
                -std::f32::consts::FRAC_PI_4
            } else {
                std::f32::consts::FRAC_PI_4
            };
            let cos = angle.cos();
            let sin = angle.sin();
            let half_len = radius;
            let half_thick = (radius * 0.24).max(0.8);

            for py in y0..=y1 {
                for px in x0..=x1 {
                    if let Some(sel) = selection {
                        if !sel.contains(px as u32, py as u32) {
                            continue;
                        }
                    }
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    let rx = dx * cos - dy * sin;
                    let ry = dx * sin + dy * cos;
                    let nx = rx / half_len;
                    let ny = ry / half_thick;
                    let d = (nx * nx + ny * ny).sqrt();
                    if d > 1.0 {
                        continue;
                    }
                    let edge = if d < 0.78 { 1.0 } else { (1.0 - d) / 0.22 };
                    let alpha_u8 = (base_alpha * edge * 255.0).round().clamp(0.0, 255.0) as u8;
                    if alpha_u8 > 0 {
                        buf.blend_pixel(px as u32, py as u32, settings.color.with_alpha(alpha_u8));
                    }
                }
            }
        }
        BrushKind::Airbrush => {
            // Soft radial spray droplets
            let particles = ((radius * radius * 0.65) as u32).clamp(16, 420);
            for i in 0..particles {
                let s0 = seed.wrapping_mul(2654435761) ^ i.wrapping_mul(2246822519);
                let a = hash_f32(s0) * std::f32::consts::TAU;
                // Concentrate droplets toward center
                let r = hash_f32(s0 ^ 0x517cc1b7).powf(0.85) * radius;
                let px = (cx + a.cos() * r).floor() as i32;
                let py = (cy + a.sin() * r).floor() as i32;
                if !buf.in_bounds(px, py) {
                    continue;
                }
                if let Some(sel) = selection {
                    if !sel.contains(px as u32, py as u32) {
                        continue;
                    }
                }
                let fall = (1.0 - r / radius).clamp(0.1, 1.0);
                let alpha_u8 = (base_alpha * fall * 0.38 * 255.0).round().clamp(1.0, 255.0) as u8;
                buf.blend_pixel(px as u32, py as u32, settings.color.with_alpha(alpha_u8));
            }
        }
        BrushKind::Oil => {
            // Bristle-textured thick paint stroke
            for py in y0..=y1 {
                for px in x0..=x1 {
                    if let Some(sel) = selection {
                        if !sel.contains(px as u32, py as u32) {
                            continue;
                        }
                    }
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > radius {
                        continue;
                    }
                    let bristle = ((dx * 1.4 + dy * 0.7).sin() * 0.5 + 0.5).powf(0.6);
                    let noise = hash_f32((px as u32).wrapping_mul(19349663) ^ (py as u32).wrapping_mul(83492791));
                    let mask = (1.0 - (dist / radius).powf(2.2)) * (0.55 + 0.45 * bristle) * (0.7 + 0.3 * noise);
                    let alpha_u8 = (base_alpha * mask * 0.65 * 255.0).round().clamp(0.0, 255.0) as u8;
                    if alpha_u8 > 0 {
                        buf.blend_pixel(px as u32, py as u32, settings.color.with_alpha(alpha_u8));
                    }
                }
            }
        }
        BrushKind::Crayon => {
            // Dry waxy paper-tooth grain
            for py in y0..=y1 {
                for px in x0..=x1 {
                    if let Some(sel) = selection {
                        if !sel.contains(px as u32, py as u32) {
                            continue;
                        }
                    }
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > radius {
                        continue;
                    }
                    let tooth = hash_f32((px as u32).wrapping_mul(73856093) ^ (py as u32).wrapping_mul(19349663));
                    let threshold = 0.25 + 0.55 * (dist / radius);
                    if tooth < threshold {
                        continue;
                    }
                    let alpha_u8 = (base_alpha * (tooth - threshold) * 1.4 * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    if alpha_u8 > 0 {
                        buf.blend_pixel(px as u32, py as u32, settings.color.with_alpha(alpha_u8));
                    }
                }
            }
        }
        BrushKind::Eraser => {
            // Smooth alpha eraser (reveals true transparency on any layer!)
            let inner = radius * settings.hardness.clamp(0.0, 1.0);
            let falloff = (radius - inner).max(0.75);
            for py in y0..=y1 {
                for px in x0..=x1 {
                    if let Some(sel) = selection {
                        if !sel.contains(px as u32, py as u32) {
                            continue;
                        }
                    }
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + 0.5 - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > radius {
                        continue;
                    }
                    let edge = if dist <= inner {
                        1.0
                    } else {
                        ((radius - dist) / falloff).clamp(0.0, 1.0)
                    };
                    let strength = (edge * settings.opacity.clamp(0.05, 1.0)).clamp(0.0, 1.0);
                    let dst = buf.get_pixel(px as u32, py as u32);
                    let new_a = ((dst.a as f32) * (1.0 - strength)).round().clamp(0.0, 255.0) as u8;
                    if new_a == 0 {
                        buf.set_pixel(px as u32, py as u32, Rgba::TRANSPARENT);
                    } else {
                        buf.set_pixel(px as u32, py as u32, dst.with_alpha(new_a));
                    }
                }
            }
        }
        BrushKind::BlurPixelate => {
            let strength = settings.blur_strength.clamp(0.1, 1.0);
            match settings.blur_mode {
                BlurMode::Pixelate => {
                    // Privacy pixelate / mosaic brush with configurable strength
                    let block = ((diam * (0.16 + 0.34 * strength)).round()).clamp(3.0, 36.0) as i32;
                    let bx0 = (x0 / block) * block;
                    let by0 = (y0 / block) * block;
                    let mut by = by0;
                    while by <= y1 {
                        let mut bx = bx0;
                        while bx <= x1 {
                            let mid_x = bx as f32 + block as f32 * 0.5;
                            let mid_y = by as f32 + block as f32 * 0.5;
                            let dx = mid_x - cx;
                            let dy = mid_y - cy;
                            if dx * dx + dy * dy <= (radius + block as f32 * 0.5).powi(2) {
                                let mut sr = 0u64;
                                let mut sg = 0u64;
                                let mut sb = 0u64;
                                let mut sa = 0u64;
                                let mut cnt = 0u64;
                                for py in by.max(0)..(by + block).min(buf.height as i32) {
                                    for px in bx.max(0)..(bx + block).min(buf.width as i32) {
                                        let p = buf.get_pixel(px as u32, py as u32);
                                        sr += p.r as u64;
                                        sg += p.g as u64;
                                        sb += p.b as u64;
                                        sa += p.a as u64;
                                        cnt += 1;
                                    }
                                }
                                if cnt > 0 {
                                    let avg = Rgba::new(
                                        (sr / cnt) as u8,
                                        (sg / cnt) as u8,
                                        (sb / cnt) as u8,
                                        (sa / cnt) as u8,
                                    );
                                    for py in by.max(0)..(by + block).min(buf.height as i32) {
                                        for px in bx.max(0)..(bx + block).min(buf.width as i32) {
                                            let pdx = px as f32 + 0.5 - cx;
                                            let pdy = py as f32 + 0.5 - cy;
                                            if pdx * pdx + pdy * pdy > radius * radius {
                                                continue;
                                            }
                                            if let Some(sel) = selection {
                                                if !sel.contains(px as u32, py as u32) {
                                                    continue;
                                                }
                                            }
                                            buf.set_pixel(px as u32, py as u32, avg);
                                        }
                                    }
                                }
                            }
                            bx += block;
                        }
                        by += block;
                    }
                }
                BlurMode::Gaussian => {
                    // Smooth Gaussian soft blur brush
                    let k = (1.0 + strength * 5.0).round() as i32;
                    let rw = (x1 - x0 + 1) as u32;
                    let rh = (y1 - y0 + 1) as u32;
                    let snap = buf.crop(x0 as u32, y0 as u32, rw, rh);
                    for py in y0..=y1 {
                        for px in x0..=x1 {
                            let pdx = px as f32 + 0.5 - cx;
                            let pdy = py as f32 + 0.5 - cy;
                            let dist = (pdx * pdx + pdy * pdy).sqrt();
                            if dist > radius {
                                continue;
                            }
                            if let Some(sel) = selection {
                                if !sel.contains(px as u32, py as u32) {
                                    continue;
                                }
                            }
                            let falloff = (1.0 - (dist / radius).powi(2)).clamp(0.0, 1.0) * strength;
                            let mut sr = 0u64;
                            let mut sg = 0u64;
                            let mut sb = 0u64;
                            let mut sa = 0u64;
                            let mut cnt = 0u64;
                            for ky in -k..=k {
                                let sy = (py - y0 + ky).clamp(0, rh as i32 - 1) as u32;
                                for kx in -k..=k {
                                    let sx = (px - x0 + kx).clamp(0, rw as i32 - 1) as u32;
                                    let p = snap.get_pixel(sx, sy);
                                    sr += p.r as u64;
                                    sg += p.g as u64;
                                    sb += p.b as u64;
                                    sa += p.a as u64;
                                    cnt += 1;
                                }
                            }
                            if cnt > 0 {
                                let orig = snap.get_pixel((px - x0) as u32, (py - y0) as u32);
                                let br = (sr / cnt) as f32;
                                let bg = (sg / cnt) as f32;
                                let bb = (sb / cnt) as f32;
                                let ba = (sa / cnt) as f32;
                                let nr = (orig.r as f32 * (1.0 - falloff) + br * falloff).round().clamp(0.0, 255.0) as u8;
                                let ng = (orig.g as f32 * (1.0 - falloff) + bg * falloff).round().clamp(0.0, 255.0) as u8;
                                let nb = (orig.b as f32 * (1.0 - falloff) + bb * falloff).round().clamp(0.0, 255.0) as u8;
                                let na = (orig.a as f32 * (1.0 - falloff) + ba * falloff).round().clamp(0.0, 255.0) as u8;
                                buf.set_pixel(px as u32, py as u32, Rgba::new(nr, ng, nb, na));
                            }
                        }
                    }
                }
                BlurMode::Smudge => {
                    // Frosted / crystal scatter blur brush
                    let spread = (2.0 + strength * 10.0).round() as i32;
                    let rw = (x1 - x0 + 1) as u32;
                    let rh = (y1 - y0 + 1) as u32;
                    let snap = buf.crop(x0 as u32, y0 as u32, rw, rh);
                    for py in y0..=y1 {
                        for px in x0..=x1 {
                            let pdx = px as f32 + 0.5 - cx;
                            let pdy = py as f32 + 0.5 - cy;
                            let dist = (pdx * pdx + pdy * pdy).sqrt();
                            if dist > radius {
                                continue;
                            }
                            if let Some(sel) = selection {
                                if !sel.contains(px as u32, py as u32) {
                                    continue;
                                }
                            }
                            let h1 = hash_f32((px as u32).wrapping_mul(374761393) ^ (py as u32).wrapping_mul(668265263) ^ seed);
                            let h2 = hash_f32((px as u32).wrapping_mul(1274126177) ^ (py as u32).wrapping_mul(2246822519) ^ seed);
                            let ox = ((h1 * 2.0 - 1.0) * spread as f32).round() as i32;
                            let oy = ((h2 * 2.0 - 1.0) * spread as f32).round() as i32;
                            let sx = (px - x0 + ox).clamp(0, rw as i32 - 1) as u32;
                            let sy = (py - y0 + oy).clamp(0, rh as i32 - 1) as u32;
                            let orig = snap.get_pixel((px - x0) as u32, (py - y0) as u32);
                            let sample = snap.get_pixel(sx, sy);
                            let blend_f = (0.35 + 0.55 * strength) * (1.0 - dist / radius).clamp(0.2, 1.0);
                            let nr = (orig.r as f32 * (1.0 - blend_f) + sample.r as f32 * blend_f).round().clamp(0.0, 255.0) as u8;
                            let ng = (orig.g as f32 * (1.0 - blend_f) + sample.g as f32 * blend_f).round().clamp(0.0, 255.0) as u8;
                            let nb = (orig.b as f32 * (1.0 - blend_f) + sample.b as f32 * blend_f).round().clamp(0.0, 255.0) as u8;
                            buf.set_pixel(px as u32, py as u32, Rgba::new(nr, ng, nb, orig.a));
                        }
                    }
                }
            }
        }
    }
}

/// Stamp a crisp numbered annotation badge ① ② ③ onto a buffer (Sadeem signature feature!).
pub fn stamp_step_badge(
    buf: &mut PixelBuffer,
    cx: f32,
    cy: f32,
    radius: f32,
    bg_color: Rgba,
    number: u32,
) {
    let r = radius.clamp(10.0, 64.0);
    let pad = r.ceil() as i32 + 3;
    let x0 = (cx.floor() as i32 - pad).max(0);
    let y0 = (cy.floor() as i32 - pad).max(0);
    let x1 = (cx.ceil() as i32 + pad).min(buf.width as i32 - 1);
    let y1 = (cy.ceil() as i32 + pad).min(buf.height as i32 - 1);

    // Draw smooth filled circle with subtle white ring border
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= r + 1.5 {
                let c = if dist <= r - 2.0 {
                    bg_color
                } else if dist <= r {
                    let t = (r - dist).clamp(0.0, 2.0) / 2.0;
                    blend_over(Rgba::WHITE, bg_color.with_alpha((t * 255.0) as u8))
                } else {
                    let a = ((r + 1.5 - dist) / 1.5).clamp(0.0, 1.0);
                    Rgba::WHITE.with_alpha((a * 255.0) as u8)
                };
                buf.blend_pixel(px as u32, py as u32, c);
            }
        }
    }

    // Minimal clean 5x7 bitmap digits for core rendering (UI can also render via Pango)
    let text = number.to_string();
    let scale = (r * 0.14).max(1.2);
    let char_w = 6.0 * scale;
    let total_w = text.len() as f32 * char_w - scale;
    let total_h = 7.0 * scale;
    let start_x = cx - total_w * 0.5;
    let start_y = cy - total_h * 0.5;

    for (idx, ch) in text.chars().enumerate() {
        let glyph = digit_bitmap_5x7(ch);
        let gx = start_x + idx as f32 * char_w;
        for (row_i, row_bits) in glyph.iter().enumerate() {
            for col_i in 0..5 {
                if (row_bits >> (4 - col_i)) & 1 == 1 {
                    let rx0 = (gx + col_i as f32 * scale).floor() as i32;
                    let ry0 = (start_y + row_i as f32 * scale).floor() as i32;
                    let rx1 = (gx + (col_i as f32 + 1.0) * scale).ceil() as i32;
                    let ry1 = (start_y + (row_i as f32 + 1.0) * scale).ceil() as i32;
                    for py in ry0.max(0)..ry1.min(buf.height as i32) {
                        for px in rx0.max(0)..rx1.min(buf.width as i32) {
                            buf.blend_pixel(px as u32, py as u32, Rgba::WHITE);
                        }
                    }
                }
            }
        }
    }
}

fn digit_bitmap_5x7(c: char) -> [u8; 7] {
    match c {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        _ => [0; 7],
    }
}
