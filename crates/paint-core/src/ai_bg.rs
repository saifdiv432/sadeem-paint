//! Complete Local Offline AI Studio Engine powered by native Fedora ONNX Runtime (`libonnxruntime.so.1`).
//!
//! 5 Studio-Grade Offline AI Capabilities (100% open-source Apache-2.0 / BSD-3, bundled in Sadeem OS 45):
//!  1. Ultra Background Removal — `IS-Net` (`isnet-general-use.onnx`, 1024×1024, Apache 2.0) + `Silueta` fallback
//!  2. Magic Eraser / Object Removal — `LaMa` Inpainting (512×512 smart context-cropped, Apache 2.0)
//!  3. 4× Super-Resolution Upscaler — `Real-ESRGAN-General-x4v3` (dynamic tiled 2×/4×, 4.7 MB)
//!  4. Portrait Depth Bokeh — `Depth-Anything-V2-Small` INT8 (518×518 3D depth map, Apache 2.0)
//!  5. Click-to-Select Smart Object — `MobileSAM` (cached encoder + instant click decoder, Apache 2.0)
//!
//! Model resolution order:
//!  1. System-bundled models in Sadeem OS: `/usr/share/sadeem-paint/models/<filename>`
//!  2. User cache: `~/.local/share/sadeem-paint/models/<filename>`

use crate::buffer::{PixelBuffer, ResizeFilter};
use crate::color::Rgba;
use crate::filters::{gaussian_blur, remove_background_smart};
use crate::selection::SelectionMask;
use std::ffi::{CStr, CString};
use std::fs;
use std::io::{Read, Write};
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};

#[repr(C)]
struct SadeemOrtTensorIn {
    name: *const c_char,
    data: *const f32,
    dims: *const i64,
    ndims: usize,
    elem_count: usize,
}

#[repr(C)]
struct SadeemOrtTensorOut {
    data: *mut f32,
    dims: [i64; 8],
    ndims: usize,
    elem_count: usize,
}

extern "C" {
    fn sadeem_ort_is_available() -> c_int;
    fn sadeem_ort_free(ptr: *mut c_void);
    fn sadeem_ort_run_multi(
        model_path: *const c_char,
        inputs: *const SadeemOrtTensorIn,
        num_inputs: usize,
        outputs: *mut SadeemOrtTensorOut,
        num_outputs: usize,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
}

pub const SYSTEM_MODELS_DIR: &str = "/usr/share/sadeem-paint/models";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiBgModel {
    /// IS-Net General Use (~171 MB, Apache 2.0, 1024×1024): crisp 1024px CNN matting safe on 8 GB RAM!
    IsNetGeneral,
    /// Silueta (~43 MB, Apache 2.0, 320×320): lightweight fast fallback
    Silueta,
    /// LaMa Inpainting (~88 MB, Apache 2.0, 512×512): Magic Eraser / Object Removal
    LamaInpaint,
    /// Real-ESRGAN-General-x4v3 (~4.7 MB): 2× / 4× AI Super-Resolution Upscaling
    RealEsrganX4,
    /// Depth-Anything-V2-Small INT8 (~26 MB, Apache 2.0): 3D Depth Map for DSLR Portrait Bokeh
    DepthAnythingV2,
    /// MobileSAM Image Encoder (~27 MB, Apache 2.0): Click-to-Select encoder
    MobileSamEncoder,
    /// MobileSAM Mask Decoder (~16 MB, Apache 2.0): Click-to-Select instant decoder
    MobileSamDecoder,
}

impl AiBgModel {
    pub fn filename(self) -> &'static str {
        match self {
            AiBgModel::IsNetGeneral => "isnet-general-use.onnx",
            AiBgModel::Silueta => "silueta.onnx",
            AiBgModel::LamaInpaint => "lama-inpainting.onnx",
            AiBgModel::RealEsrganX4 => "realesrgan-x4v3.onnx",
            AiBgModel::DepthAnythingV2 => "depth-anything-v2-small-q8.onnx",
            AiBgModel::MobileSamEncoder => "mobilesam-encoder.onnx",
            AiBgModel::MobileSamDecoder => "mobilesam-decoder.onnx",
        }
    }

    pub fn download_url(self) -> &'static str {
        match self {
            AiBgModel::IsNetGeneral => {
                "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx"
            }
            AiBgModel::Silueta => {
                "https://github.com/danielgatis/rembg/releases/download/v0.0.0/silueta.onnx"
            }
            AiBgModel::LamaInpaint => {
                "https://huggingface.co/opencv/inpainting_lama/resolve/main/inpainting_lama_2025jan.onnx"
            }
            AiBgModel::RealEsrganX4 => {
                "https://huggingface.co/CoderViking/realesr-general-x4v3-onnx/resolve/main/realesr-general-x4v3.onnx"
            }
            AiBgModel::DepthAnythingV2 => {
                "https://huggingface.co/onnx-community/depth-anything-v2-small/resolve/main/onnx/model_quantized.onnx"
            }
            AiBgModel::MobileSamEncoder => {
                "https://huggingface.co/Acly/MobileSAM/resolve/main/mobile_sam_image_encoder.onnx"
            }
            AiBgModel::MobileSamDecoder => {
                "https://huggingface.co/Acly/MobileSAM/resolve/main/sam_mask_decoder_single.onnx"
            }
        }
    }
}

struct OrtOutput {
    data: Vec<f32>,
    _dims: Vec<i64>,
}

fn run_ort(
    model_file: &Path,
    inputs: &[(&str, &[f32], &[i64])],
    num_outputs: usize,
) -> Result<Vec<OrtOutput>, String> {
    let c_path = CString::new(model_file.to_string_lossy().as_bytes())
        .map_err(|_| "Invalid model file path".to_string())?;

    let mut c_names: Vec<Option<CString>> = Vec::with_capacity(inputs.len());
    let mut c_ins: Vec<SadeemOrtTensorIn> = Vec::with_capacity(inputs.len());
    for &(name, data, dims) in inputs {
        let cname = if name.is_empty() {
            None
        } else {
            Some(CString::new(name).map_err(|_| "Invalid tensor name".to_string())?)
        };
        let ptr = cname.as_ref().map(|s| s.as_ptr()).unwrap_or(std::ptr::null());
        c_names.push(cname);
        c_ins.push(SadeemOrtTensorIn {
            name: ptr,
            data: data.as_ptr(),
            dims: dims.as_ptr(),
            ndims: dims.len(),
            elem_count: data.len(),
        });
    }

    let mut c_outs: Vec<SadeemOrtTensorOut> = (0..num_outputs)
        .map(|_| SadeemOrtTensorOut {
            data: std::ptr::null_mut(),
            dims: [0; 8],
            ndims: 0,
            elem_count: 0,
        })
        .collect();

    let mut err_buf = vec![0u8; 512];
    let rc = unsafe {
        sadeem_ort_run_multi(
            c_path.as_ptr(),
            c_ins.as_ptr(),
            c_ins.len(),
            c_outs.as_mut_ptr(),
            c_outs.len(),
            err_buf.as_mut_ptr() as *mut c_char,
            err_buf.len(),
        )
    };
    if rc != 0 {
        let msg = unsafe { CStr::from_ptr(err_buf.as_ptr() as *const c_char) }
            .to_string_lossy()
            .to_string();
        return Err(msg);
    }

    let mut res = Vec::with_capacity(num_outputs);
    for out in &mut c_outs {
        let slice = unsafe { std::slice::from_raw_parts(out.data, out.elem_count) };
        let data = slice.to_vec();
        let dims = out.dims[..out.ndims].to_vec();
        unsafe { sadeem_ort_free(out.data as *mut c_void) };
        out.data = std::ptr::null_mut();
        res.push(OrtOutput { data, _dims: dims });
    }
    Ok(res)
}

pub fn is_onnxruntime_available() -> bool {
    unsafe { sadeem_ort_is_available() != 0 }
}

pub fn user_models_dir() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".local/share")
        });
    base.join("sadeem-paint").join("models")
}

/// Locate a ready-to-use model: checks system-bundled `/usr/share/sadeem-paint/models/` first,
/// then user cache `~/.local/share/sadeem-paint/models/`.
pub fn resolve_installed_model(model: AiBgModel) -> Option<PathBuf> {
    let sys_path = Path::new(SYSTEM_MODELS_DIR).join(model.filename());
    if fs::metadata(&sys_path).map(|m| m.len() > 100_000).unwrap_or(false) {
        return Some(sys_path);
    }
    let user_path = user_models_dir().join(model.filename());
    if fs::metadata(&user_path).map(|m| m.len() > 100_000).unwrap_or(false) {
        return Some(user_path);
    }
    None
}

/// Preferred background removal model installed on disk: IS-Net (1024×1024) first,
/// then Silueta (320×320) fallback.
pub fn resolve_best_bg_model() -> Option<(AiBgModel, PathBuf)> {
    if let Some(p) = resolve_installed_model(AiBgModel::IsNetGeneral) {
        return Some((AiBgModel::IsNetGeneral, p));
    }
    if let Some(p) = resolve_installed_model(AiBgModel::Silueta) {
        return Some((AiBgModel::Silueta, p));
    }
    None
}

pub fn is_model_downloaded(model: AiBgModel) -> bool {
    resolve_installed_model(model).is_some()
}

pub fn model_path(model: AiBgModel) -> PathBuf {
    resolve_installed_model(model).unwrap_or_else(|| user_models_dir().join(model.filename()))
}

/// Download ONNX model once into `~/.local/share/sadeem-paint/models/` with progress callback `(downloaded, total)`.
pub fn download_model<F: FnMut(u64, u64)>(
    model: AiBgModel,
    mut on_progress: F,
) -> Result<PathBuf, String> {
    let dir = user_models_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating models dir: {e}"))?;
    let dest = dir.join(model.filename());
    let tmp = dir.join(format!("{}.part", model.filename()));

    let resp = ureq::get(model.download_url())
        .set("User-Agent", "SadeemPaint/2.0")
        .call()
        .map_err(|e| format!("Download error: {e}"))?;

    let total: u64 = resp
        .header("Content-Length")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let mut reader = resp.into_reader();
    let mut out = fs::File::create(&tmp).map_err(|e| format!("File create error: {e}"))?;
    let mut buf = [0u8; 65536];
    let mut downloaded = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])
            .map_err(|e| format!("Write error: {e}"))?;
        downloaded += n as u64;
        on_progress(downloaded, total);
    }
    out.flush().map_err(|e| format!("Flush error: {e}"))?;
    drop(out);

    if downloaded < 100_000 {
        let _ = fs::remove_file(&tmp);
        return Err("Downloaded model file appears incomplete".to_string());
    }
    fs::rename(&tmp, &dest).map_err(|e| format!("Rename error: {e}"))?;
    Ok(dest)
}

fn prepare_centered_nchw(src: &PixelBuffer, sz: usize, mean: [f32; 3], std: [f32; 3]) -> Vec<f32> {
    let resized = src.scale(sz as u32, sz as u32, ResizeFilter::Bilinear);
    let mut input = vec![0.0f32; 3 * sz * sz];
    let plane = sz * sz;
    for y in 0..sz {
        for x in 0..sz {
            let px = resized.get_pixel(x as u32, y as u32);
            let idx = y * sz + x;
            input[idx] = (px.r as f32 / 255.0 - mean[0]) / std[0];
            input[plane + idx] = (px.g as f32 / 255.0 - mean[1]) / std[1];
            input[2 * plane + idx] = (px.b as f32 / 255.0 - mean[2]) / std[2];
        }
    }
    input
}

fn prepare_imagenet_nchw(src: &PixelBuffer, sz: usize) -> Vec<f32> {
    prepare_centered_nchw(src, sz, [0.485, 0.456, 0.406], [0.229, 0.224, 0.225])
}

#[inline]
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// 1. Studio AI Background Removal (`IS-Net` at 1024×1024 OR `Silueta` at 320×320).
/// Automatically crops to `non_transparent_bounds()` FIRST so imported layers placed on larger
/// transparent canvases get full 1024px resolution without black-void distortion!
pub fn compute_ai_foreground_mask_for(
    src: &PixelBuffer,
    model_kind: AiBgModel,
    model_file: &Path,
) -> Result<PixelBuffer, String> {
    let Some((bx, by, bw, bh)) = src.non_transparent_bounds() else {
        return Ok(PixelBuffer::new(src.width, src.height, Rgba::WHITE));
    };
    let active_patch = if bx == 0 && by == 0 && bw == src.width && bh == src.height {
        src.clone()
    } else {
        src.crop(bx, by, bw, bh)
    };

    let (sz, input_data) = match model_kind {
        AiBgModel::IsNetGeneral => (
            1024usize,
            prepare_centered_nchw(&active_patch, 1024, [0.5, 0.5, 0.5], [1.0, 1.0, 1.0]),
        ),
        _ => (320usize, prepare_imagenet_nchw(&active_patch, 320)),
    };
    let dims = [1i64, 3, sz as i64, sz as i64];
    let outs = run_ort(model_file, &[("", &input_data, &dims)], 1)?;
    let raw = &outs[0].data;
    if raw.len() < sz * sz {
        return Err("Unexpected mask output dimensions from ONNX model".to_string());
    }

    let mut min_v = f32::MAX;
    let mut max_v = f32::MIN;
    for &v in &raw[..sz * sz] {
        if v.is_finite() {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    let is_logits = min_v < -0.05 || max_v > 1.05;

    let mut probs = vec![0.0f32; sz * sz];
    let mut pmin = f32::MAX;
    let mut pmax = f32::MIN;
    for i in 0..sz * sz {
        let v = raw[i];
        let p = if !v.is_finite() {
            0.0
        } else if is_logits {
            sigmoid(v)
        } else {
            v
        };
        probs[i] = p;
        pmin = pmin.min(p);
        pmax = pmax.max(p);
    }
    let span = (pmax - pmin).max(1e-6);

    let mut mask_small = PixelBuffer::new(sz as u32, sz as u32, Rgba::BLACK);
    for y in 0..sz {
        for x in 0..sz {
            let v = if is_logits {
                probs[y * sz + x].clamp(0.0, 1.0)
            } else {
                ((probs[y * sz + x] - pmin) / span).clamp(0.0, 1.0)
            };
            // Tighten faint background halo (< 0.10 -> 0) while preserving smooth anti-aliased hair/foliage edges
            let crisp = if v < 0.10 {
                0.0
            } else if v > 0.93 {
                1.0
            } else {
                ((v - 0.10) / 0.83).clamp(0.0, 1.0)
            };
            let g = (crisp * 255.0).round().clamp(0.0, 255.0) as u8;
            mask_small.set_pixel(x as u32, y as u32, Rgba::rgb(g, g, g));
        }
    }

    let patch_mask = mask_small.scale(bw, bh, ResizeFilter::Bilinear);
    if bx == 0 && by == 0 && bw == src.width && bh == src.height {
        Ok(patch_mask)
    } else {
        let mut full_mask = PixelBuffer::new(src.width, src.height, Rgba::BLACK);
        for y in 0..bh {
            for x in 0..bw {
                full_mask.set_pixel(bx + x, by + y, patch_mask.get_pixel(x, y));
            }
        }
        Ok(full_mask)
    }
}

/// Foreground Color Decontamination (Edge Defringe):
/// Removes colored background spill (e.g. red/green studio halo) from semi-transparent cutout edge pixels
/// by sampling clean interior foreground RGB colors (`mask >= 242`) within a 5px neighborhood.
pub fn defringe_foreground_with_mask(src: &PixelBuffer, mask: &PixelBuffer) -> PixelBuffer {
    let mut out = src.clone();
    let w = src.width.min(mask.width) as i32;
    let h = src.height.min(mask.height) as i32;
    let radius = 5i32;

    for y in 0..h {
        for x in 0..w {
            let m = mask.get_pixel(x as u32, y as u32).r;
            if m < 6 || m >= 242 {
                continue;
            }
            let mut sum_r = 0.0f32;
            let mut sum_g = 0.0f32;
            let mut sum_b = 0.0f32;
            let mut sum_w = 0.0f32;
            for dy in -radius..=radius {
                let ny = y + dy;
                if ny < 0 || ny >= h {
                    continue;
                }
                for dx in -radius..=radius {
                    let nx = x + dx;
                    if nx < 0 || nx >= w {
                        continue;
                    }
                    let d2 = dx * dx + dy * dy;
                    if d2 == 0 || d2 > radius * radius {
                        continue;
                    }
                    let nm = mask.get_pixel(nx as u32, ny as u32).r;
                    if nm >= 242 {
                        let p = src.get_pixel(nx as u32, ny as u32);
                        if p.a < 200 {
                            continue;
                        }
                        let wt = 1.0 / (d2 as f32);
                        sum_r += p.r as f32 * wt;
                        sum_g += p.g as f32 * wt;
                        sum_b += p.b as f32 * wt;
                        sum_w += wt;
                    }
                }
            }
            if sum_w > 0.0 {
                let orig = src.get_pixel(x as u32, y as u32);
                let clean_r = sum_r / sum_w;
                let clean_g = sum_g / sum_w;
                let clean_b = sum_b / sum_w;
                // Stronger decontamination on more transparent halo pixels
                let strength = (1.0 - (m as f32 / 242.0)).clamp(0.25, 0.95);
                let nr = (orig.r as f32 * (1.0 - strength) + clean_r * strength)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let ng = (orig.g as f32 * (1.0 - strength) + clean_g * strength)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let nb = (orig.b as f32 * (1.0 - strength) + clean_b * strength)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                out.set_pixel(x as u32, y as u32, Rgba::new(nr, ng, nb, orig.a));
            }
        }
    }
    out
}

/// Backward-compatible helper that auto-selects resolution from filename (`birefnet` -> 1024, else 320).
pub fn compute_ai_foreground_mask(
    src: &PixelBuffer,
    model_file: &Path,
) -> Result<PixelBuffer, String> {
    let fname = model_file
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let kind = if fname.contains("isnet") {
        AiBgModel::IsNetGeneral
    } else {
        AiBgModel::Silueta
    };
    compute_ai_foreground_mask_for(src, kind, model_file)
}

/// 2. Magic Eraser / Object Removal (`LaMa` Inpainting, 512×512 with Border-Snap,
/// Background Context Ring Padding, and 2-Pass Progressive Inward Refinement for huge holes!).
pub fn compute_lama_inpaint(
    src: &PixelBuffer,
    erase_mask: &SelectionMask,
    model_file: &Path,
) -> Result<PixelBuffer, String> {
    let Some((bx, by, bw, bh)) = erase_mask.bounds() else {
        return Err("No area selected to erase".to_string());
    };

    // Context window around the erased area (preserves crisp original pixels outside mask)
    let pad = (bw.max(bh) as f32 * 0.85).max(112.0) as u32;
    let cx = bx + bw / 2;
    let cy = by + bh / 2;
    let side = (bw.max(bh) + pad * 2).max(512).min(src.width.max(src.height));
    let crop_w = side.min(src.width);
    let crop_h = side.min(src.height);
    let x0 = cx.saturating_sub(crop_w / 2).min(src.width - crop_w);
    let y0 = cy.saturating_sub(crop_h / 2).min(src.height - crop_h);

    let patch = src.crop(x0, y0, crop_w, crop_h);

    let mut mask_patch = PixelBuffer::new(crop_w, crop_h, Rgba::BLACK);
    for py in 0..crop_h {
        for px in 0..crop_w {
            if erase_mask.contains(x0 + px, y0 + py) {
                mask_patch.set_pixel(px, py, Rgba::WHITE);
            }
        }
    }

    // Border-Snap: if painted mask comes within 14px of an image edge, snap it all the way to the edge
    // so thin 2px clothing/object slivers never stay trapped on the border and poison LaMa!
    let snap = 14u32.min(crop_w / 6).min(crop_h / 6);
    if snap > 0 {
        for x in 0..crop_w {
            if (0..snap).any(|y| mask_patch.get_pixel(x, y).r >= 128) {
                for y in 0..snap {
                    mask_patch.set_pixel(x, y, Rgba::WHITE);
                }
            }
            if ((crop_h - snap)..crop_h).any(|y| mask_patch.get_pixel(x, y).r >= 128) {
                for y in (crop_h - snap)..crop_h {
                    mask_patch.set_pixel(x, y, Rgba::WHITE);
                }
            }
        }
        for y in 0..crop_h {
            if (0..snap).any(|x| mask_patch.get_pixel(x, y).r >= 128) {
                for x in 0..snap {
                    mask_patch.set_pixel(x, y, Rgba::WHITE);
                }
            }
            if ((crop_w - snap)..crop_w).any(|x| mask_patch.get_pixel(x, y).r >= 128) {
                for x in (crop_w - snap)..crop_w {
                    mask_patch.set_pixel(x, y, Rgba::WHITE);
                }
            }
        }
    }

    // Compute average unmasked background color along each edge for clean outer context ring padding
    let mut bg_r = 0.0f64;
    let mut bg_g = 0.0f64;
    let mut bg_b = 0.0f64;
    let mut bg_cnt = 0.0f64;
    for y in (0..crop_h).step_by(2) {
        for x in (0..crop_w).step_by(2) {
            if mask_patch.get_pixel(x, y).r < 128 {
                let p = patch.get_pixel(x, y);
                if p.a > 128 {
                    bg_r += p.r as f64;
                    bg_g += p.g as f64;
                    bg_b += p.b as f64;
                    bg_cnt += 1.0;
                }
            }
        }
    }
    let avg_bg = if bg_cnt > 0.0 {
        Rgba::rgb(
            (bg_r / bg_cnt).round().clamp(0.0, 255.0) as u8,
            (bg_g / bg_cnt).round().clamp(0.0, 255.0) as u8,
            (bg_b / bg_cnt).round().clamp(0.0, 255.0) as u8,
        )
    } else {
        Rgba::rgb(128, 128, 128)
    };

    // Add an unmasked outer background context ring (~10% of side) around ALL 4 sides so the hole
    // NEVER touches the 512×512 tensor boundary (prevents LaMa's zero-padded borders from smearing gray!).
    let ring = ((crop_w.max(crop_h) as f32 * 0.11).round() as u32).clamp(24, 96);
    let sq = crop_w.max(crop_h) + ring * 2;
    let off_x = (sq - crop_w) / 2;
    let off_y = (sq - crop_h) / 2;
    let mut sq_img = PixelBuffer::new(sq, sq, avg_bg);
    let mut sq_msk = PixelBuffer::new(sq, sq, Rgba::BLACK);

    // Precompute nearest unmasked pixel color on each row/column for natural directional context padding
    for y in 0..sq {
        let sy = y.saturating_sub(off_y).min(crop_h - 1);
        for x in 0..sq {
            let sx = x.saturating_sub(off_x).min(crop_w - 1);
            let inside = x >= off_x && x < off_x + crop_w && y >= off_y && y < off_y + crop_h;
            if inside {
                sq_img.set_pixel(x, y, patch.get_pixel(x - off_x, y - off_y));
                sq_msk.set_pixel(x, y, mask_patch.get_pixel(x - off_x, y - off_y));
            } else {
                // Only copy edge pixel into outer context ring if that edge pixel is NOT masked!
                let p = if mask_patch.get_pixel(sx, sy).r < 128 {
                    patch.get_pixel(sx, sy)
                } else {
                    // Search horizontally on the same row for nearest unmasked background pixel
                    let mut found = avg_bg;
                    let mut best_d = u32::MAX;
                    for tx in (0..crop_w).step_by(3) {
                        if mask_patch.get_pixel(tx, sy).r < 128 {
                            let d = tx.abs_diff(sx);
                            if d < best_d {
                                best_d = d;
                                found = patch.get_pixel(tx, sy);
                            }
                        }
                    }
                    found
                };
                sq_img.set_pixel(x, y, p);
            }
        }
    }

    let sz = 512usize;
    let patch_512 = sq_img.scale(sz as u32, sz as u32, ResizeFilter::Bilinear);
    let raw_mask_512 = sq_msk.scale(sz as u32, sz as u32, ResizeFilter::Nearest);
    let mask_512 = dilate_mask_buf(&raw_mask_512, 8);

    let plane = sz * sz;
    let mut img_in = vec![0.0f32; 3 * plane];
    let mut msk_in = vec![0.0f32; plane];
    let mut mask_pixels = 0usize;
    for y in 0..sz {
        for x in 0..sz {
            let p = patch_512.get_pixel(x as u32, y as u32);
            let m = mask_512.get_pixel(x as u32, y as u32).r;
            let idx = y * sz + x;
            let is_hole = m >= 128;
            if is_hole {
                mask_pixels += 1;
                msk_in[idx] = 1.0;
                img_in[idx] = 0.0;
                img_in[plane + idx] = 0.0;
                img_in[2 * plane + idx] = 0.0;
            } else {
                msk_in[idx] = 0.0;
                img_in[idx] = p.r as f32 / 255.0;
                img_in[plane + idx] = p.g as f32 / 255.0;
                img_in[2 * plane + idx] = p.b as f32 / 255.0;
            }
        }
    }

    let img_dims = [1i64, 3, sz as i64, sz as i64];
    let msk_dims = [1i64, 1, sz as i64, sz as i64];

    // Progressive 2-pass inward inpainting when hole covers >14% of the 512x512 canvas!
    let passes = if mask_pixels > (plane * 14) / 100 { 2 } else { 1 };
    let mut final_raw: Vec<f32> = Vec::new();
    let mut scale_255 = 1.0f32;

    for pass in 0..passes {
        let outs = run_ort(
            model_file,
            &[("image", &img_in, &img_dims), ("mask", &msk_in, &msk_dims)],
            1,
        )?;
        let out_raw = &outs[0].data;
        if out_raw.len() < 3 * plane {
            return Err("Unexpected LaMa output tensor size".to_string());
        }
        let mut max_o = 0.0f32;
        for &v in out_raw.iter().step_by(31) {
            if v.is_finite() {
                max_o = max_o.max(v);
            }
        }
        scale_255 = if max_o <= 1.5 { 255.0 } else { 1.0 };

        if pass + 1 < passes {
            // Shrink mask inward by 36px, keeping the crisp outer reconstructed ring as known context for Pass 2!
            let shrunk = erode_float_mask(&msk_in, sz, 36);
            let mut rem = 0usize;
            for i in 0..plane {
                if msk_in[i] > 0.5 && shrunk[i] < 0.5 {
                    img_in[i] = (out_raw[i] * scale_255 / 255.0).clamp(0.0, 1.0);
                    img_in[plane + i] = (out_raw[plane + i] * scale_255 / 255.0).clamp(0.0, 1.0);
                    img_in[2 * plane + i] =
                        (out_raw[2 * plane + i] * scale_255 / 255.0).clamp(0.0, 1.0);
                }
                if shrunk[i] > 0.5 {
                    rem += 1;
                }
            }
            if rem < 128 {
                final_raw = out_raw.clone();
                break;
            }
            msk_in = shrunk;
        } else {
            final_raw = out_raw.clone();
        }
    }

    let mut out_512 = PixelBuffer::new(sz as u32, sz as u32, Rgba::BLACK);
    for y in 0..sz {
        for x in 0..sz {
            let idx = y * sz + x;
            let r = (final_raw[idx] * scale_255).round().clamp(0.0, 255.0) as u8;
            let g = (final_raw[plane + idx] * scale_255).round().clamp(0.0, 255.0) as u8;
            let b = (final_raw[2 * plane + idx] * scale_255).round().clamp(0.0, 255.0) as u8;
            out_512.set_pixel(x as u32, y as u32, Rgba::rgb(r, g, b));
        }
    }

    let restored_sq = out_512.scale(sq, sq, ResizeFilter::Bilinear);
    let restored_patch = restored_sq.crop(off_x, off_y, crop_w, crop_h);
    let dilated_sq = mask_512.scale(sq, sq, ResizeFilter::Bilinear);
    let mut soft_mask = dilated_sq.crop(off_x, off_y, crop_w, crop_h);
    gaussian_blur(&mut soft_mask, 4, None);

    let mut result = src.clone();
    for py in 0..crop_h {
        for px in 0..crop_w {
            let a = soft_mask.get_pixel(px, py).r as f32 / 255.0;
            if a <= 0.005 {
                continue;
            }
            let orig = result.get_pixel(x0 + px, y0 + py);
            let rep = restored_patch.get_pixel(px, py);
            let blend = |o: u8, n: u8| -> u8 {
                (o as f32 * (1.0 - a) + n as f32 * a).round().clamp(0.0, 255.0) as u8
            };
            result.set_pixel(
                x0 + px,
                y0 + py,
                Rgba::new(
                    blend(orig.r, rep.r),
                    blend(orig.g, rep.g),
                    blend(orig.b, rep.b),
                    orig.a.max(255),
                ),
            );
        }
    }
    Ok(result)
}

fn erode_float_mask(mask: &[f32], sz: usize, radius: i32) -> Vec<f32> {
    let mut out = vec![0.0f32; sz * sz];
    let szi = sz as i32;
    for y in 0..szi {
        for x in 0..szi {
            let idx = (y as usize) * sz + (x as usize);
            if mask[idx] < 0.5 {
                continue;
            }
            let mut all_inside = true;
            let mut dy = -radius;
            while dy <= radius && all_inside {
                let ny = y + dy;
                if ny >= 0 && ny < szi {
                    let mut dx = -radius;
                    while dx <= radius {
                        let nx = x + dx;
                        if nx >= 0 && nx < szi && mask[(ny as usize) * sz + (nx as usize)] < 0.5 {
                            all_inside = false;
                            break;
                        }
                        dx += 4;
                    }
                }
                dy += 4;
            }
            if all_inside {
                out[idx] = 1.0;
            }
        }
    }
    out
}

fn dilate_mask_buf(mask: &PixelBuffer, radius: i32) -> PixelBuffer {
    let mut out = mask.clone();
    let w = mask.width as i32;
    let h = mask.height as i32;
    for y in 0..h {
        for x in 0..w {
            if mask.get_pixel(x as u32, y as u32).r >= 128 {
                for dy in -radius..=radius {
                    let ny = y + dy;
                    if ny < 0 || ny >= h {
                        continue;
                    }
                    for dx in -radius..=radius {
                        if dx * dx + dy * dy > radius * radius {
                            continue;
                        }
                        let nx = x + dx;
                        if nx >= 0 && nx < w {
                            out.set_pixel(nx as u32, ny as u32, Rgba::WHITE);
                        }
                    }
                }
            }
        }
    }
    out
}

/// 3. 4× / 2× AI Super-Resolution Upscaler (`Real-ESRGAN-General-x4v3`) with memory-safe overlapping tiles.
pub fn compute_realesrgan_upscale(
    src: &PixelBuffer,
    factor: u32,
    model_file: &Path,
) -> Result<PixelBuffer, String> {
    let tile_size: u32 = 192;
    let pad: u32 = 16;
    let sw = src.width;
    let sh = src.height;
    let mut out4x = PixelBuffer::new(sw * 4, sh * 4, Rgba::TRANSPARENT);

    let tiles_x = (sw + tile_size - 1) / tile_size;
    let tiles_y = (sh + tile_size - 1) / tile_size;

    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let x0 = tx * tile_size;
            let y0 = ty * tile_size;
            let x1 = (x0 + tile_size).min(sw);
            let y1 = (y0 + tile_size).min(sh);

            let px0 = x0.saturating_sub(pad);
            let py0 = y0.saturating_sub(pad);
            let px1 = (x1 + pad).min(sw);
            let py1 = (y1 + pad).min(sh);
            let tw = (px1 - px0) as usize;
            let th = (py1 - py0) as usize;

            let plane = tw * th;
            let mut input = vec![0.0f32; 3 * plane];
            for y in 0..th {
                for x in 0..tw {
                    let p = src.get_pixel(px0 + x as u32, py0 + y as u32);
                    let idx = y * tw + x;
                    input[idx] = p.r as f32 / 255.0;
                    input[plane + idx] = p.g as f32 / 255.0;
                    input[2 * plane + idx] = p.b as f32 / 255.0;
                }
            }

            let dims = [1i64, 3, th as i64, tw as i64];
            let outs = run_ort(model_file, &[("input", &input, &dims)], 1)?;
            let out_raw = &outs[0].data;
            let ow = tw * 4;
            let oh = th * 4;
            let oplane = ow * oh;
            if out_raw.len() < 3 * oplane {
                return Err("Unexpected Real-ESRGAN output tensor size".to_string());
            }

            // Copy only the unpadded inner region into `out4x`
            let inner_x0 = ((x0 - px0) * 4) as usize;
            let inner_y0 = ((y0 - py0) * 4) as usize;
            let copy_w = ((x1 - x0) * 4) as usize;
            let copy_h = ((y1 - y0) * 4) as usize;
            for cy in 0..copy_h {
                let sy = inner_y0 + cy;
                let dy = (y0 * 4) as usize + cy;
                for cx in 0..copy_w {
                    let sx = inner_x0 + cx;
                    let dx = (x0 * 4) as usize + cx;
                    let idx = sy * ow + sx;
                    let r = (out_raw[idx] * 255.0).round().clamp(0.0, 255.0) as u8;
                    let g = (out_raw[oplane + idx] * 255.0).round().clamp(0.0, 255.0) as u8;
                    let b = (out_raw[2 * oplane + idx] * 255.0).round().clamp(0.0, 255.0) as u8;
                    out4x.set_pixel(dx as u32, dy as u32, Rgba::rgb(r, g, b));
                }
            }
        }
    }

    // Preserve alpha channel smoothly if source had transparency
    let has_alpha = src.data.chunks_exact(4).any(|p| p[3] < 255);
    if has_alpha {
        let mut alpha_src = PixelBuffer::new(sw, sh, Rgba::WHITE);
        for y in 0..sh {
            for x in 0..sw {
                let a = src.get_pixel(x, y).a;
                alpha_src.set_pixel(x, y, Rgba::rgb(a, a, a));
            }
        }
        let alpha_up = alpha_src.scale(sw * 4, sh * 4, ResizeFilter::Bilinear);
        for y in 0..sh * 4 {
            for x in 0..sw * 4 {
                let mut p = out4x.get_pixel(x, y);
                p.a = alpha_up.get_pixel(x, y).r;
                out4x.set_pixel(x, y, p);
            }
        }
    }

    if factor == 2 {
        Ok(out4x.scale(sw * 2, sh * 2, ResizeFilter::Bilinear))
    } else {
        Ok(out4x)
    }
}

/// 4. AI 3D Depth Map (`Depth-Anything-V2-Small` INT8 at 518×518).
/// Returns a normalized grayscale `PixelBuffer` (255 = closest foreground, 0 = farthest background).
pub fn compute_depth_map(src: &PixelBuffer, model_file: &Path) -> Result<PixelBuffer, String> {
    let sz = 518usize; // exact multiple of ViT patch size 14
    let input = prepare_imagenet_nchw(src, sz);
    let dims = [1i64, 3, sz as i64, sz as i64];
    let outs = run_ort(model_file, &[("pixel_values", &input, &dims)], 1)?;
    let raw = &outs[0].data;
    if raw.len() < sz * sz {
        return Err("Unexpected depth output tensor size".to_string());
    }

    let mut min_v = f32::MAX;
    let mut max_v = f32::MIN;
    for &v in &raw[..sz * sz] {
        if v.is_finite() {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    let span = (max_v - min_v).max(1e-6);

    let mut depth_small = PixelBuffer::new(sz as u32, sz as u32, Rgba::BLACK);
    for y in 0..sz {
        for x in 0..sz {
            let v = ((raw[y * sz + x] - min_v) / span).clamp(0.0, 1.0);
            let g = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            depth_small.set_pixel(x as u32, y as u32, Rgba::rgb(g, g, g));
        }
    }
    Ok(depth_small.scale(src.width, src.height, ResizeFilter::Bilinear))
}

/// Real-time DSLR Portrait Lens Bokeh using a precomputed 3D depth map.
/// `focus_depth`: `0.0` (far background) .. `1.0` (closest foreground).
/// `focus_range`: depth-of-field sharp band width (`0.08` .. `0.45`).
/// `blur_strength`: `0.0` .. `1.0` (controls max blur radius up to ~20px).
pub fn apply_depth_bokeh(
    src: &PixelBuffer,
    depth_map: &PixelBuffer,
    focus_depth: f32,
    focus_range: f32,
    blur_strength: f32,
) -> PixelBuffer {
    let max_rad = (blur_strength.clamp(0.0, 1.0) * 20.0).round() as u32;
    if max_rad == 0 {
        return src.clone();
    }

    // Precompute 4 blur levels for smooth, real-time interactive Bokeh!
    let r1 = (max_rad / 4).max(1);
    let r2 = (max_rad / 2).max(2);
    let r3 = ((max_rad * 3) / 4).max(3);
    let r4 = max_rad.max(4);

    let mut b1 = src.clone();
    let mut b2 = src.clone();
    let mut b3 = src.clone();
    let mut b4 = src.clone();
    gaussian_blur(&mut b1, r1, None);
    gaussian_blur(&mut b2, r2, None);
    gaussian_blur(&mut b3, r3, None);
    gaussian_blur(&mut b4, r4, None);

    let mut out = src.clone();
    let range = focus_range.clamp(0.05, 0.6);
    for y in 0..src.height {
        for x in 0..src.width {
            let d = depth_map.get_pixel(x, y).r as f32 / 255.0;
            let dist = ((d - focus_depth).abs() - range * 0.5).max(0.0);
            let t = (dist / (1.0 - range * 0.5).max(0.15)).clamp(0.0, 1.0);
            let scaled = t * 4.0;
            let idx = (scaled.floor() as usize).min(3);
            let frac = (scaled - idx as f32).clamp(0.0, 1.0);
            let (p0, p1) = match idx {
                0 => (src.get_pixel(x, y), b1.get_pixel(x, y)),
                1 => (b1.get_pixel(x, y), b2.get_pixel(x, y)),
                2 => (b2.get_pixel(x, y), b3.get_pixel(x, y)),
                _ => (b3.get_pixel(x, y), b4.get_pixel(x, y)),
            };
            let lerp = |a: u8, b: u8| -> u8 {
                (a as f32 * (1.0 - frac) + b as f32 * frac).round().clamp(0.0, 255.0) as u8
            };
            out.set_pixel(
                x,
                y,
                Rgba::new(
                    lerp(p0.r, p1.r),
                    lerp(p0.g, p1.g),
                    lerp(p0.b, p1.b),
                    p0.a,
                ),
            );
        }
    }
    out
}

/// 5. AI Click-to-Select (`MobileSAM`) — cached image embeddings + instant point-prompt mask decoding!
#[derive(Clone)]
pub struct SamImageEmbeddings {
    pub orig_width: u32,
    pub orig_height: u32,
    pub data: Vec<f32>, // [1, 256, 64, 64]
}

pub fn compute_sam_embeddings(
    src: &PixelBuffer,
    encoder_model: &Path,
) -> Result<SamImageEmbeddings, String> {
    // CRITICAL: Acly/MobileSAM encoder pads [H, W, 3] into the top-left of 1024×1024 WITHOUT scaling!
    // Therefore we MUST ALWAYS scale `src` so its longest side equals EXACTLY 1024 pixels!
    let max_dim = src.width.max(src.height).max(1);
    let scale = 1024.0 / max_dim as f32;
    let ew = ((src.width as f32 * scale).round() as u32).clamp(1, 1024);
    let eh = ((src.height as f32 * scale).round() as u32).clamp(1, 1024);
    let work_buf = if ew == src.width && eh == src.height {
        src.clone()
    } else {
        src.scale(ew, eh, ResizeFilter::Bilinear)
    };

    let mut hwc = vec![0.0f32; (ew as usize) * (eh as usize) * 3];
    for y in 0..eh as usize {
        for x in 0..ew as usize {
            let p = work_buf.get_pixel(x as u32, y as u32);
            let i = (y * ew as usize + x) * 3;
            hwc[i] = p.r as f32;
            hwc[i + 1] = p.g as f32;
            hwc[i + 2] = p.b as f32;
        }
    }

    let dims = [eh as i64, ew as i64, 3];
    let outs = run_ort(encoder_model, &[("input_image", &hwc, &dims)], 1)?;
    if outs[0].data.len() != 256 * 64 * 64 {
        return Err(format!(
            "Unexpected MobileSAM embedding size: {}",
            outs[0].data.len()
        ));
    }

    Ok(SamImageEmbeddings {
        orig_width: src.width,
        orig_height: src.height,
        data: outs[0].data.clone(),
    })
}

/// Decode a crisp pixel-accurate `SelectionMask` from one or more `(x, y, is_foreground)` clicks!
pub fn compute_sam_point_mask(
    emb: &SamImageEmbeddings,
    points: &[(f32, f32, bool)],
    decoder_model: &Path,
) -> Result<SelectionMask, String> {
    if points.is_empty() {
        return Err("At least one click point is required".to_string());
    }

    let orig_w = emb.orig_width as f32;
    let orig_h = emb.orig_height as f32;
    let scale = 1024.0 / orig_w.max(orig_h).max(1.0);

    // SAM ONNX convention: append one padding point (0, 0) with label -1.0
    let n_pts = points.len() + 1;
    let mut coords = Vec::with_capacity(n_pts * 2);
    let mut labels = Vec::with_capacity(n_pts);
    for &(px, py, fg) in points {
        coords.push(px * scale);
        coords.push(py * scale);
        labels.push(if fg { 1.0 } else { 0.0 });
    }
    coords.push(0.0);
    coords.push(0.0);
    labels.push(-1.0);

    let mask_input = vec![0.0f32; 256 * 256];
    let has_mask_input = [0.0f32];
    let orig_im_size = [orig_h, orig_w];

    let emb_dims = [1i64, 256, 64, 64];
    let coord_dims = [1i64, n_pts as i64, 2];
    let label_dims = [1i64, n_pts as i64];
    let mask_dims = [1i64, 1, 256, 256];
    let has_mask_dims = [1i64];
    let size_dims = [2i64];

    let outs = run_ort(
        decoder_model,
        &[
            ("image_embeddings", &emb.data, &emb_dims),
            ("point_coords", &coords, &coord_dims),
            ("point_labels", &labels, &label_dims),
            ("mask_input", &mask_input, &mask_dims),
            ("has_mask_input", &has_mask_input, &has_mask_dims),
            ("orig_im_size", &orig_im_size, &size_dims),
        ],
        1,
    )?;

    let out = &outs[0];
    let w = emb.orig_width as usize;
    let h = emb.orig_height as usize;
    if out.data.len() < w * h {
        return Err(format!(
            "Unexpected MobileSAM mask output size: {} (expected {})",
            out.data.len(),
            w * h
        ));
    }

    let mut sel = SelectionMask::empty(emb.orig_width, emb.orig_height);
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            if out.data[row + x] > 0.0 {
                sel.mask[row + x] = 255;
            }
        }
    }
    Ok(sel)
}

/// Built-in instant fallback producing a non-destructive grayscale Layer Mask without AI model.
pub fn compute_instant_bg_mask(src: &PixelBuffer, sensitivity: u8) -> PixelBuffer {
    let mut copy = src.clone();
    remove_background_smart(&mut copy, sensitivity);
    let mut mask = PixelBuffer::new(src.width, src.height, Rgba::WHITE);
    for y in 0..src.height {
        for x in 0..src.width {
            let orig_a = src.get_pixel(x, y).a;
            let new_a = copy.get_pixel(x, y).a;
            let g = if orig_a == 0 {
                255
            } else {
                ((new_a as f32 / orig_a as f32) * 255.0).round().clamp(0.0, 255.0) as u8
            };
            mask.set_pixel(x, y, Rgba::rgb(g, g, g));
        }
    }
    mask
}
