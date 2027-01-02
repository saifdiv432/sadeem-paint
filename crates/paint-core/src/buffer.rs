//! Straight RGBA8 pixel buffer with fast transforms and image I/O.

use crate::color::{blend_over, Rgba};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use rayon::prelude::*;
use std::io::Cursor;
use std::path::Path;

/// Preserved JPEG metadata segments (EXIF APP1 with Orientation reset to 1, and ICC_PROFILE APP2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JpegMetadata {
    /// List of `(marker_second_byte, payload_bytes)` (e.g. `0xE1` APP1, `0xE2` APP2).
    pub segments: Vec<(u8, Vec<u8>)>,
}

/// Patch TIFF Orientation tag (0x0112) inside an EXIF APP1 payload (`Exif\0\0...`) to `1` (upright),
/// because pixel data has already been physically transposed upon load.
fn reset_exif_orientation_to_1(payload: &mut [u8]) {
    if payload.len() < 14 || &payload[0..6] != b"Exif\0\0" {
        return;
    }
    let tiff = &mut payload[6..];
    if tiff.len() < 8 {
        return;
    }
    let le = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return,
    };
    let read_u16 = |b: &[u8], off: usize| -> Option<u16> {
        let s = b.get(off..off + 2)?;
        Some(if le {
            u16::from_le_bytes([s[0], s[1]])
        } else {
            u16::from_be_bytes([s[0], s[1]])
        })
    };
    let read_u32 = |b: &[u8], off: usize| -> Option<u32> {
        let s = b.get(off..off + 4)?;
        Some(if le {
            u32::from_le_bytes([s[0], s[1], s[2], s[3]])
        } else {
            u32::from_be_bytes([s[0], s[1], s[2], s[3]])
        })
    };
    if read_u16(tiff, 2) != Some(42) {
        return;
    }
    let Some(ifd0_off) = read_u32(tiff, 4).map(|v| v as usize) else {
        return;
    };
    let Some(count) = read_u16(tiff, ifd0_off).map(|v| v as usize) else {
        return;
    };
    for i in 0..count {
        let entry_off = ifd0_off + 2 + i * 12;
        if entry_off + 12 > tiff.len() {
            break;
        }
        if read_u16(tiff, entry_off) == Some(0x0112) {
            if read_u16(tiff, entry_off + 2) == Some(3) {
                let one = if le { 1u16.to_le_bytes() } else { 1u16.to_be_bytes() };
                tiff[entry_off + 8] = one[0];
                tiff[entry_off + 9] = one[1];
            }
            break;
        }
    }
}

/// Extract EXIF (`APP1`) and ICC profile (`APP2`) segments from a raw JPEG byte slice.
pub fn extract_jpeg_metadata(bytes: &[u8]) -> Option<JpegMetadata> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut segments = Vec::new();
    let mut i = 2usize;
    while i + 3 < bytes.len() {
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            continue;
        }
        if i + 2 > bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        let payload = &bytes[i + 2..i + seg_len];
        if marker == 0xE1 && payload.starts_with(b"Exif\0\0") {
            let mut copy = payload.to_vec();
            reset_exif_orientation_to_1(&mut copy);
            segments.push((0xE1, copy));
        } else if marker == 0xE2 && payload.starts_with(b"ICC_PROFILE\0") {
            segments.push((0xE2, payload.to_vec()));
        }
        i += seg_len;
    }
    if segments.is_empty() {
        None
    } else {
        Some(JpegMetadata { segments })
    }
}

/// Inject preserved EXIF (`APP1`) and ICC (`APP2`) segments right after the JPEG SOI marker (`FF D8`).
pub fn inject_jpeg_metadata(jpeg: &[u8], meta: &JpegMetadata) -> Vec<u8> {
    if meta.segments.is_empty() || jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return jpeg.to_vec();
    }
    let extra: usize = meta.segments.iter().map(|(_, p)| p.len() + 4).sum();
    let mut out = Vec::with_capacity(jpeg.len() + extra);
    out.extend_from_slice(&jpeg[0..2]);
    for (marker, payload) in &meta.segments {
        if payload.len() + 2 <= u16::MAX as usize {
            out.push(0xFF);
            out.push(*marker);
            let len_bytes = ((payload.len() + 2) as u16).to_be_bytes();
            out.extend_from_slice(&len_bytes);
            out.extend_from_slice(payload);
        }
    }
    out.extend_from_slice(&jpeg[2..]);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelBuffer {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeFilter {
    Nearest,
    Bilinear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasAnchor {
    TopLeft,
    Center,
}

impl PixelBuffer {
    pub fn new(width: u32, height: u32, fill: Rgba) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let len = (w as usize) * (h as usize) * 4;
        let mut data = vec![0u8; len];
        if fill != Rgba::TRANSPARENT {
            let px = fill.to_array();
            for chunk in data.chunks_exact_mut(4) {
                chunk.copy_from_slice(&px);
            }
        }
        Self {
            width: w,
            height: h,
            data,
        }
    }

    pub fn transparent(width: u32, height: u32) -> Self {
        Self::new(width, height, Rgba::TRANSPARENT)
    }

    pub fn from_raw(width: u32, height: u32, data: Vec<u8>) -> Option<Self> {
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        if data.len() != expected || width == 0 || height == 0 {
            return None;
        }
        Some(Self {
            width,
            height,
            data,
        })
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    #[inline]
    pub fn get_pixel(&self, x: u32, y: u32) -> Rgba {
        if x >= self.width || y >= self.height {
            return Rgba::TRANSPARENT;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        Rgba::from_slice(&self.data[idx..idx + 4])
    }

    #[inline]
    pub fn set_pixel(&mut self, x: u32, y: u32, c: Rgba) {
        if x >= self.width || y >= self.height {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        self.data[idx..idx + 4].copy_from_slice(&c.to_array());
    }

    #[inline]
    pub fn blend_pixel(&mut self, x: u32, y: u32, src: Rgba) {
        if x >= self.width || y >= self.height || src.a == 0 {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        let dst = Rgba::from_slice(&self.data[idx..idx + 4]);
        let out = blend_over(dst, src);
        self.data[idx..idx + 4].copy_from_slice(&out.to_array());
    }

    pub fn fill(&mut self, c: Rgba) {
        let px = c.to_array();
        for chunk in self.data.chunks_exact_mut(4) {
            chunk.copy_from_slice(&px);
        }
    }

    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    /// Return a copy of this buffer shifted by signed pixel offset `(dx, dy)`, filling exposed edges with `fill`.
    pub fn shifted(&self, dx: i32, dy: i32, fill: Rgba) -> Self {
        if dx == 0 && dy == 0 {
            return self.clone();
        }
        let mut out = Self::new(self.width, self.height, fill);
        let w = self.width as i32;
        let h = self.height as i32;
        let src_x0 = (-dx).max(0);
        let src_y0 = (-dy).max(0);
        let src_x1 = (w - dx).min(w);
        let src_y1 = (h - dy).min(h);
        if src_x0 >= src_x1 || src_y0 >= src_y1 {
            return out;
        }
        let copy_w = (src_x1 - src_x0) as usize * 4;
        for sy in src_y0..src_y1 {
            let ty = (sy + dy) as usize;
            let src_start = ((sy as usize) * (self.width as usize) + (src_x0 as usize)) * 4;
            let dst_start = (ty * (self.width as usize) + ((src_x0 + dx) as usize)) * 4;
            out.data[dst_start..dst_start + copy_w]
                .copy_from_slice(&self.data[src_start..src_start + copy_w]);
        }
        out
    }

    /// Blit another buffer onto self at signed offset `(dx, dy)`.
    pub fn blit_over(&mut self, src: &PixelBuffer, dx: i32, dy: i32, opacity: f32) {
        let opacity = opacity.clamp(0.0, 1.0);
        if opacity <= 0.0 {
            return;
        }
        for sy in 0..src.height {
            let ty = dy + sy as i32;
            if ty < 0 || ty >= self.height as i32 {
                continue;
            }
            for sx in 0..src.width {
                let tx = dx + sx as i32;
                if tx < 0 || tx >= self.width as i32 {
                    continue;
                }
                let mut px = src.get_pixel(sx, sy);
                if px.a == 0 {
                    continue;
                }
                if opacity < 0.999 {
                    px.a = ((px.a as f32) * opacity).round().clamp(0.0, 255.0) as u8;
                }
                self.blend_pixel(tx as u32, ty as u32, px);
            }
        }
    }

    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Self {
        let x0 = x.min(self.width.saturating_sub(1));
        let y0 = y.min(self.height.saturating_sub(1));
        let cw = w.max(1).min(self.width - x0);
        let ch = h.max(1).min(self.height - y0);
        let mut out = Self::transparent(cw, ch);
        for row in 0..ch {
            let src_start = (((y0 + row) as usize) * (self.width as usize) + (x0 as usize)) * 4;
            let dst_start = (row as usize) * (cw as usize) * 4;
            let bytes = (cw as usize) * 4;
            out.data[dst_start..dst_start + bytes]
                .copy_from_slice(&self.data[src_start..src_start + bytes]);
        }
        out
    }

    pub fn resize_canvas(&self, new_w: u32, new_h: u32, anchor: CanvasAnchor, bg: Rgba) -> Self {
        let nw = new_w.max(1);
        let nh = new_h.max(1);
        let mut out = Self::new(nw, nh, bg);
        let (ox, oy) = match anchor {
            CanvasAnchor::TopLeft => (0i32, 0i32),
            CanvasAnchor::Center => (
                (nw as i32 - self.width as i32) / 2,
                (nh as i32 - self.height as i32) / 2,
            ),
        };
        for sy in 0..self.height {
            let dy = sy as i32 + oy;
            if dy < 0 || dy >= nh as i32 {
                continue;
            }
            for sx in 0..self.width {
                let dx = sx as i32 + ox;
                if dx < 0 || dx >= nw as i32 {
                    continue;
                }
                out.set_pixel(dx as u32, dy as u32, self.get_pixel(sx, sy));
            }
        }
        out
    }

    /// Fast parallel bilinear downscale for screen-sized interactive previews.
    /// Samples only destination pixels across all CPU cores (never scans the full source buffer).
    pub fn downscale_fast(&self, new_w: u32, new_h: u32) -> Self {
        let nw = new_w.max(1);
        let nh = new_h.max(1);
        if nw == self.width && nh == self.height {
            return self.clone();
        }
        let mut out = Self::transparent(nw, nh);
        let sw = self.width as usize;
        let sh = self.height as usize;
        if sw == 0 || sh == 0 {
            return out;
        }
        let row_bytes = (nw as usize) * 4;
        let x_scale = self.width as f32 / nw as f32;
        let y_scale = self.height as f32 / nh as f32;
        let max_sx = (sw - 1) as f32;
        let max_sy = (sh - 1) as f32;

        out.data
            .par_chunks_exact_mut(row_bytes)
            .enumerate()
            .for_each(|(dy, dst_row)| {
                let fy = ((dy as f32 + 0.5) * y_scale - 0.5).clamp(0.0, max_sy);
                let y0 = fy.floor() as usize;
                let y1 = (y0 + 1).min(sh - 1);
                let wy = fy - y0 as f32;
                let wy0 = 1.0 - wy;
                let srow0 = y0 * sw * 4;
                let srow1 = y1 * sw * 4;
                for dx in 0..nw as usize {
                    let fx = ((dx as f32 + 0.5) * x_scale - 0.5).clamp(0.0, max_sx);
                    let x0 = fx.floor() as usize;
                    let x1 = (x0 + 1).min(sw - 1);
                    let wx = fx - x0 as f32;
                    let wx0 = 1.0 - wx;
                    let i00 = srow0 + x0 * 4;
                    let i10 = srow0 + x1 * 4;
                    let i01 = srow1 + x0 * 4;
                    let i11 = srow1 + x1 * 4;
                    let a00 = self.data[i00 + 3];
                    let a10 = self.data[i10 + 3];
                    let a01 = self.data[i01 + 3];
                    let a11 = self.data[i11 + 3];
                    let di = dx * 4;
                    let w00 = wx0 * wy0;
                    let w10 = wx * wy0;
                    let w01 = wx0 * wy;
                    let w11 = wx * wy;
                    if a00 == 255 && a10 == 255 && a01 == 255 && a11 == 255 {
                        dst_row[di] = (self.data[i00] as f32 * w00
                            + self.data[i10] as f32 * w10
                            + self.data[i01] as f32 * w01
                            + self.data[i11] as f32 * w11)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        dst_row[di + 1] = (self.data[i00 + 1] as f32 * w00
                            + self.data[i10 + 1] as f32 * w10
                            + self.data[i01 + 1] as f32 * w01
                            + self.data[i11 + 1] as f32 * w11)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        dst_row[di + 2] = (self.data[i00 + 2] as f32 * w00
                            + self.data[i10 + 2] as f32 * w10
                            + self.data[i01 + 2] as f32 * w01
                            + self.data[i11 + 2] as f32 * w11)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        dst_row[di + 3] = 255;
                    } else {
                        let fa00 = a00 as f32 / 255.0 * w00;
                        let fa10 = a10 as f32 / 255.0 * w10;
                        let fa01 = a01 as f32 / 255.0 * w01;
                        let fa11 = a11 as f32 / 255.0 * w11;
                        let a_sum = fa00 + fa10 + fa01 + fa11;
                        if a_sum > 1e-5 {
                            let inv = 1.0 / a_sum;
                            dst_row[di] = ((self.data[i00] as f32 * fa00
                                + self.data[i10] as f32 * fa10
                                + self.data[i01] as f32 * fa01
                                + self.data[i11] as f32 * fa11)
                                * inv)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            dst_row[di + 1] = ((self.data[i00 + 1] as f32 * fa00
                                + self.data[i10 + 1] as f32 * fa10
                                + self.data[i01 + 1] as f32 * fa01
                                + self.data[i11 + 1] as f32 * fa11)
                                * inv)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            dst_row[di + 2] = ((self.data[i00 + 2] as f32 * fa00
                                + self.data[i10 + 2] as f32 * fa10
                                + self.data[i01 + 2] as f32 * fa01
                                + self.data[i11 + 2] as f32 * fa11)
                                * inv)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                            dst_row[di + 3] = (a_sum * 255.0).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            });
        out
    }

    pub fn scale(&self, new_w: u32, new_h: u32, filter: ResizeFilter) -> Self {
        let nw = new_w.max(1);
        let nh = new_h.max(1);
        if nw == self.width && nh == self.height {
            return self.clone();
        }
        let mut out = Self::transparent(nw, nh);
        match filter {
            ResizeFilter::Nearest => {
                for dy in 0..nh {
                    let sy = ((dy as u64 * self.height as u64) / nh as u64).min(self.height as u64 - 1) as u32;
                    for dx in 0..nw {
                        let sx = ((dx as u64 * self.width as u64) / nw as u64).min(self.width as u64 - 1) as u32;
                        out.set_pixel(dx, dy, self.get_pixel(sx, sy));
                    }
                }
            }
            ResizeFilter::Bilinear => {
                let x_scale = self.width as f32 / nw as f32;
                let y_scale = self.height as f32 / nh as f32;
                for dy in 0..nh {
                    let fy = (dy as f32 + 0.5) * y_scale - 0.5;
                    let y0 = (fy.floor() as i32).clamp(0, self.height as i32 - 1) as u32;
                    let y1 = (y0 + 1).min(self.height - 1);
                    let wy = (fy - y0 as f32).clamp(0.0, 1.0);
                    for dx in 0..nw {
                        let fx = (dx as f32 + 0.5) * x_scale - 0.5;
                        let x0 = (fx.floor() as i32).clamp(0, self.width as i32 - 1) as u32;
                        let x1 = (x0 + 1).min(self.width - 1);
                        let wx = (fx - x0 as f32).clamp(0.0, 1.0);

                        let c00 = self.get_pixel(x0, y0);
                        let c10 = self.get_pixel(x1, y0);
                        let c01 = self.get_pixel(x0, y1);
                        let c11 = self.get_pixel(x1, y1);

                        let w00 = (1.0 - wx) * (1.0 - wy);
                        let w10 = wx * (1.0 - wy);
                        let w01 = (1.0 - wx) * wy;
                        let w11 = wx * wy;

                        // Premultiplied bilinear avoids dark halos around transparency
                        let a00 = c00.a as f32 / 255.0;
                        let a10 = c10.a as f32 / 255.0;
                        let a01 = c01.a as f32 / 255.0;
                        let a11 = c11.a as f32 / 255.0;

                        let out_a = w00 * a00 + w10 * a10 + w01 * a01 + w11 * a11;
                        if out_a <= 1e-6 {
                            out.set_pixel(dx, dy, Rgba::TRANSPARENT);
                        } else {
                            let r = (w00 * c00.r as f32 * a00
                                + w10 * c10.r as f32 * a10
                                + w01 * c01.r as f32 * a01
                                + w11 * c11.r as f32 * a11)
                                / out_a;
                            let g = (w00 * c00.g as f32 * a00
                                + w10 * c10.g as f32 * a10
                                + w01 * c01.g as f32 * a01
                                + w11 * c11.g as f32 * a11)
                                / out_a;
                            let b = (w00 * c00.b as f32 * a00
                                + w10 * c10.b as f32 * a10
                                + w01 * c01.b as f32 * a01
                                + w11 * c11.b as f32 * a11)
                                / out_a;
                            out.set_pixel(
                                dx,
                                dy,
                                Rgba::new(
                                    r.round().clamp(0.0, 255.0) as u8,
                                    g.round().clamp(0.0, 255.0) as u8,
                                    b.round().clamp(0.0, 255.0) as u8,
                                    (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
                                ),
                            );
                        }
                    }
                }
            }
        }
        out
    }

    pub fn flip_horizontal(&self) -> Self {
        let mut out = Self::transparent(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set_pixel(self.width - 1 - x, y, self.get_pixel(x, y));
            }
        }
        out
    }

    pub fn flip_vertical(&self) -> Self {
        let mut out = Self::transparent(self.width, self.height);
        let row_bytes = (self.width as usize) * 4;
        for y in 0..self.height {
            let src_start = (y as usize) * row_bytes;
            let dst_start = ((self.height - 1 - y) as usize) * row_bytes;
            out.data[dst_start..dst_start + row_bytes]
                .copy_from_slice(&self.data[src_start..src_start + row_bytes]);
        }
        out
    }

    pub fn rotate_90_cw(&self) -> Self {
        let mut out = Self::transparent(self.height, self.width);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set_pixel(self.height - 1 - y, x, self.get_pixel(x, y));
            }
        }
        out
    }

    pub fn rotate_90_ccw(&self) -> Self {
        let mut out = Self::transparent(self.height, self.width);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set_pixel(y, self.width - 1 - x, self.get_pixel(x, y));
            }
        }
        out
    }

    pub fn rotate_180(&self) -> Self {
        let mut out = Self::transparent(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set_pixel(self.width - 1 - x, self.height - 1 - y, self.get_pixel(x, y));
            }
        }
        out
    }

    /// Arbitrary angle rotation (degrees clockwise) with bilinear sampling.
    pub fn rotate_angle(&self, degrees: f32) -> Self {
        let rad = degrees.to_radians();
        let cos = rad.cos();
        let sin = rad.sin();
        let w = self.width as f32;
        let h = self.height as f32;
        let new_w = (w * cos.abs() + h * sin.abs()).ceil().max(1.0) as u32;
        let new_h = (w * sin.abs() + h * cos.abs()).ceil().max(1.0) as u32;
        let cx_old = w * 0.5;
        let cy_old = h * 0.5;
        let cx_new = new_w as f32 * 0.5;
        let cy_new = new_h as f32 * 0.5;

        let mut out = Self::transparent(new_w, new_h);
        for dy in 0..new_h {
            let ry = dy as f32 + 0.5 - cy_new;
            for dx in 0..new_w {
                let rx = dx as f32 + 0.5 - cx_new;
                let sx = rx * cos + ry * sin + cx_old - 0.5;
                let sy = -rx * sin + ry * cos + cy_old - 0.5;
                if let Some(c) = self.sample_bilinear(sx, sy) {
                    out.set_pixel(dx, dy, c);
                }
            }
        }
        out
    }

    /// Skew image horizontally and vertically by degrees (matches Windows Paint Resize & Skew).
    pub fn skew(&self, deg_x: f32, deg_y: f32) -> Self {
        let tx = deg_x.clamp(-85.0, 85.0).to_radians().tan();
        let ty = deg_y.clamp(-85.0, 85.0).to_radians().tan();
        if tx.abs() < 1e-5 && ty.abs() < 1e-5 {
            return self.clone();
        }
        let w = self.width as f32;
        let h = self.height as f32;
        let corners = [(0.0f32, 0.0f32), (w, 0.0), (0.0, h), (w, h)];
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for (x, y) in corners {
            let nx = x + tx * y;
            let ny = y + ty * x;
            min_x = min_x.min(nx);
            max_x = max_x.max(nx);
            min_y = min_y.min(ny);
            max_y = max_y.max(ny);
        }
        let det = 1.0 - tx * ty;
        if det.abs() < 1e-4 {
            return self.clone();
        }
        let nw = (max_x - min_x).ceil().clamp(1.0, 8192.0) as u32;
        let nh = (max_y - min_y).ceil().clamp(1.0, 8192.0) as u32;
        let mut out = Self::transparent(nw, nh);
        for dy in 0..nh {
            let py = dy as f32 + min_y;
            for dx in 0..nw {
                let px = dx as f32 + min_x;
                let sx = (px - tx * py) / det;
                let sy = (py - ty * px) / det;
                if let Some(c) = self.sample_bilinear(sx, sy) {
                    out.set_pixel(dx, dy, c);
                }
            }
        }
        out
    }

    pub fn sample_bilinear(&self, x: f32, y: f32) -> Option<Rgba> {
        if x < -0.5 || y < -0.5 || x > self.width as f32 - 0.5 || y > self.height as f32 - 0.5 {
            return None;
        }
        let x0 = (x.floor() as i32).clamp(0, self.width as i32 - 1) as u32;
        let y0 = (y.floor() as i32).clamp(0, self.height as i32 - 1) as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let wx = (x - x0 as f32).clamp(0.0, 1.0);
        let wy = (y - y0 as f32).clamp(0.0, 1.0);
        let c00 = self.get_pixel(x0, y0);
        let c10 = self.get_pixel(x1, y0);
        let c01 = self.get_pixel(x0, y1);
        let c11 = self.get_pixel(x1, y1);
        let w00 = (1.0 - wx) * (1.0 - wy);
        let w10 = wx * (1.0 - wy);
        let w01 = (1.0 - wx) * wy;
        let w11 = wx * wy;
        let a00 = c00.a as f32 / 255.0;
        let a10 = c10.a as f32 / 255.0;
        let a01 = c01.a as f32 / 255.0;
        let a11 = c11.a as f32 / 255.0;
        let out_a = w00 * a00 + w10 * a10 + w01 * a01 + w11 * a11;
        if out_a <= 1e-6 {
            return Some(Rgba::TRANSPARENT);
        }
        let r = (w00 * c00.r as f32 * a00
            + w10 * c10.r as f32 * a10
            + w01 * c01.r as f32 * a01
            + w11 * c11.r as f32 * a11)
            / out_a;
        let g = (w00 * c00.g as f32 * a00
            + w10 * c10.g as f32 * a10
            + w01 * c01.g as f32 * a01
            + w11 * c11.g as f32 * a11)
            / out_a;
        let b = (w00 * c00.b as f32 * a00
            + w10 * c10.b as f32 * a10
            + w01 * c01.b as f32 * a01
            + w11 * c11.b as f32 * a11)
            / out_a;
        Some(Rgba::new(
            r.round().clamp(0.0, 255.0) as u8,
            g.round().clamp(0.0, 255.0) as u8,
            b.round().clamp(0.0, 255.0) as u8,
            (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        ))
    }

    pub fn from_image_bytes(bytes: &[u8]) -> Result<Self, String> {
        let img = image::load_from_memory(bytes)
            .map_err(|e| format!("Failed to decode image: {e}"))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        Ok(Self {
            width: w.max(1),
            height: h.max(1),
            data: img.into_raw(),
        })
    }

    pub fn load_file_with_metadata(path: &Path) -> Result<(Self, Option<JpegMetadata>), String> {
        let raw = std::fs::read(path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        let meta = extract_jpeg_metadata(&raw);
        let reader = ImageReader::new(Cursor::new(&raw))
            .with_guessed_format()
            .map_err(|e| format!("Failed to guess format for {}: {e}", path.display()))?;
        let mut decoder = reader
            .into_decoder()
            .map_err(|e| format!("Failed to decode {}: {e}", path.display()))?;
        let orientation = decoder
            .orientation()
            .unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut dyn_img = DynamicImage::from_decoder(decoder)
            .map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
        dyn_img.apply_orientation(orientation);
        let img = dyn_img.to_rgba8();
        let (w, h) = img.dimensions();
        Ok((
            Self {
                width: w.max(1),
                height: h.max(1),
                data: img.into_raw(),
            },
            meta,
        ))
    }

    pub fn load_file(path: &Path) -> Result<Self, String> {
        Self::load_file_with_metadata(path).map(|(buf, _)| buf)
    }

    pub fn to_png_bytes(&self) -> Result<Vec<u8>, String> {
        let img = RgbaImage::from_raw(self.width, self.height, self.data.clone())
            .ok_or_else(|| "Invalid RGBA buffer dimensions".to_string())?;
        let mut cursor = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut cursor, ImageFormat::Png)
            .map_err(|e| format!("PNG encode failed: {e}"))?;
        Ok(cursor.into_inner())
    }

    /// Encode this buffer into bytes in the requested image format (`png`, `jpg`, `webp`, `tiff`, `bmp`, `gif`, `ico`)
    /// with configurable JPEG quality (`10..=100`). Used by Pro Export dialog for both live size preview and export!
    pub fn encode_format(&self, fmt: &str, jpeg_quality: u8) -> Result<Vec<u8>, String> {
        let ext = fmt.trim().trim_start_matches('.').to_ascii_lowercase();
        let mut cursor = Cursor::new(Vec::new());
        match ext.as_str() {
            "jpg" | "jpeg" => {
                let mut flat = Self::new(self.width, self.height, Rgba::WHITE);
                flat.blit_over(self, 0, 0, 1.0);
                let flat_rgba = RgbaImage::from_raw(flat.width, flat.height, flat.data)
                    .ok_or_else(|| "Invalid flat buffer".to_string())?;
                let rgb = DynamicImage::ImageRgba8(flat_rgba).to_rgb8();
                let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(
                    &mut cursor,
                    jpeg_quality.clamp(10, 100),
                );
                enc.encode_image(&rgb)
                    .map_err(|e| format!("JPEG encode failed: {e}"))?;
            }
            "bmp" => {
                let mut flat = Self::new(self.width, self.height, Rgba::WHITE);
                flat.blit_over(self, 0, 0, 1.0);
                let flat_rgba = RgbaImage::from_raw(flat.width, flat.height, flat.data)
                    .ok_or_else(|| "Invalid flat buffer".to_string())?;
                DynamicImage::ImageRgba8(flat_rgba)
                    .to_rgb8()
                    .write_to(&mut cursor, ImageFormat::Bmp)
                    .map_err(|e| format!("BMP encode failed: {e}"))?;
            }
            "webp" => {
                let img = RgbaImage::from_raw(self.width, self.height, self.data.clone())
                    .ok_or_else(|| "Invalid RGBA buffer".to_string())?;
                DynamicImage::ImageRgba8(img)
                    .write_to(&mut cursor, ImageFormat::WebP)
                    .map_err(|e| format!("WebP encode failed: {e}"))?;
            }
            "tif" | "tiff" => {
                let img = RgbaImage::from_raw(self.width, self.height, self.data.clone())
                    .ok_or_else(|| "Invalid RGBA buffer".to_string())?;
                DynamicImage::ImageRgba8(img)
                    .write_to(&mut cursor, ImageFormat::Tiff)
                    .map_err(|e| format!("TIFF encode failed: {e}"))?;
            }
            "gif" => {
                let img = RgbaImage::from_raw(self.width, self.height, self.data.clone())
                    .ok_or_else(|| "Invalid RGBA buffer".to_string())?;
                DynamicImage::ImageRgba8(img)
                    .write_to(&mut cursor, ImageFormat::Gif)
                    .map_err(|e| format!("GIF encode failed: {e}"))?;
            }
            "ico" => {
                let ico_buf = if self.width > 256 || self.height > 256 {
                    let sc = 256.0 / self.width.max(self.height) as f32;
                    let nw = ((self.width as f32 * sc).round() as u32).clamp(1, 256);
                    let nh = ((self.height as f32 * sc).round() as u32).clamp(1, 256);
                    self.scale(nw, nh, ResizeFilter::Bilinear)
                } else {
                    self.clone()
                };
                let img = RgbaImage::from_raw(ico_buf.width, ico_buf.height, ico_buf.data)
                    .ok_or_else(|| "Invalid ICO buffer".to_string())?;
                DynamicImage::ImageRgba8(img)
                    .write_to(&mut cursor, ImageFormat::Ico)
                    .map_err(|e| format!("ICO encode failed: {e}"))?;
            }
            "pdf" => {
                return self.encode_pdf_bytes(jpeg_quality);
            }
            "svg" => {
                return self.encode_svg_bytes();
            }
            _ => {
                return self.to_png_bytes();
            }
        }
        Ok(cursor.into_inner())
    }

    /// Encode this buffer as a valid, standards-compliant PDF 1.4 document embedding high-quality JPEG
    /// at exact image proportions (72 pt/in = 1:1 point scale, opens cleanly in Evince/Papers/Okular/browsers).
    pub fn encode_pdf_bytes(&self, jpeg_quality: u8) -> Result<Vec<u8>, String> {
        let jpeg = self.encode_format("jpg", jpeg_quality.clamp(10, 100))?;
        let w = self.width;
        let h = self.height;
        // Scale page size smoothly to 72 DPI points (if huge, keep 1:1 or standard 96->72pt = 0.75)
        let pw = (w as f64 * 0.75).max(1.0);
        let ph = (h as f64 * 0.75).max(1.0);

        let mut pdf: Vec<u8> = Vec::with_capacity(jpeg.len() + 1024);
        pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets: Vec<usize> = vec![0];

        // 1: Catalog
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

        // 2: Pages
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

        // 3: Page
        offsets.push(pdf.len());
        let page_obj = format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
        );
        pdf.extend_from_slice(page_obj.as_bytes());

        // 4: Image XObject (DCTDecode JPEG)
        offsets.push(pdf.len());
        let img_hdr = format!(
            "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg.len()
        );
        pdf.extend_from_slice(img_hdr.as_bytes());
        pdf.extend_from_slice(&jpeg);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");

        // 5: Page Content Stream
        offsets.push(pdf.len());
        let stream_body = format!("q\n{pw:.2} 0 0 {ph:.2} 0 0 cm\n/Im0 Do\nQ\n");
        let content_obj = format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{stream_body}endstream\nendobj\n",
            stream_body.len()
        );
        pdf.extend_from_slice(content_obj.as_bytes());

        // Cross-reference table
        let xref_pos = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
        for &off in &offsets[1..] {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
                offsets.len()
            )
            .as_bytes(),
        );
        Ok(pdf)
    }

    /// Encode this buffer as a self-contained SVG file wrapping lossless base64 PNG.
    pub fn encode_svg_bytes(&self) -> Result<Vec<u8>, String> {
        let png = self.to_png_bytes()?;
        let b64 = base64_encode(&png);
        let svg = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n  <image width=\"{}\" height=\"{}\" href=\"data:image/png;base64,{}\"/>\n</svg>\n",
            self.width, self.height, self.width, self.height, self.width, self.height, b64
        );
        Ok(svg.into_bytes())
    }

    /// Bounding box `(x, y, w, h)` of non-transparent pixels in this buffer.
    pub fn non_transparent_bounds(&self) -> Option<(u32, u32, u32, u32)> {
        let mut min_x = u32::MAX;
        let mut min_y = u32::MAX;
        let mut max_x = 0u32;
        let mut max_y = 0u32;
        for y in 0..self.height {
            let row = (y as usize) * (self.width as usize) * 4;
            for x in 0..self.width {
                if self.data[row + (x as usize) * 4 + 3] > 0 {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        if min_x <= max_x && min_y <= max_y {
            Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
        } else {
            None
        }
    }

    pub fn save_file(&self, path: &Path) -> Result<(), String> {
        self.save_file_with_metadata(path, None)
    }

    pub fn save_file_with_metadata(
        &self,
        path: &Path,
        meta: Option<&JpegMetadata>,
    ) -> Result<(), String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase();
        let img = RgbaImage::from_raw(self.width, self.height, self.data.clone())
            .ok_or_else(|| "Invalid RGBA buffer dimensions".to_string())?;
        let dyn_img = DynamicImage::ImageRgba8(img);
        match ext.as_str() {
            "jpg" | "jpeg" => {
                // High-quality JPEG (94 >= 92) with preserved EXIF (Orientation=1) and ICC profile
                let mut bytes = self.encode_format("jpg", 94)?;
                if let Some(m) = meta {
                    bytes = inject_jpeg_metadata(&bytes, m);
                }
                std::fs::write(path, bytes).map_err(|e| format!("JPEG save failed: {e}"))
            }
            "bmp" => {
                let mut flat = Self::new(self.width, self.height, Rgba::WHITE);
                flat.blit_over(self, 0, 0, 1.0);
                let flat_rgba = RgbaImage::from_raw(flat.width, flat.height, flat.data)
                    .ok_or_else(|| "Invalid flat buffer".to_string())?;
                DynamicImage::ImageRgba8(flat_rgba)
                    .to_rgb8()
                    .save_with_format(path, ImageFormat::Bmp)
                    .map_err(|e| format!("BMP save failed: {e}"))
            }
            "webp" => dyn_img
                .save_with_format(path, ImageFormat::WebP)
                .map_err(|e| format!("WebP save failed: {e}")),
            "gif" => dyn_img
                .save_with_format(path, ImageFormat::Gif)
                .map_err(|e| format!("GIF save failed: {e}")),
            "tif" | "tiff" => dyn_img
                .save_with_format(path, ImageFormat::Tiff)
                .map_err(|e| format!("TIFF save failed: {e}")),
            "ico" => {
                let scaled = if self.width > 256 || self.height > 256 {
                    let s = 256.0 / self.width.max(self.height) as f32;
                    let nw = (self.width as f32 * s).round().max(1.0) as u32;
                    let nh = (self.height as f32 * s).round().max(1.0) as u32;
                    self.scale(nw, nh, ResizeFilter::Bilinear)
                } else {
                    self.clone()
                };
                let ico_img = RgbaImage::from_raw(scaled.width, scaled.height, scaled.data)
                    .ok_or_else(|| "Invalid ICO buffer".to_string())?;
                DynamicImage::ImageRgba8(ico_img)
                    .save_with_format(path, ImageFormat::Ico)
                    .map_err(|e| format!("ICO save failed: {e}"))
            }
            "pdf" => {
                let bytes = self.encode_pdf_bytes(92)?;
                std::fs::write(path, bytes).map_err(|e| format!("PDF save failed: {e}"))
            }
            "svg" => {
                let bytes = self.encode_svg_bytes()?;
                std::fs::write(path, bytes).map_err(|e| format!("SVG save failed: {e}"))
            }
            _ => dyn_img
                .save_with_format(path, ImageFormat::Png)
                .map_err(|e| format!("PNG save failed: {e}")),
        }
    }
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((data.len() + 2) / 3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
