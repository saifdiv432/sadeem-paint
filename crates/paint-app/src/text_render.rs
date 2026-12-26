//! Pango + Cairo text rasterizer with full Arabic, Urdu, Persian, Pashto, RTL & BiDi shaping.

use cairo::{Context, Format, ImageSurface};
use pango::{Alignment, AttrList, FontDescription, Style, Underline, Weight};
use sadeem_paint_core::buffer::PixelBuffer;
use sadeem_paint_core::color::Rgba;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextSpec {
    pub text: String,
    pub font_family: String,
    pub font_size: f64,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub align: TextAlign,
    pub color: Rgba,
    pub opaque_bg: bool,
    pub bg_color: Rgba,
    pub max_width_px: Option<i32>,
}

impl Default for TextSpec {
    fn default() -> Self {
        Self {
            text: String::new(),
            font_family: "Sans".to_string(),
            font_size: 28.0,
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            align: TextAlign::Start,
            color: Rgba::BLACK,
            opaque_bg: false,
            bg_color: Rgba::WHITE,
            max_width_px: None,
        }
    }
}

/// Render shaped Unicode/Arabic/RTL text via Pango+Cairo into a straight-RGBA PixelBuffer.
pub fn render_text_to_buffer(spec: &TextSpec) -> Option<PixelBuffer> {
    if spec.text.is_empty() {
        return None;
    }
    // 1. Measure layout extents on a tiny scratch surface
    let scratch = ImageSurface::create(Format::ARgb32, 8, 8).ok()?;
    let cr_m = Context::new(&scratch).ok()?;
    let layout = pangocairo::functions::create_layout(&cr_m);
    configure_layout(&layout, spec);
    let (lw, lh) = layout.pixel_size();
    let pad = 8i32;
    let w = (lw + pad * 2).clamp(4, 8192);
    let h = (lh + pad * 2).clamp(4, 8192);

    // 2. Render onto properly sized ARgb32 premultiplied Cairo surface
    let mut surface = ImageSurface::create(Format::ARgb32, w, h).ok()?;
    {
        let cr = Context::new(&surface).ok()?;
        if spec.opaque_bg && spec.bg_color.a > 0 {
            cr.set_source_rgba(
                spec.bg_color.r as f64 / 255.0,
                spec.bg_color.g as f64 / 255.0,
                spec.bg_color.b as f64 / 255.0,
                spec.bg_color.a as f64 / 255.0,
            );
            let _ = cr.paint();
        }
        let draw_layout = pangocairo::functions::create_layout(&cr);
        configure_layout(&draw_layout, spec);
        cr.set_source_rgba(
            spec.color.r as f64 / 255.0,
            spec.color.g as f64 / 255.0,
            spec.color.b as f64 / 255.0,
            spec.color.a as f64 / 255.0,
        );
        cr.move_to(pad as f64, pad as f64);
        pangocairo::functions::show_layout(&cr, &draw_layout);
    }
    surface.flush();
    let stride = surface.stride() as usize;
    let data = surface.data().ok()?;

    // 3. Convert Cairo native-endian premultiplied ARGB32 (BGRA on little-endian) -> straight RGBA8
    let mut out = PixelBuffer::transparent(w as u32, h as u32);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let idx = y * stride + x * 4;
            let b = data[idx];
            let g = data[idx + 1];
            let r = data[idx + 2];
            let a = data[idx + 3];
            if a == 0 {
                continue;
            }
            let af = a as f32 / 255.0;
            let sr = ((r as f32 / af).round()).clamp(0.0, 255.0) as u8;
            let sg = ((g as f32 / af).round()).clamp(0.0, 255.0) as u8;
            let sb = ((b as f32 / af).round()).clamp(0.0, 255.0) as u8;
            out.set_pixel(x as u32, y as u32, Rgba::new(sr, sg, sb, a));
        }
    }
    Some(out)
}

fn configure_layout(layout: &pango::Layout, spec: &TextSpec) {
    let mut desc = FontDescription::new();
    desc.set_family(&spec.font_family);
    desc.set_size((spec.font_size.clamp(6.0, 400.0) * pango::SCALE as f64) as i32);
    desc.set_weight(if spec.bold { Weight::Bold } else { Weight::Normal });
    desc.set_style(if spec.italic { Style::Italic } else { Style::Normal });
    layout.set_font_description(Some(&desc));
    layout.set_auto_dir(true);
    layout.set_alignment(match spec.align {
        TextAlign::Start => Alignment::Left,
        TextAlign::Center => Alignment::Center,
        TextAlign::End => Alignment::Right,
    });
    if let Some(mw) = spec.max_width_px {
        layout.set_width(mw.max(24) * pango::SCALE);
        layout.set_wrap(pango::WrapMode::WordChar);
    }
    let attrs = AttrList::new();
    if spec.underline {
        attrs.insert(pango::AttrInt::new_underline(Underline::Single));
    }
    if spec.strikethrough {
        attrs.insert(pango::AttrInt::new_strikethrough(true));
    }
    layout.set_attributes(Some(&attrs));
    layout.set_text(&spec.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arabic_and_ltr_pango_text_renders_pixels() {
        for (txt, align) in [
            ("رسّام سديم 45", TextAlign::End),
            ("Sadeem Paint", TextAlign::Center),
        ] {
            let spec = TextSpec {
                text: txt.to_string(),
                font_size: 28.0,
                bold: true,
                align,
                color: Rgba::SADEEM_BURGUNDY,
                ..TextSpec::default()
            };
            let buf = render_text_to_buffer(&spec).expect("Pango text should render");
            assert!(buf.width > 20 && buf.height > 15);
            assert!(buf.data.chunks_exact(4).any(|px| px[3] > 100));
        }
    }
}
