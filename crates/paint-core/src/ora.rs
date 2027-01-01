//! OpenRaster (.ora) lossless multi-layer project reader & writer (compatible with Krita/GIMP).
//! Preserves full Sadeem metadata (adjustment layers, layer masks, layer FX, locks, original-photo
//! protection) in `sadeem/project.json` and `sadeem/mask_*.png` while keeping `stack.xml`,
//! `mergedimage.png`, and `Thumbnails/thumbnail.png` strictly compliant with the OpenRaster spec.

use crate::buffer::{PixelBuffer, ResizeFilter};
use crate::color::Rgba;
use crate::layer::{
    composite_layers, AdjustmentLayerParams, BlendMode, Layer, LayerEffects, LayerKind,
};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read, Write};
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

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn fmt_f32(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".to_string()
    }
}

fn fmt_rgba(c: Rgba) -> String {
    format!("[{},{},{},{}]", c.r, c.g, c.b, c.a)
}

fn serialize_sadeem_project(entries: &[(&str, Option<&str>, &Layer)]) -> String {
    let mut out = String::from("{\n  \"version\": 1,\n  \"layers\": [\n");
    for (i, (src, mask_src, layer)) in entries.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        let (kind_str, adj_json) = match layer.kind {
            LayerKind::Raster => ("raster", "null".to_string()),
            LayerKind::Adjustment(p) => (
                "adjustment",
                format!(
                    "{{\"exposure\":{},\"brightness\":{},\"contrast\":{},\"saturation\":{},\"warmth\":{},\"shadows\":{},\"highlights\":{},\"vignette\":{}}}",
                    fmt_f32(p.exposure),
                    fmt_f32(p.brightness),
                    fmt_f32(p.contrast),
                    fmt_f32(p.saturation),
                    fmt_f32(p.warmth),
                    fmt_f32(p.shadows),
                    fmt_f32(p.highlights),
                    fmt_f32(p.vignette),
                ),
            ),
        };
        let mask_json = match mask_src {
            Some(ms) => json_escape(ms),
            None => "null".to_string(),
        };
        let fx = &layer.effects;
        let fx_json = format!(
            "{{\"drop_shadow\":{},\"shadow_dx\":{},\"shadow_dy\":{},\"shadow_blur\":{},\"shadow_opacity\":{},\"shadow_color\":{},\"outer_glow\":{},\"glow_radius\":{},\"glow_opacity\":{},\"glow_color\":{},\"stroke\":{},\"stroke_width\":{},\"stroke_color\":{}}}",
            fx.drop_shadow,
            fx.shadow_dx,
            fx.shadow_dy,
            fx.shadow_blur,
            fmt_f32(fx.shadow_opacity),
            fmt_rgba(fx.shadow_color),
            fx.outer_glow,
            fx.glow_radius,
            fmt_f32(fx.glow_opacity),
            fmt_rgba(fx.glow_color),
            fx.stroke,
            fx.stroke_width,
            fmt_rgba(fx.stroke_color),
        );
        out.push_str(&format!(
            "    {{\"src\":{},\"opacity\":{},\"locked\":{},\"is_original\":{},\"mask_enabled\":{},\"mask_src\":{},\"kind\":{},\"adjustment\":{},\"effects\":{}}}",
            json_escape(src),
            fmt_f32(layer.opacity.clamp(0.0, 1.0)),
            layer.locked,
            layer.is_original,
            layer.mask_enabled,
            mask_json,
            json_escape(kind_str),
            adj_json,
            fx_json,
        ));
    }
    out.push_str("\n  ]\n}\n");
    out
}

// ---- Minimal strict JSON parser for sadeem/project.json ----

#[derive(Debug, Clone)]
enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(HashMap<String, JsonVal>),
}

impl JsonVal {
    fn as_obj(&self) -> Option<&HashMap<String, JsonVal>> {
        match self {
            JsonVal::Obj(m) => Some(m),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[JsonVal]> {
        match self {
            JsonVal::Arr(a) => Some(a),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            JsonVal::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_f32(&self) -> Option<f32> {
        match self {
            JsonVal::Num(n) if n.is_finite() => Some(*n as f32),
            _ => None,
        }
    }
    fn as_i32(&self) -> Option<i32> {
        match self {
            JsonVal::Num(n) if n.is_finite() => Some(n.round() as i32),
            _ => None,
        }
    }
    fn as_u32(&self) -> Option<u32> {
        match self {
            JsonVal::Num(n) if n.is_finite() && *n >= 0.0 => Some(n.round() as u32),
            _ => None,
        }
    }
    fn as_rgba(&self) -> Option<Rgba> {
        let a = self.as_arr()?;
        if a.len() != 4 {
            return None;
        }
        let r = a[0].as_u32()?.min(255) as u8;
        let g = a[1].as_u32()?.min(255) as u8;
        let b = a[2].as_u32()?.min(255) as u8;
        let al = a[3].as_u32()?.min(255) as u8;
        Some(Rgba::new(r, g, b, al))
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r') {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<JsonVal> {
        let b = self.peek()?;
        match b {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => self.parse_str().map(JsonVal::Str),
            b't' => self.consume_lit(b"true").map(|_| JsonVal::Bool(true)),
            b'f' => self.consume_lit(b"false").map(|_| JsonVal::Bool(false)),
            b'n' => self.consume_lit(b"null").map(|_| JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_num(),
            _ => None,
        }
    }

    fn consume_lit(&mut self, lit: &[u8]) -> Option<()> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_str(&mut self) -> Option<String> {
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'u' => {
                        let hex = std::str::from_utf8(self.bytes.get(self.pos..self.pos + 4)?).ok()?;
                        self.pos += 4;
                        let code = u32::from_str_radix(hex, 16).ok()?;
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                    _ => return None,
                }
            } else {
                let rest = std::str::from_utf8(&self.bytes[self.pos..]).ok()?;
                let ch = rest.chars().next()?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        None
    }

    fn parse_num(&mut self) -> Option<JsonVal> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        let v: f64 = s.parse().ok()?;
        Some(JsonVal::Num(v))
    }

    fn parse_arr(&mut self) -> Option<JsonVal> {
        self.pos += 1; // '['
        let mut arr = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(JsonVal::Arr(arr));
        }
        loop {
            arr.push(self.parse_value()?);
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(JsonVal::Arr(arr));
                }
                _ => return None,
            }
        }
    }

    fn parse_obj(&mut self) -> Option<JsonVal> {
        self.pos += 1; // '{'
        let mut map = HashMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(JsonVal::Obj(map));
        }
        loop {
            let key = self.parse_str()?;
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(JsonVal::Obj(map));
                }
                _ => return None,
            }
        }
    }
}

#[derive(Debug, Clone)]
struct SadeemLayerMeta {
    src: String,
    opacity: Option<f32>,
    locked: bool,
    is_original: bool,
    mask_enabled: bool,
    mask_src: Option<String>,
    kind: LayerKind,
    effects: LayerEffects,
}

fn parse_sadeem_project(json_str: &str) -> Option<Vec<SadeemLayerMeta>> {
    let root = JsonParser::new(json_str).parse_value()?;
    let layers = root.as_obj()?.get("layers")?.as_arr()?;
    let mut result = Vec::with_capacity(layers.len());
    for item in layers {
        let Some(obj) = item.as_obj() else {
            continue;
        };
        let src = obj
            .get("src")
            .and_then(JsonVal::as_str)
            .unwrap_or("")
            .to_string();
        let opacity = obj.get("opacity").and_then(JsonVal::as_f32).map(|v| v.clamp(0.0, 1.0));
        let locked = obj.get("locked").and_then(JsonVal::as_bool).unwrap_or(false);
        let is_original = obj
            .get("is_original")
            .and_then(JsonVal::as_bool)
            .unwrap_or(false);
        let mask_enabled = obj
            .get("mask_enabled")
            .and_then(JsonVal::as_bool)
            .unwrap_or(true);
        let mask_src = obj
            .get("mask_src")
            .and_then(JsonVal::as_str)
            .map(ToString::to_string);

        let kind = if obj.get("kind").and_then(JsonVal::as_str) == Some("adjustment") {
            let mut p = AdjustmentLayerParams::default();
            if let Some(a) = obj.get("adjustment").and_then(JsonVal::as_obj) {
                if let Some(v) = a.get("exposure").and_then(JsonVal::as_f32) {
                    p.exposure = v;
                }
                if let Some(v) = a.get("brightness").and_then(JsonVal::as_f32) {
                    p.brightness = v;
                }
                if let Some(v) = a.get("contrast").and_then(JsonVal::as_f32) {
                    p.contrast = v;
                }
                if let Some(v) = a.get("saturation").and_then(JsonVal::as_f32) {
                    p.saturation = v;
                }
                if let Some(v) = a.get("warmth").and_then(JsonVal::as_f32) {
                    p.warmth = v;
                }
                if let Some(v) = a.get("shadows").and_then(JsonVal::as_f32) {
                    p.shadows = v;
                }
                if let Some(v) = a.get("highlights").and_then(JsonVal::as_f32) {
                    p.highlights = v;
                }
                if let Some(v) = a.get("vignette").and_then(JsonVal::as_f32) {
                    p.vignette = v;
                }
            }
            LayerKind::Adjustment(p)
        } else {
            LayerKind::Raster
        };

        let mut fx = LayerEffects::default();
        if let Some(e) = obj.get("effects").and_then(JsonVal::as_obj) {
            if let Some(v) = e.get("drop_shadow").and_then(JsonVal::as_bool) {
                fx.drop_shadow = v;
            }
            if let Some(v) = e.get("shadow_dx").and_then(JsonVal::as_i32) {
                fx.shadow_dx = v;
            }
            if let Some(v) = e.get("shadow_dy").and_then(JsonVal::as_i32) {
                fx.shadow_dy = v;
            }
            if let Some(v) = e.get("shadow_blur").and_then(JsonVal::as_u32) {
                fx.shadow_blur = v;
            }
            if let Some(v) = e.get("shadow_opacity").and_then(JsonVal::as_f32) {
                fx.shadow_opacity = v;
            }
            if let Some(v) = e.get("shadow_color").and_then(JsonVal::as_rgba) {
                fx.shadow_color = v;
            }
            if let Some(v) = e.get("outer_glow").and_then(JsonVal::as_bool) {
                fx.outer_glow = v;
            }
            if let Some(v) = e.get("glow_radius").and_then(JsonVal::as_u32) {
                fx.glow_radius = v;
            }
            if let Some(v) = e.get("glow_opacity").and_then(JsonVal::as_f32) {
                fx.glow_opacity = v;
            }
            if let Some(v) = e.get("glow_color").and_then(JsonVal::as_rgba) {
                fx.glow_color = v;
            }
            if let Some(v) = e.get("stroke").and_then(JsonVal::as_bool) {
                fx.stroke = v;
            }
            if let Some(v) = e.get("stroke_width").and_then(JsonVal::as_u32) {
                fx.stroke_width = v;
            }
            if let Some(v) = e.get("stroke_color").and_then(JsonVal::as_rgba) {
                fx.stroke_color = v;
            }
        }

        result.push(SadeemLayerMeta {
            src,
            opacity,
            locked,
            is_original,
            mask_enabled,
            mask_src,
            kind,
            effects: fx,
        });
    }
    Some(result)
}

pub fn save_ora(path: &Path, width: u32, height: u32, layers: &[Layer]) -> Result<(), String> {
    let mut mem = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut mem);

        // 1. Uncompressed mimetype (OpenRaster spec requires stored mimetype as first entry)
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("mimetype", stored)
            .map_err(|e| format!("ORA mimetype error: {e}"))?;
        zip.write_all(b"image/openraster")
            .map_err(|e| format!("ORA write error: {e}"))?;

        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        // 2. Write each layer PNG (OpenRaster stack.xml lists top-to-bottom) + Sadeem masks
        let mut stack_xml = format!(
            "<?xml version='1.0' encoding='UTF-8'?>\n<image version=\"0.0.3\" w=\"{width}\" h=\"{height}\">\n  <stack>\n"
        );
        let mut meta_owned: Vec<(String, Option<String>, &Layer)> = Vec::with_capacity(layers.len());

        for (idx, layer) in layers.iter().rev().enumerate() {
            let src = format!("data/layer_{idx:03}.png");
            let png = layer.buffer.to_png_bytes()?;
            zip.start_file(&src, deflated)
                .map_err(|e| format!("ORA layer entry error: {e}"))?;
            zip.write_all(&png)
                .map_err(|e| format!("ORA layer write error: {e}"))?;

            let mask_src = if let Some(ref mask_buf) = layer.mask {
                let msrc = format!("sadeem/mask_{idx:03}.png");
                let mpng = mask_buf.to_png_bytes()?;
                zip.start_file(&msrc, deflated)
                    .map_err(|e| format!("ORA mask entry error: {e}"))?;
                zip.write_all(&mpng)
                    .map_err(|e| format!("ORA mask write error: {e}"))?;
                Some(msrc)
            } else {
                None
            };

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

            meta_owned.push((src, mask_src, layer));
        }
        stack_xml.push_str("  </stack>\n</image>\n");

        zip.start_file("stack.xml", deflated)
            .map_err(|e| format!("ORA stack.xml error: {e}"))?;
        zip.write_all(stack_xml.as_bytes())
            .map_err(|e| format!("ORA stack.xml write error: {e}"))?;

        // 2b. Sadeem extended metadata (adjustment layers, layer FX, mask refs, locks, original protection)
        let meta_refs: Vec<(&str, Option<&str>, &Layer)> = meta_owned
            .iter()
            .map(|(s, m, l)| (s.as_str(), m.as_deref(), *l))
            .collect();
        let project_json = serialize_sadeem_project(&meta_refs);
        zip.start_file("sadeem/project.json", deflated)
            .map_err(|e| format!("ORA sadeem/project.json error: {e}"))?;
        zip.write_all(project_json.as_bytes())
            .map_err(|e| format!("ORA sadeem/project.json write error: {e}"))?;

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
    }

    let mut file =
        File::create(path).map_err(|e| format!("Cannot create {}: {e}", path.display()))?;
    file.write_all(&mem.into_inner())
        .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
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

    let sadeem_meta: Option<Vec<SadeemLayerMeta>> = {
        let mut raw = String::new();
        if let Ok(mut f) = archive.by_name("sadeem/project.json") {
            if f.read_to_string(&mut raw).is_ok() {
                parse_sadeem_project(&raw)
            } else {
                None
            }
        } else {
            None
        }
    };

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
                    top_down_layers.push((src, name, visible, opacity, blend_mode, buf));
                }
            }
        }
    }

    if top_down_layers.is_empty() {
        return Err("No readable layers found in ORA file".to_string());
    }

    let mut meta_by_src: HashMap<String, SadeemLayerMeta> = HashMap::new();
    let meta_vec_len = sadeem_meta.as_ref().map(|v| v.len()).unwrap_or(0);
    if let Some(ref list) = sadeem_meta {
        for m in list {
            if !m.src.is_empty() {
                meta_by_src.insert(m.src.clone(), m.clone());
            }
        }
    }

    let total = top_down_layers.len();
    let mut layers = Vec::with_capacity(total);
    for (top_idx, (src, name, visible, opacity, blend_mode, buf)) in top_down_layers.into_iter().enumerate() {
        let mut l = Layer::from_buffer((total - top_idx) as u64, name, buf);
        l.visible = visible;
        l.opacity = opacity;
        l.blend_mode = blend_mode;

        let matched_meta = meta_by_src.get(&src).cloned().or_else(|| {
            if meta_vec_len == total {
                sadeem_meta.as_ref().and_then(|v| v.get(top_idx)).cloned()
            } else {
                None
            }
        });

        if let Some(meta) = matched_meta {
            if let Some(exact_op) = meta.opacity {
                l.opacity = exact_op;
            }
            l.locked = meta.locked;
            l.is_original = meta.is_original;
            l.mask_enabled = meta.mask_enabled;
            l.kind = meta.kind;
            l.effects = meta.effects;

            if let Some(ref msrc) = meta.mask_src {
                if !msrc.contains("..") && !msrc.starts_with('/') {
                    let mut mask_bytes = Vec::new();
                    if let Ok(mut entry) = archive.by_name(msrc) {
                        if entry.read_to_end(&mut mask_bytes).is_ok() {
                            if let Ok(decoded) = PixelBuffer::from_image_bytes(&mask_bytes) {
                                let mbuf = if decoded.width == width && decoded.height == height {
                                    decoded
                                } else {
                                    let mut full = PixelBuffer::new(width, height, Rgba::WHITE);
                                    full.blit_over(&decoded, 0, 0, 1.0);
                                    full
                                };
                                l.mask = Some(mbuf);
                            }
                        }
                    }
                }
            }
        }

        layers.push(l);
    }
    layers.reverse();
    Ok((width, height, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_ora(tag: &str) -> std::path::PathBuf {
        let ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("sadeem_ora_{tag}_{ns}.ora"))
    }

    #[test]
    fn legacy_ora_without_sadeem_json_still_opens() {
        let path = tmp_ora("legacy");
        let l0 = Layer::new(1, "Background", 32, 32, Rgba::rgb(10, 20, 30));
        let mut l1 = Layer::new(2, "Overlay", 32, 32, Rgba::new(200, 50, 50, 128));
        l1.opacity = 0.5;
        l1.blend_mode = BlendMode::Multiply;

        // Write a minimal standard ORA archive with NO sadeem/project.json
        let file = File::create(&path).unwrap();
        let mut zip = ZipWriter::new(file);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zip.start_file("mimetype", stored).unwrap();
        zip.write_all(b"image/openraster").unwrap();
        zip.start_file("data/layer_000.png", deflated).unwrap();
        zip.write_all(&l1.buffer.to_png_bytes().unwrap()).unwrap();
        zip.start_file("data/layer_001.png", deflated).unwrap();
        zip.write_all(&l0.buffer.to_png_bytes().unwrap()).unwrap();
        zip.start_file("stack.xml", deflated).unwrap();
        zip.write_all(
            br#"<?xml version='1.0' encoding='UTF-8'?>
<image version="0.0.3" w="32" h="32">
  <stack>
    <layer name="Overlay" src="data/layer_000.png" x="0" y="0" opacity="0.500" visibility="visible" composite-op="svg:multiply" />
    <layer name="Background" src="data/layer_001.png" x="0" y="0" opacity="1.000" visibility="visible" composite-op="svg:src-over" />
  </stack>
</image>
"#,
        )
        .unwrap();
        zip.finish().unwrap();

        let (w, h, layers) = load_ora(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!((w, h), (32, 32));
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].name, "Background");
        assert_eq!(layers[1].name, "Overlay");
        assert_eq!(layers[1].blend_mode, BlendMode::Multiply);
        assert!((layers[1].opacity - 0.5).abs() < 0.002);
        assert!(!layers[0].locked);
        assert!(!layers[0].is_original);
        assert!(layers[0].mask.is_none());
    }

    #[test]
    fn ora_preserves_locks_original_mask_disabled_and_standard_entries() {
        let path = tmp_ora("full");
        let mut orig = Layer::new(1, "Original", 32, 32, Rgba::rgb(40, 80, 120));
        orig.locked = true;
        orig.is_original = true;

        let mut masked = Layer::new(2, "Masked", 32, 32, Rgba::rgb(200, 100, 50));
        masked.mask = Some(PixelBuffer::new(32, 32, Rgba::BLACK));
        masked.mask_enabled = false;
        masked.effects.outer_glow = true;
        masked.effects.glow_radius = 14;

        let adj = Layer::new_adjustment(
            3,
            "Tone",
            32,
            32,
            AdjustmentLayerParams {
                exposure: -0.75,
                brightness: 0.15,
                contrast: 0.4,
                saturation: -0.2,
                warmth: 0.65,
                shadows: 0.3,
                highlights: -0.45,
                vignette: 0.55,
            },
        );

        save_ora(&path, 32, 32, &[orig.clone(), masked.clone(), adj.clone()]).unwrap();

        // Check standard ORA archive entries exist alongside sadeem/project.json
        {
            let f = File::open(&path).unwrap();
            let mut z = ZipArchive::new(f).unwrap();
            assert!(z.by_name("mimetype").is_ok());
            assert!(z.by_name("stack.xml").is_ok());
            assert!(z.by_name("mergedimage.png").is_ok());
            assert!(z.by_name("Thumbnails/thumbnail.png").is_ok());
            assert!(z.by_name("sadeem/project.json").is_ok());
        }

        let (w, h, loaded) = load_ora(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!((w, h), (32, 32));
        assert_eq!(loaded.len(), 3);
        assert!(loaded[0].locked);
        assert!(loaded[0].is_original);
        assert!(!loaded[1].mask_enabled);
        assert_eq!(loaded[1].effects, masked.effects);
        assert_eq!(loaded[2].kind, adj.kind);
    }
}
