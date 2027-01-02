//! Multi-layer stack with Layer Masks, Non-Destructive Adjustment Layers, Layer FX (Drop Shadow,
//! Outer Glow, Stroke), Blend Modes, Background Protection Lock, and parallel rayon compositing.

use crate::buffer::PixelBuffer;
use crate::color::Rgba;
use crate::filters::gaussian_blur;
use rayon::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
}

impl BlendMode {
    pub const ALL: &'static [BlendMode] = &[
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
    ];

    pub fn to_ora_str(self) -> &'static str {
        match self {
            BlendMode::Normal => "svg:src-over",
            BlendMode::Multiply => "svg:multiply",
            BlendMode::Screen => "svg:screen",
            BlendMode::Overlay => "svg:overlay",
            BlendMode::Darken => "svg:darken",
            BlendMode::Lighten => "svg:lighten",
        }
    }

    pub fn from_ora_str(s: &str) -> Self {
        match s.trim() {
            "svg:multiply" => BlendMode::Multiply,
            "svg:screen" => BlendMode::Screen,
            "svg:overlay" => BlendMode::Overlay,
            "svg:darken" => BlendMode::Darken,
            "svg:lighten" => BlendMode::Lighten,
            _ => BlendMode::Normal,
        }
    }
}

/// Non-destructive Adjustment / Lighting layer parameters (Photoshop-style).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdjustmentLayerParams {
    /// Exposure stops (-2.0 .. 2.0)
    pub exposure: f32,
    /// Brightness (-1.0 .. 1.0)
    pub brightness: f32,
    /// Contrast (-0.8 .. 1.5)
    pub contrast: f32,
    /// Saturation (-1.0 .. 1.5)
    pub saturation: f32,
    /// Warmth / Color Temperature (-1.0 cool .. +1.0 warm)
    pub warmth: f32,
    /// Shadows lift (-1.0 .. 1.0)
    pub shadows: f32,
    /// Highlights recovery (-1.0 .. 1.0)
    pub highlights: f32,
    /// Radial lighting vignette (0.0 .. 1.0)
    pub vignette: f32,
}

impl Default for AdjustmentLayerParams {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            warmth: 0.0,
            shadows: 0.0,
            highlights: 0.0,
            vignette: 0.0,
        }
    }
}

/// Non-destructive Photoshop-style Layer Effects (fx).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerEffects {
    pub drop_shadow: bool,
    pub shadow_dx: i32,
    pub shadow_dy: i32,
    pub shadow_blur: u32,
    pub shadow_opacity: f32,
    pub shadow_color: Rgba,

    pub outer_glow: bool,
    pub glow_radius: u32,
    pub glow_opacity: f32,
    pub glow_color: Rgba,

    pub stroke: bool,
    pub stroke_width: u32,
    pub stroke_color: Rgba,
}

impl Default for LayerEffects {
    fn default() -> Self {
        Self {
            drop_shadow: false,
            shadow_dx: 6,
            shadow_dy: 8,
            shadow_blur: 8,
            shadow_opacity: 0.45,
            shadow_color: Rgba::BLACK,
            outer_glow: false,
            glow_radius: 10,
            glow_opacity: 0.65,
            glow_color: Rgba::rgb(255, 224, 130),
            stroke: false,
            stroke_width: 3,
            stroke_color: Rgba::SADEEM_BURGUNDY,
        }
    }
}

impl LayerEffects {
    pub fn any_enabled(&self) -> bool {
        self.drop_shadow || self.outer_glow || self.stroke
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayerKind {
    Raster,
    Adjustment(AdjustmentLayerParams),
}

#[derive(Debug, Clone)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub kind: LayerKind,
    pub visible: bool,
    pub opacity: f32,
    pub blend_mode: BlendMode,
    pub locked: bool,
    /// True for the protected original background photo (triggers Photoshop-style unlock prompt).
    pub is_original: bool,
    pub buffer: PixelBuffer,
    /// Optional Layer Mask (white = visible, black = hidden, gray = partial alpha).
    pub mask: Option<PixelBuffer>,
    pub mask_enabled: bool,
    pub effects: LayerEffects,
}

impl Layer {
    pub fn new(id: u64, name: impl Into<String>, width: u32, height: u32, fill: Rgba) -> Self {
        Self {
            id,
            name: name.into(),
            kind: LayerKind::Raster,
            visible: true,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            locked: false,
            is_original: false,
            buffer: PixelBuffer::new(width, height, fill),
            mask: None,
            mask_enabled: true,
            effects: LayerEffects::default(),
        }
    }

    pub fn from_buffer(id: u64, name: impl Into<String>, buffer: PixelBuffer) -> Self {
        Self {
            id,
            name: name.into(),
            kind: LayerKind::Raster,
            visible: true,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            locked: false,
            is_original: false,
            buffer,
            mask: None,
            mask_enabled: true,
            effects: LayerEffects::default(),
        }
    }

    pub fn new_adjustment(
        id: u64,
        name: impl Into<String>,
        width: u32,
        height: u32,
        params: AdjustmentLayerParams,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind: LayerKind::Adjustment(params),
            visible: true,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            locked: false,
            is_original: false,
            buffer: PixelBuffer::transparent(width, height),
            mask: Some(PixelBuffer::new(width, height, Rgba::WHITE)),
            mask_enabled: true,
            effects: LayerEffects::default(),
        }
    }

    #[inline]
    pub fn mask_alpha_at(&self, x: u32, y: u32) -> f32 {
        if !self.mask_enabled {
            return 1.0;
        }
        let Some(ref m) = self.mask else {
            return 1.0;
        };
        if x >= m.width || y >= m.height {
            return 1.0;
        }
        let px = m.get_pixel(x, y);
        // Luminance of mask pixel (white=255 -> 1.0, black=0 -> 0.0)
        (0.299 * px.r as f32 + 0.587 * px.g as f32 + 0.114 * px.b as f32) / 255.0
    }
}

#[inline]
fn blend_channel(mode: BlendMode, d: f32, s: f32) -> f32 {
    match mode {
        BlendMode::Normal => s,
        BlendMode::Multiply => d * s,
        BlendMode::Screen => 1.0 - (1.0 - d) * (1.0 - s),
        BlendMode::Overlay => {
            if d < 0.5 {
                2.0 * d * s
            } else {
                1.0 - 2.0 * (1.0 - d) * (1.0 - s)
            }
        }
        BlendMode::Darken => d.min(s),
        BlendMode::Lighten => d.max(s),
    }
}

#[inline]
pub fn composite_pixel(dst: Rgba, src: Rgba, opacity: f32, mode: BlendMode) -> Rgba {
    let sa = (src.a as f32 / 255.0) * opacity;
    if sa <= 1e-6 {
        return dst;
    }
    let da = dst.a as f32 / 255.0;
    if da <= 1e-6 {
        return Rgba::new(
            src.r,
            src.g,
            src.b,
            (sa * 255.0).round().clamp(0.0, 255.0) as u8,
        );
    }
    let sr = src.r as f32 / 255.0;
    let sg = src.g as f32 / 255.0;
    let sb = src.b as f32 / 255.0;
    let dr = dst.r as f32 / 255.0;
    let dg = dst.g as f32 / 255.0;
    let db = dst.b as f32 / 255.0;

    let br = blend_channel(mode, dr, sr);
    let bg = blend_channel(mode, dg, sg);
    let bb = blend_channel(mode, db, sb);

    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-6 {
        return Rgba::TRANSPARENT;
    }
    let out_r = (sa * (1.0 - da) * sr + sa * da * br + (1.0 - sa) * da * dr) / out_a;
    let out_g = (sa * (1.0 - da) * sg + sa * da * bg + (1.0 - sa) * da * dg) / out_a;
    let out_b = (sa * (1.0 - da) * sb + sa * da * bb + (1.0 - sa) * da * db) / out_a;

    Rgba::new(
        (out_r * 255.0).round().clamp(0.0, 255.0) as u8,
        (out_g * 255.0).round().clamp(0.0, 255.0) as u8,
        (out_b * 255.0).round().clamp(0.0, 255.0) as u8,
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn apply_adjustment_layer_to(
    dst: &mut PixelBuffer,
    params: &AdjustmentLayerParams,
    layer: &Layer,
) {
    let exp_mult = 2.0_f32.powf(params.exposure.clamp(-2.0, 2.0));
    let bright = params.brightness.clamp(-1.0, 1.0) * 255.0;
    let contrast = ((1.0 + params.contrast.clamp(-0.85, 1.5)).powi(2)).max(0.05);
    let sat = (1.0 + params.saturation.clamp(-1.0, 1.5)).max(0.0);
    let warm = params.warmth.clamp(-1.0, 1.0) * 32.0;
    let shadows = params.shadows.clamp(-1.0, 1.0);
    let highlights = params.highlights.clamp(-1.0, 1.0);
    let vignette = params.vignette.clamp(0.0, 1.0);
    let opacity = layer.opacity.clamp(0.0, 1.0);
    let w = dst.width as usize;
    let wf = dst.width.max(1) as f32;
    let hf = dst.height.max(1) as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let max_d = (cx * cx + cy * cy).sqrt().max(1.0);

    dst.data
        .par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let yf = y as f32 + 0.5;
            for x in 0..w {
                let i = x * 4;
                if row[i + 3] == 0 {
                    continue;
                }
                let weight = opacity * layer.mask_alpha_at(x as u32, y as u32);
                if weight <= 1e-4 {
                    continue;
                }
                let orig_r = row[i] as f32;
                let orig_g = row[i + 1] as f32;
                let orig_b = row[i + 2] as f32;

                let mut r = orig_r * exp_mult;
                let mut g = orig_g * exp_mult;
                let mut b = orig_b * exp_mult;

                // Shadows & Highlights tone lift
                if shadows.abs() > 1e-3 || highlights.abs() > 1e-3 {
                    let lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
                    let sh_w = (1.0 - lum).powi(2);
                    let hi_w = lum.powi(2);
                    let delta = (shadows * sh_w + highlights * hi_w) * 90.0;
                    r += delta;
                    g += delta;
                    b += delta;
                }

                // Contrast & brightness & warmth
                r = (r - 128.0) * contrast + 128.0 + bright + warm;
                g = (g - 128.0) * contrast + 128.0 + bright + warm * 0.25;
                b = (b - 128.0) * contrast + 128.0 + bright - warm;

                // Saturation
                if (sat - 1.0).abs() > 1e-3 {
                    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
                    r = luma + (r - luma) * sat;
                    g = luma + (g - luma) * sat;
                    b = luma + (b - luma) * sat;
                }

                // Radial Vignette lighting
                if vignette > 1e-3 {
                    let dx = (x as f32 + 0.5) - cx;
                    let dy = yf - cy;
                    let norm = ((dx * dx + dy * dy).sqrt() / max_d).clamp(0.0, 1.0);
                    let v_mult = (1.0 - vignette * norm.powf(2.2) * 0.85).clamp(0.1, 1.0);
                    r *= v_mult;
                    g *= v_mult;
                    b *= v_mult;
                }

                r = r.clamp(0.0, 255.0);
                g = g.clamp(0.0, 255.0);
                b = b.clamp(0.0, 255.0);

                row[i] = (orig_r * (1.0 - weight) + r * weight).round().clamp(0.0, 255.0) as u8;
                row[i + 1] = (orig_g * (1.0 - weight) + g * weight).round().clamp(0.0, 255.0) as u8;
                row[i + 2] = (orig_b * (1.0 - weight) + b * weight).round().clamp(0.0, 255.0) as u8;
            }
        });
}

fn render_layer_with_mask(layer: &Layer, width: u32, height: u32) -> PixelBuffer {
    let mut masked = PixelBuffer::transparent(width, height);
    let lw = layer.buffer.width.min(width);
    let lh = layer.buffer.height.min(height);
    for y in 0..lh {
        for x in 0..lw {
            let mut px = layer.buffer.get_pixel(x, y);
            if px.a == 0 {
                continue;
            }
            let ma = layer.mask_alpha_at(x, y);
            if ma <= 1e-4 {
                continue;
            }
            if ma < 0.999 {
                px.a = ((px.a as f32) * ma).round().clamp(0.0, 255.0) as u8;
            }
            masked.set_pixel(x, y, px);
        }
    }
    masked
}

fn render_layer_effects_under(src: &PixelBuffer, fx: &LayerEffects) -> PixelBuffer {
    let w = src.width;
    let h = src.height;
    let mut under = PixelBuffer::transparent(w, h);

    if fx.drop_shadow && fx.shadow_opacity > 0.01 {
        let mut sh = PixelBuffer::transparent(w, h);
        for y in 0..h {
            let ty = y as i32 + fx.shadow_dy;
            if ty < 0 || ty >= h as i32 {
                continue;
            }
            for x in 0..w {
                let tx = x as i32 + fx.shadow_dx;
                if tx < 0 || tx >= w as i32 {
                    continue;
                }
                let a = src.get_pixel(x, y).a;
                if a > 0 {
                    let sa = ((a as f32) * fx.shadow_opacity).round().clamp(0.0, 255.0) as u8;
                    sh.set_pixel(tx as u32, ty as u32, fx.shadow_color.with_alpha(sa));
                }
            }
        }
        if fx.shadow_blur > 0 {
            gaussian_blur(&mut sh, fx.shadow_blur.min(24), None);
        }
        under.blit_over(&sh, 0, 0, 1.0);
    }

    if fx.outer_glow && fx.glow_opacity > 0.01 {
        let mut gl = PixelBuffer::transparent(w, h);
        for y in 0..h {
            for x in 0..w {
                let a = src.get_pixel(x, y).a;
                if a > 0 {
                    let ga = ((a as f32) * fx.glow_opacity).round().clamp(0.0, 255.0) as u8;
                    gl.set_pixel(x, y, fx.glow_color.with_alpha(ga));
                }
            }
        }
        if fx.glow_radius > 0 {
            gaussian_blur(&mut gl, fx.glow_radius.min(28), None);
        }
        under.blit_over(&gl, 0, 0, 1.0);
    }

    if fx.stroke && fx.stroke_width > 0 {
        let r = fx.stroke_width.clamp(1, 20) as i32;
        let r_sq = r * r;
        let mut st = PixelBuffer::transparent(w, h);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if src.get_pixel(x as u32, y as u32).a > 128 {
                    continue;
                }
                let mut max_a = 0u8;
                'outer: for ky in -r..=r {
                    let sy = y + ky;
                    if sy < 0 || sy >= h as i32 {
                        continue;
                    }
                    for kx in -r..=r {
                        if kx * kx + ky * ky > r_sq {
                            continue;
                        }
                        let sx = x + kx;
                        if sx < 0 || sx >= w as i32 {
                            continue;
                        }
                        let a = src.get_pixel(sx as u32, sy as u32).a;
                        if a > max_a {
                            max_a = a;
                            if max_a == 255 {
                                break 'outer;
                            }
                        }
                    }
                }
                if max_a > 0 {
                    st.set_pixel(x as u32, y as u32, fx.stroke_color.with_alpha(max_a));
                }
            }
        }
        under.blit_over(&st, 0, 0, 1.0);
    }

    under
}

/// Composite all visible layers (bottom-to-top) including Layer Masks, Adjustment Layers, and Layer FX.
pub fn composite_layers(layers: &[Layer], width: u32, height: u32) -> PixelBuffer {
    let mut out = PixelBuffer::transparent(width, height);
    composite_layers_onto(&mut out, layers);
    out
}

fn composite_layers_onto(out: &mut PixelBuffer, layers: &[Layer]) {
    let width = out.width;
    let height = out.height;
    let row_bytes = (width as usize) * 4;

    for layer in layers {
        if !layer.visible || layer.opacity <= 0.001 {
            continue;
        }
        match layer.kind {
            LayerKind::Adjustment(ref params) => {
                apply_adjustment_layer_to(out, params, layer);
            }
            LayerKind::Raster => {
                if layer.effects.any_enabled() {
                    let masked = render_layer_with_mask(layer, width, height);
                    let fx_under = render_layer_effects_under(&masked, &layer.effects);
                    out.blit_over(&fx_under, 0, 0, layer.opacity);
                    let opacity = layer.opacity.clamp(0.0, 1.0);
                    let mode = layer.blend_mode;
                    out.data
                        .par_chunks_exact_mut(row_bytes)
                        .enumerate()
                        .for_each(|(y, out_row)| {
                            let src_start = y * (width as usize) * 4;
                            let src_row = &masked.data[src_start..src_start + row_bytes];
                            for x in 0..width as usize {
                                let i = x * 4;
                                if src_row[i + 3] == 0 {
                                    continue;
                                }
                                let dst = Rgba::from_slice(&out_row[i..i + 4]);
                                let src = Rgba::from_slice(&src_row[i..i + 4]);
                                let merged = composite_pixel(dst, src, opacity, mode);
                                out_row[i..i + 4].copy_from_slice(&merged.to_array());
                            }
                        });
                } else {
                    let opacity = layer.opacity.clamp(0.0, 1.0);
                    let mode = layer.blend_mode;
                    let lw = layer.buffer.width.min(width) as usize;
                    let lh = layer.buffer.height.min(height) as usize;
                    let has_mask = layer.mask.is_some() && layer.mask_enabled;

                    out.data
                        .par_chunks_exact_mut(row_bytes)
                        .enumerate()
                        .for_each(|(y, out_row)| {
                            if y >= lh {
                                return;
                            }
                            let src_row_start = y * (layer.buffer.width as usize) * 4;
                            let src_row = &layer.buffer.data[src_row_start..src_row_start + lw * 4];
                            for x in 0..lw {
                                let i = x * 4;
                                if src_row[i + 3] == 0 {
                                    continue;
                                }
                                let eff_op = if has_mask {
                                    opacity * layer.mask_alpha_at(x as u32, y as u32)
                                } else {
                                    opacity
                                };
                                if eff_op <= 1e-4 {
                                    continue;
                                }
                                let dst = Rgba::from_slice(&out_row[i..i + 4]);
                                let src = Rgba::from_slice(&src_row[i..i + 4]);
                                let merged = composite_pixel(dst, src, eff_op, mode);
                                out_row[i..i + 4].copy_from_slice(&merged.to_array());
                            }
                        });
                }
            }
        }
    }
}

fn downscale_layer_for_proxy(layer: &Layer, doc_w: u32, doc_h: u32, pw: u32, ph: u32) -> Layer {
    let scale_x = pw as f32 / doc_w.max(1) as f32;
    let scale_y = ph as f32 / doc_h.max(1) as f32;
    let scale_r = scale_x.min(scale_y);
    let buffer = match layer.kind {
        LayerKind::Adjustment(_) => PixelBuffer::transparent(1, 1),
        LayerKind::Raster => {
            if layer.buffer.width == doc_w && layer.buffer.height == doc_h {
                layer.buffer.downscale_fast(pw, ph)
            } else {
                let lw = ((layer.buffer.width as f32 * scale_x).round() as u32).max(1);
                let lh = ((layer.buffer.height as f32 * scale_y).round() as u32).max(1);
                layer.buffer.downscale_fast(lw, lh)
            }
        }
    };
    let mask = if layer.mask_enabled {
        layer.mask.as_ref().map(|m| m.downscale_fast(pw, ph))
    } else {
        None
    };
    let mut effects = layer.effects.clone();
    if effects.any_enabled() && scale_r < 0.999 {
        effects.shadow_dx = ((effects.shadow_dx as f32) * scale_x).round() as i32;
        effects.shadow_dy = ((effects.shadow_dy as f32) * scale_y).round() as i32;
        effects.shadow_blur = ((effects.shadow_blur as f32) * scale_r).round() as u32;
        effects.glow_radius = ((effects.glow_radius as f32) * scale_r).round() as u32;
        effects.stroke_width = ((effects.stroke_width as f32) * scale_r).round().max(1.0) as u32;
    }
    Layer {
        id: layer.id,
        name: layer.name.clone(),
        kind: layer.kind.clone(),
        visible: layer.visible,
        opacity: layer.opacity,
        blend_mode: layer.blend_mode,
        locked: layer.locked,
        is_original: layer.is_original,
        buffer,
        mask,
        mask_enabled: layer.mask_enabled,
        effects,
    }
}

/// Screen-sized proxy cache for real-time interactive adjustment slider previews on large images.
/// Pre-composites layers below the active adjustment layer once at proxy resolution so every
/// drag tick only evaluates the adjustment layer (+ any visible layers above it) at screen size.
#[derive(Clone)]
pub struct AdjustmentPreviewProxy {
    pub layer_index: usize,
    pub width: u32,
    pub height: u32,
    base: PixelBuffer,
    adj_layer_template: Layer,
    above_layers: Vec<Layer>,
}

impl AdjustmentPreviewProxy {
    pub fn build(
        layers: &[Layer],
        doc_w: u32,
        doc_h: u32,
        adj_index: usize,
        max_w: u32,
        max_h: u32,
    ) -> Option<Self> {
        let adj_layer = layers.get(adj_index)?;
        if !matches!(adj_layer.kind, LayerKind::Adjustment(_)) {
            return None;
        }
        let mw = max_w.max(64);
        let mh = max_h.max(64);
        let scale = (mw as f64 / doc_w.max(1) as f64)
            .min(mh as f64 / doc_h.max(1) as f64)
            .min(1.0);
        let pw = ((doc_w as f64 * scale).round() as u32).max(1).min(doc_w);
        let ph = ((doc_h as f64 * scale).round() as u32).max(1).min(doc_h);

        let below: Vec<Layer> = layers[..adj_index]
            .iter()
            .filter(|l| l.visible && l.opacity > 0.001)
            .map(|l| downscale_layer_for_proxy(l, doc_w, doc_h, pw, ph))
            .collect();
        let base = composite_layers(&below, pw, ph);

        let adj_layer_template = downscale_layer_for_proxy(adj_layer, doc_w, doc_h, pw, ph);

        let above_layers: Vec<Layer> = layers[adj_index + 1..]
            .iter()
            .filter(|l| l.visible && l.opacity > 0.001)
            .map(|l| downscale_layer_for_proxy(l, doc_w, doc_h, pw, ph))
            .collect();

        Some(Self {
            layer_index: adj_index,
            width: pw,
            height: ph,
            base,
            adj_layer_template,
            above_layers,
        })
    }

    /// Render a screen-sized preview for `params` without touching full-resolution document data.
    pub fn render(&self, params: &AdjustmentLayerParams) -> PixelBuffer {
        let mut out = self.base.clone();
        if self.adj_layer_template.visible && self.adj_layer_template.opacity > 0.001 {
            apply_adjustment_layer_to(&mut out, params, &self.adj_layer_template);
        }
        if !self.above_layers.is_empty() {
            composite_layers_onto(&mut out, &self.above_layers);
        }
        out
    }
}
