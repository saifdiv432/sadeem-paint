//! OpenRaster (.ora) lossless multi-layer project reader & writer (compatible with Krita/GIMP).

use crate::buffer::{PixelBuffer, ResizeFilter};
use crate::layer::{composite_layers, BlendMode, Layer};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&amp;", "&")
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(xml_unescape(&rest[..end]))
}

pub fn save_ora(path: &Path, width: u32, height: u32, layers: &[Layer]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("Cannot create {}: {e}", path.display()))?;
    let mut zip = ZipWriter::new(file);

    // 1. Uncompressed mimetype (OpenRaster spec requires stored mimetype as first entry)
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("mimetype", stored)
        .map_err(|e| format!("ORA mimetype error: {e}"))?;
    zip.write_all(b"image/openraster")
        .map_err(|e| format!("ORA write error: {e}"))?;

    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    // 2. Write each layer PNG (OpenRaster stack.xml lists top-to-bottom)
    let mut stack_xml = format!(
        "<?xml version='1.0' encoding='UTF-8'?>\n<image version=\"0.0.3\" w=\"{width}\" h=\"{height}\">\n  <stack>\n"
    );
    for (idx, layer) in layers.iter().rev().enumerate() {
        let src = format!("data/layer_{idx:03}.png");
        let png = layer.buffer.to_png_bytes()?;
        zip.start_file(&src, deflated)
            .map_err(|e| format!("ORA layer entry error: {e}"))?;
        zip.write_all(&png)
            .map_err(|e| format!("ORA layer write error: {e}"))?;
        let vis = if layer.visible { "visible" } else { "hidden" };
        let op = format!("{:.3}", layer.opacity.clamp(0.0, 1.0));
        let comp = layer.blend_mode.to_ora_str();
        stack_xml.push_str(&format!(
            "    <layer name=\"{}\" src=\"{}\" x=\"0\" y=\"0\" opacity=\"{}\" visibility=\"{}\" composite-op=\"{}\" />\n",
            xml_escape(&layer.name),
            src,
            op,
            vis,
            comp,
        ));
    }
    stack_xml.push_str("  </stack>\n</image>\n");

    zip.start_file("stack.xml", deflated)
        .map_err(|e| format!("ORA stack.xml error: {e}"))?;
    zip.write_all(stack_xml.as_bytes())
        .map_err(|e| format!("ORA stack.xml write error: {e}"))?;

    // 3. Merged image + thumbnail (spec requirement for file managers)
    let merged = composite_layers(layers, width, height);
    let merged_png = merged.to_png_bytes()?;
    zip.start_file("mergedimage.png", deflated)
        .map_err(|e| format!("ORA mergedimage error: {e}"))?;
    zip.write_all(&merged_png)
        .map_err(|e| format!("ORA mergedimage write error: {e}"))?;

    let thumb_scale = (256.0 / width.max(height) as f32).min(1.0);
    let tw = (width as f32 * thumb_scale).round().max(1.0) as u32;
    let th = (height as f32 * thumb_scale).round().max(1.0) as u32;
    let thumb_png = merged.scale(tw, th, ResizeFilter::Bilinear).to_png_bytes()?;
    zip.start_file("Thumbnails/thumbnail.png", deflated)
        .map_err(|e| format!("ORA thumbnail error: {e}"))?;
    zip.write_all(&thumb_png)
        .map_err(|e| format!("ORA thumbnail write error: {e}"))?;

    zip.finish().map_err(|e| format!("ORA finalize error: {e}"))?;
    Ok(())
}

pub fn load_ora(path: &Path) -> Result<(u32, u32, Vec<Layer>), String> {
    let file = File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid ORA archive: {e}"))?;

    let mut stack_xml = String::new();
    {
        let mut f = archive
            .by_name("stack.xml")
            .map_err(|e| format!("Missing stack.xml in ORA: {e}"))?;
        f.read_to_string(&mut stack_xml)
            .map_err(|e| format!("Failed reading stack.xml: {e}"))?;
    }

    let img_tag_start = stack_xml
        .find("<image")
        .ok_or_else(|| "Missing <image> element in stack.xml".to_string())?;
    let img_tag_end = stack_xml[img_tag_start..]
        .find('>')
        .map(|o| img_tag_start + o + 1)
        .ok_or_else(|| "Malformed <image> element".to_string())?;
    let img_tag = &stack_xml[img_tag_start..img_tag_end];
    let width: u32 = extract_attr(img_tag, "w")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1280)
        .clamp(1, 16384);
    let height: u32 = extract_attr(img_tag, "h")
        .and_then(|v| v.parse().ok())
        .unwrap_or(720)
        .clamp(1, 16384);

    // Parse <layer .../> tags (top-to-bottom in ORA -> reverse to bottom-to-top)
    let mut top_down_layers = Vec::new();
    let mut cursor = 0usize;
    while let Some(pos) = stack_xml[cursor..].find("<layer ") {
        let abs_start = cursor + pos;
        let Some(rel_end) = stack_xml[abs_start..].find('>') else {
            break;
        };
        let tag = &stack_xml[abs_start..abs_start + rel_end + 1];
        cursor = abs_start + rel_end + 1;

        let Some(src) = extract_attr(tag, "src") else {
            continue;
        };
        if src.contains("..") || src.starts_with('/') {
            continue;
        }
        let name = extract_attr(tag, "name").unwrap_or_else(|| "Layer".to_string());
        let opacity: f32 = extract_attr(tag, "opacity")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(1.0_f32)
            .clamp(0.0, 1.0);
        let visible = extract_attr(tag, "visibility").as_deref() != Some("hidden");
        let blend_mode = extract_attr(tag, "composite-op")
            .map(|s| BlendMode::from_ora_str(&s))
            .unwrap_or(BlendMode::Normal);
        let ox: i32 = extract_attr(tag, "x").and_then(|v| v.parse().ok()).unwrap_or(0);
        let oy: i32 = extract_attr(tag, "y").and_then(|v| v.parse().ok()).unwrap_or(0);

        let mut png_bytes = Vec::new();
        if let Ok(mut entry) = archive.by_name(&src) {
            if entry.read_to_end(&mut png_bytes).is_ok() {
                if let Ok(decoded) = PixelBuffer::from_image_bytes(&png_bytes) {
                    let buf = if decoded.width == width && decoded.height == height && ox == 0 && oy == 0 {
                        decoded
                    } else {
                        let mut full = PixelBuffer::transparent(width, height);
                        full.blit_over(&decoded, ox, oy, 1.0);
                        full
                    };
                    top_down_layers.push((name, visible, opacity, blend_mode, buf));
                }
            }
        }
    }

    if top_down_layers.is_empty() {
        return Err("No readable layers found in ORA file".to_string());
    }

    let mut layers = Vec::with_capacity(top_down_layers.len());
    for (i, (name, visible, opacity, blend_mode, buf)) in top_down_layers.into_iter().rev().enumerate() {
        let mut l = Layer::from_buffer((i + 1) as u64, name, buf);
        l.visible = visible;
        l.opacity = opacity;
        l.blend_mode = blend_mode;
        layers.push(l);
    }
    Ok((width, height, layers))
}
