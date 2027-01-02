//! Sadeem Paint Core (`sadeem-paint-core`)
//! Pure Rust, headless-testable raster/vector painting, Photoshop-style multi-layer compositing,
//! Layer Masks, Non-Destructive Adjustment Layers, Layer FX, Background Lock protection,
//! tile-based Undo/Redo, offline ONNX AI background removal, and OpenRaster (.ora) document engine.

pub mod ai_bg;
pub mod brush;
pub mod buffer;
pub mod color;
pub mod fill;
pub mod filters;
pub mod history;
pub mod layer;
pub mod ora;
pub mod selection;
pub mod shapes;

use brush::{stamp_step_badge, BrushSettings, StrokeState};
use buffer::{CanvasAnchor, JpegMetadata, PixelBuffer, ResizeFilter};
use color::Rgba;
use fill::{apply_gradient, flood_fill, GradientKind};
use filters::{
    adjust_colors, gaussian_blur, grayscale, invert_colors, remove_background_smart, sepia,
    sharpen, ColorAdjustments,
};
use history::{
    diff_buffers_as_tiles, DocumentSnapshot, HistoryEntry, HistoryStack, TileTransaction,
};
use layer::{composite_layers, AdjustmentLayerParams, BlendMode, Layer, LayerEffects, LayerKind};
use selection::{FloatingSelection, SelectionMask};
use shapes::LiveShape;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<Layer>,
    pub active_layer: usize,
    /// When true, brushes/fills/shapes paint onto `layers[active_layer].mask` instead of pixels!
    pub editing_mask: bool,
    pub next_layer_id: u64,
    pub history: HistoryStack,
    pub selection: Option<SelectionMask>,
    pub floating: Option<FloatingSelection>,
    pub live_shape: Option<LiveShape>,
    pub file_path: Option<PathBuf>,
    pub source_metadata: Option<JpegMetadata>,
    pub needs_save_as_confirm: bool,
    pub dirty: bool,
    active_tx: Option<TileTransaction>,
    active_stroke: Option<StrokeState>,
}

impl Document {
    pub fn new(width: u32, height: u32, bg: Rgba, bg_layer_name: impl Into<String>) -> Self {
        let w = width.clamp(1, 16384);
        let h = height.clamp(1, 16384);
        let bg_layer = Layer::new(1, bg_layer_name, w, h, bg);
        Self {
            width: w,
            height: h,
            layers: vec![bg_layer],
            active_layer: 0,
            editing_mask: false,
            next_layer_id: 2,
            history: HistoryStack::new(120),
            selection: None,
            floating: None,
            live_shape: None,
            file_path: None,
            source_metadata: None,
            needs_save_as_confirm: false,
            dirty: false,
            active_tx: None,
            active_stroke: None,
        }
    }

    /// Open an image or `.ora` file. Single-layer photos protect the original layer with `locked = true`
    /// (`is_original = true`), exactly like Photoshop's Background Lock!
    pub fn open_file(path: &Path, default_layer_name: impl Into<String>) -> Result<Self, String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mut doc = if ext == "ora" {
            let (w, h, layers) = ora::load_ora(path)?;
            let next_id = layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
            let active = layers.len().saturating_sub(1);
            Self {
                width: w,
                height: h,
                layers,
                active_layer: active,
                editing_mask: false,
                next_layer_id: next_id,
                history: HistoryStack::new(120),
                selection: None,
                floating: None,
                live_shape: None,
                file_path: Some(path.to_path_buf()),
                source_metadata: None,
                needs_save_as_confirm: false,
                dirty: false,
                active_tx: None,
                active_stroke: None,
            }
        } else {
            let (buf, meta) = PixelBuffer::load_file_with_metadata(path)?;
            let w = buf.width;
            let h = buf.height;
            let mut layer = Layer::from_buffer(1, default_layer_name, buf);
            layer.locked = true;
            layer.is_original = true;
            Self {
                width: w,
                height: h,
                layers: vec![layer],
                active_layer: 0,
                editing_mask: false,
                next_layer_id: 2,
                history: HistoryStack::new(120),
                selection: None,
                floating: None,
                live_shape: None,
                file_path: Some(path.to_path_buf()),
                source_metadata: meta,
                needs_save_as_confirm: true,
                dirty: false,
                active_tx: None,
                active_stroke: None,
            }
        };
        doc.file_path = Some(path.to_path_buf());
        Ok(doc)
    }

    pub fn save_file(&mut self, path: &Path) -> Result<(), String> {
        self.commit_overlays();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase();
        if ext == "ora" {
            ora::save_ora(path, self.width, self.height, &self.layers)?;
        } else {
            let flat = self.composite();
            flat.save_file_with_metadata(path, self.source_metadata.as_ref())?;
        }
        self.file_path = Some(path.to_path_buf());
        self.needs_save_as_confirm = false;
        self.dirty = false;
        Ok(())
    }

    pub fn snapshot(&self) -> DocumentSnapshot {
        DocumentSnapshot {
            width: self.width,
            height: self.height,
            layers: self.layers.clone(),
            active_layer: self.active_layer,
        }
    }

    fn apply_snapshot(&mut self, snap: DocumentSnapshot) {
        self.width = snap.width;
        self.height = snap.height;
        self.layers = snap.layers;
        self.active_layer = snap.active_layer.min(self.layers.len().saturating_sub(1));
        self.editing_mask = false;
        self.selection = None;
        self.floating = None;
        self.live_shape = None;
    }

    fn push_structural_change<F: FnOnce(&mut Self)>(&mut self, op: F) {
        let before = self.snapshot();
        op(self);
        let after = self.snapshot();
        self.history
            .push(HistoryEntry::FullSnapshot { before, after });
        self.dirty = true;
    }

    /// Record a pixel change on ONLY the active layer by diffing 64x64 tiles (avoids cloning all layers).
    fn push_active_layer_pixels_change<F: FnOnce(&mut PixelBuffer)>(&mut self, op: F) {
        let idx = self.active_layer;
        if idx >= self.layers.len() {
            return;
        }
        let before_buf = self.layers[idx].buffer.clone();
        op(&mut self.layers[idx].buffer);
        if let Some(entry) = diff_buffers_as_tiles(idx, &before_buf, &self.layers[idx].buffer) {
            self.history.push(entry);
            self.dirty = true;
        }
    }

    /// Record a change restricted to ONLY the active layer (pixels or mask), avoiding multi-layer clones.
    fn push_active_layer_change<F: FnOnce(&mut Layer)>(&mut self, op: F) {
        let idx = self.active_layer;
        if idx >= self.layers.len() {
            return;
        }
        let before = self.layers[idx].clone();
        op(&mut self.layers[idx]);
        let after = self.layers[idx].clone();
        self.history.push(HistoryEntry::LayerSnapshot {
            layer_index: idx,
            before,
            after,
        });
        self.dirty = true;
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo(&mut self) -> bool {
        self.cancel_stroke();
        self.commit_overlays();
        let Some(entry) = self.history.pop_undo() else {
            return false;
        };
        match entry {
            HistoryEntry::TileDiff {
                layer_index,
                before,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    for tile in &before {
                        tile.restore(&mut layer.buffer);
                    }
                }
            }
            HistoryEntry::LayerMeta {
                layer_index,
                before,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    before.apply_to(layer);
                }
            }
            HistoryEntry::LayerOpacity {
                layer_index,
                before,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    layer.opacity = before;
                }
            }
            HistoryEntry::LayerAdjustment {
                layer_index,
                before,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    layer.kind = LayerKind::Adjustment(before);
                }
            }
            HistoryEntry::LayerEffects {
                layer_index,
                before,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    layer.effects = before;
                }
            }
            HistoryEntry::LayerSnapshot {
                layer_index,
                before,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    *layer = before;
                }
            }
            HistoryEntry::FullSnapshot { before, .. } => {
                self.apply_snapshot(before);
            }
        }
        self.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.cancel_stroke();
        self.commit_overlays();
        let Some(entry) = self.history.pop_redo() else {
            return false;
        };
        match entry {
            HistoryEntry::TileDiff {
                layer_index,
                after,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    for tile in &after {
                        tile.restore(&mut layer.buffer);
                    }
                }
            }
            HistoryEntry::LayerMeta {
                layer_index,
                after,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    after.apply_to(layer);
                }
            }
            HistoryEntry::LayerOpacity {
                layer_index,
                after,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    layer.opacity = after;
                }
            }
            HistoryEntry::LayerAdjustment {
                layer_index,
                after,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    layer.kind = LayerKind::Adjustment(after);
                }
            }
            HistoryEntry::LayerEffects {
                layer_index,
                after,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    layer.effects = after;
                }
            }
            HistoryEntry::LayerSnapshot {
                layer_index,
                after,
                ..
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index) {
                    *layer = after;
                }
            }
            HistoryEntry::FullSnapshot { after, .. } => {
                self.apply_snapshot(after);
            }
        }
        self.dirty = true;
        true
    }

    pub fn composite(&self) -> PixelBuffer {
        let mut out = composite_layers(&self.layers, self.width, self.height);
        if let Some(ref fl) = self.floating {
            fl.render_into(&mut out);
        }
        if let Some(ref shape) = self.live_shape {
            shape.render_into(&mut out);
        }
        out
    }

    /// Build a screen-sized proxy for fast live adjustment slider previews on large images.
    /// Does not modify document layers or affect full-resolution `composite()`, save, or export.
    pub fn build_adjustment_preview_proxy(
        &self,
        max_w: u32,
        max_h: u32,
    ) -> Option<layer::AdjustmentPreviewProxy> {
        if self.floating.is_some() || self.live_shape.is_some() {
            return None;
        }
        layer::AdjustmentPreviewProxy::build(
            &self.layers,
            self.width,
            self.height,
            self.active_layer,
            max_w,
            max_h,
        )
    }

    pub fn active_layer_mut(&mut self) -> Option<&mut Layer> {
        self.layers.get_mut(self.active_layer)
    }

    pub fn active_layer_ref(&self) -> Option<&Layer> {
        self.layers.get(self.active_layer)
    }

    pub fn is_active_layer_locked(&self) -> bool {
        self.active_layer_ref().map(|l| l.locked).unwrap_or(false)
    }

    pub fn is_active_layer_original_locked(&self) -> bool {
        self.active_layer_ref()
            .map(|l| l.locked && l.is_original)
            .unwrap_or(false)
    }

    pub fn is_active_layer_editable(&self) -> bool {
        let Some(l) = self.active_layer_ref() else {
            return false;
        };
        if !l.visible || l.locked {
            return false;
        }
        if self.editing_mask {
            return l.mask.is_some();
        }
        matches!(l.kind, LayerKind::Raster)
    }

    pub fn pick_color(&self, x: u32, y: u32) -> Rgba {
        self.composite().get_pixel(x, y)
    }

    // ---- Layer Management, Masks, Adjustment Layers & Layer FX ----

    fn push_layer_meta_change<F: FnOnce(&mut Layer)>(&mut self, idx: usize, f: F) {
        let Some(before) = self.layers.get(idx).map(history::LayerMetaState::from_layer) else {
            return;
        };
        if let Some(l) = self.layers.get_mut(idx) {
            f(l);
        }
        let Some(after) = self.layers.get(idx).map(history::LayerMetaState::from_layer) else {
            return;
        };
        if before != after {
            self.history.push(HistoryEntry::LayerMeta {
                layer_index: idx,
                before,
                after,
            });
            self.dirty = true;
        }
    }

    pub fn set_layer_locked(&mut self, idx: usize, locked: bool) {
        self.push_layer_meta_change(idx, |l| l.locked = locked);
    }

    pub fn add_layer(&mut self, name: impl Into<String>, fill: Rgba) -> usize {
        self.commit_overlays();
        let name = name.into();
        let mut inserted_idx = self.active_layer;
        self.push_structural_change(|doc| {
            let id = doc.next_layer_id;
            doc.next_layer_id += 1;
            let layer = Layer::new(id, name, doc.width, doc.height, fill);
            inserted_idx = (doc.active_layer + 1).min(doc.layers.len());
            doc.layers.insert(inserted_idx, layer);
            doc.active_layer = inserted_idx;
            doc.editing_mask = false;
        });
        inserted_idx
    }

    pub fn add_adjustment_layer(
        &mut self,
        name: impl Into<String>,
        params: AdjustmentLayerParams,
    ) -> usize {
        self.commit_overlays();
        let name = name.into();
        let mut inserted_idx = self.active_layer;
        self.push_structural_change(|doc| {
            let id = doc.next_layer_id;
            doc.next_layer_id += 1;
            let layer = Layer::new_adjustment(id, name, doc.width, doc.height, params);
            inserted_idx = (doc.active_layer + 1).min(doc.layers.len());
            doc.layers.insert(inserted_idx, layer);
            doc.active_layer = inserted_idx;
            doc.editing_mask = true;
        });
        inserted_idx
    }

    pub fn begin_history_group(&mut self) {
        self.history.begin_group();
    }

    pub fn end_history_group(&mut self) {
        self.history.end_group();
    }

    pub fn seal_history_coalescing(&mut self) {
        self.history.seal_coalescing();
    }

    pub fn update_active_adjustment(&mut self, params: AdjustmentLayerParams) {
        let idx = self.active_layer;
        let Some(layer) = self.layers.get_mut(idx) else {
            return;
        };
        let LayerKind::Adjustment(before) = layer.kind else {
            return;
        };
        if before == params {
            return;
        }
        layer.kind = LayerKind::Adjustment(params);
        self.history.push_or_coalesce_adjustment(idx, before, params);
        self.dirty = true;
    }

    pub fn update_active_effects(&mut self, fx: LayerEffects) {
        let idx = self.active_layer;
        let Some(layer) = self.layers.get_mut(idx) else {
            return;
        };
        let before = layer.effects;
        if before == fx {
            return;
        }
        layer.effects = fx;
        self.history.push_or_coalesce_effects(idx, before, fx);
        self.dirty = true;
    }

    pub fn add_mask_to_active(&mut self, reveal_all: bool) {
        self.commit_overlays();
        self.push_structural_change(|doc| {
            let fill = if reveal_all { Rgba::WHITE } else { Rgba::BLACK };
            let w = doc.width;
            let h = doc.height;
            if let Some(l) = doc.layers.get_mut(doc.active_layer) {
                l.mask = Some(PixelBuffer::new(w, h, fill));
                l.mask_enabled = true;
            }
            doc.editing_mask = true;
        });
    }

    pub fn set_active_layer_mask(&mut self, mask_buf: PixelBuffer) {
        self.commit_overlays();
        self.push_structural_change(|doc| {
            if let Some(l) = doc.layers.get_mut(doc.active_layer) {
                l.mask = Some(mask_buf);
                l.mask_enabled = true;
            }
        });
    }

    /// Apply AI background removal with BOTH edge-defringed foreground RGB and editable Layer Mask in 1 Undo step!
    pub fn set_active_layer_bg_removed(&mut self, defringed_buf: PixelBuffer, mask_buf: PixelBuffer) {
        self.commit_overlays();
        self.push_structural_change(|doc| {
            if let Some(l) = doc.layers.get_mut(doc.active_layer) {
                if matches!(l.kind, LayerKind::Raster) {
                    l.buffer = defringed_buf;
                }
                l.mask = Some(mask_buf);
                l.mask_enabled = true;
            }
        });
    }

    /// Photoshop-style Transform Active Layer (`Ctrl+T`): scale, rotate, or flip ONLY the active layer
    /// (and its mask) around its visible content center, keeping the rest of the canvas intact!
    pub fn transform_active_layer(
        &mut self,
        scale_pct_x: f32,
        scale_pct_y: f32,
        rot_deg: f32,
        flip_h: bool,
        flip_v: bool,
    ) -> bool {
        self.commit_overlays();
        if !self.is_active_layer_editable() {
            return false;
        }
        let sx = (scale_pct_x / 100.0).clamp(0.05, 8.0);
        let sy = (scale_pct_y / 100.0).clamp(0.05, 8.0);
        let canvas_w = self.width;
        let canvas_h = self.height;

        self.push_structural_change(|doc| {
            let Some(layer) = doc.layers.get_mut(doc.active_layer) else {
                return;
            };
            let (bx, by, bw, bh) = layer
                .buffer
                .non_transparent_bounds()
                .unwrap_or((0, 0, canvas_w, canvas_h));
            let cx = bx as f32 + bw as f32 * 0.5;
            let cy = by as f32 + bh as f32 * 0.5;

            let transform_buf = |src: &PixelBuffer, fill: Rgba| -> PixelBuffer {
                let mut patch = src.crop(bx, by, bw, bh);
                if flip_h {
                    patch = patch.flip_horizontal();
                }
                if flip_v {
                    patch = patch.flip_vertical();
                }
                let nw = ((bw as f32 * sx).round() as u32).clamp(1, 8192);
                let nh = ((bh as f32 * sy).round() as u32).clamp(1, 8192);
                if nw != bw || nh != bh {
                    patch = patch.scale(nw, nh, ResizeFilter::Bilinear);
                }
                if rot_deg.abs() > 0.05 {
                    patch = patch.rotate_angle(rot_deg);
                }
                let mut dst = PixelBuffer::new(canvas_w, canvas_h, fill);
                let ox = (cx - patch.width as f32 * 0.5).round() as i32;
                let oy = (cy - patch.height as f32 * 0.5).round() as i32;
                dst.blit_over(&patch, ox, oy, 1.0);
                dst
            };

            layer.buffer = transform_buf(&layer.buffer, Rgba::TRANSPARENT);
            if let Some(ref m) = layer.mask {
                layer.mask = Some(transform_buf(m, Rgba::BLACK));
            }
        });
        true
    }

    /// Replace the active raster layer's pixel buffer with Undo support (used by AI Magic Eraser & Portrait Bokeh).
    pub fn replace_active_layer_buffer(&mut self, new_buf: PixelBuffer) {
        self.commit_overlays();
        self.push_structural_change(|doc| {
            if let Some(l) = doc.layers.get_mut(doc.active_layer) {
                if matches!(l.kind, LayerKind::Raster) {
                    l.buffer = new_buf;
                }
            }
        });
    }

    /// Replace the active layer (and scale document + other layers) with an AI-upscaled image (Real-ESRGAN 2x/4x).
    pub fn apply_ai_upscaled_image(&mut self, upscaled: PixelBuffer) {
        self.commit_overlays();
        let nw = upscaled.width.max(1);
        let nh = upscaled.height.max(1);
        self.push_structural_change(|doc| {
            let active = doc.active_layer;
            for (idx, layer) in doc.layers.iter_mut().enumerate() {
                if idx == active && matches!(layer.kind, LayerKind::Raster) {
                    layer.buffer = upscaled.clone();
                } else {
                    layer.buffer = layer.buffer.scale(nw, nh, ResizeFilter::Bilinear);
                }
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.scale(nw, nh, ResizeFilter::Bilinear));
                }
            }
            doc.width = nw;
            doc.height = nh;
            doc.selection = None;
        });
    }

    pub fn add_mask_from_selection(&mut self) -> bool {
        let Some(sel) = self.selection.clone() else {
            return false;
        };
        let mask_buf = sel.to_layer_mask();
        self.set_active_layer_mask(mask_buf);
        self.selection = None;
        true
    }

    pub fn invert_active_mask(&mut self) -> bool {
        if self.active_layer_ref().and_then(|l| l.mask.as_ref()).is_none() {
            return false;
        }
        self.push_structural_change(|doc| {
            if let Some(ref mut m) = doc.layers[doc.active_layer].mask {
                invert_colors(m, None);
            }
        });
        true
    }

    pub fn remove_active_mask(&mut self) -> bool {
        if self.active_layer_ref().and_then(|l| l.mask.as_ref()).is_none() {
            return false;
        }
        self.push_structural_change(|doc| {
            doc.layers[doc.active_layer].mask = None;
            doc.editing_mask = false;
        });
        true
    }

    pub fn add_image_as_layer(&mut self, name: impl Into<String>, img: PixelBuffer) {
        self.commit_overlays();
        let name = name.into();
        self.push_structural_change(|doc| {
            let id = doc.next_layer_id;
            doc.next_layer_id += 1;
            let mut full = PixelBuffer::transparent(doc.width, doc.height);
            let ox = (doc.width as i32 - img.width as i32) / 2;
            let oy = (doc.height as i32 - img.height as i32) / 2;
            full.blit_over(&img, ox, oy, 1.0);
            let layer = Layer::from_buffer(id, name, full);
            let idx = (doc.active_layer + 1).min(doc.layers.len());
            doc.layers.insert(idx, layer);
            doc.active_layer = idx;
            doc.editing_mask = false;
        });
    }

    pub fn copy_selection_to_new_layer(&mut self, name: impl Into<String>) -> bool {
        let Some(sel) = self.selection.clone() else {
            return false;
        };
        let Some((bx, by, _, _)) = sel.bounds() else {
            return false;
        };
        let Some(copied) = self.copy_selection() else {
            return false;
        };
        let name = name.into();
        self.push_structural_change(|doc| {
            let id = doc.next_layer_id;
            doc.next_layer_id += 1;
            let mut full = PixelBuffer::transparent(doc.width, doc.height);
            full.blit_over(&copied, bx as i32, by as i32, 1.0);
            let layer = Layer::from_buffer(id, name, full);
            let idx = (doc.active_layer + 1).min(doc.layers.len());
            doc.layers.insert(idx, layer);
            doc.active_layer = idx;
            doc.editing_mask = false;
            doc.selection = None;
        });
        true
    }

    pub fn duplicate_active_layer(&mut self) {
        self.commit_overlays();
        if self.layers.is_empty() {
            return;
        }
        self.push_structural_change(|doc| {
            let id = doc.next_layer_id;
            doc.next_layer_id += 1;
            let mut dup = doc.layers[doc.active_layer].clone();
            dup.id = id;
            dup.locked = false;
            dup.is_original = false;
            dup.name = format!("{} (2)", dup.name);
            let idx = doc.active_layer + 1;
            doc.layers.insert(idx, dup);
            doc.active_layer = idx;
        });
    }

    pub fn delete_layer(&mut self, idx: usize) -> bool {
        self.commit_overlays();
        if self.layers.len() <= 1 || idx >= self.layers.len() {
            return false;
        }
        self.push_structural_change(|doc| {
            doc.layers.remove(idx);
            if doc.active_layer >= doc.layers.len() {
                doc.active_layer = doc.layers.len() - 1;
            }
            doc.editing_mask = false;
        });
        true
    }

    /// Preview moving the active raster layer (and its mask) from a pre-drag snapshot without pushing undo yet.
    pub fn preview_active_layer_move(
        &mut self,
        orig_buf: &PixelBuffer,
        orig_mask: Option<&PixelBuffer>,
        dx: i32,
        dy: i32,
    ) {
        if let Some(layer) = self.layers.get_mut(self.active_layer) {
            if matches!(layer.kind, LayerKind::Raster) && !layer.locked {
                layer.buffer = orig_buf.shifted(dx, dy, Rgba::TRANSPARENT);
                if let Some(m) = orig_mask {
                    layer.mask = Some(m.shifted(dx, dy, Rgba::BLACK));
                }
            }
        }
    }

    /// Commit an interactive layer move from a pre-drag snapshot as a single Undo step.
    pub fn commit_active_layer_move(
        &mut self,
        orig_buf: PixelBuffer,
        orig_mask: Option<PixelBuffer>,
        dx: i32,
        dy: i32,
    ) -> bool {
        if dx == 0 && dy == 0 {
            if let Some(layer) = self.layers.get_mut(self.active_layer) {
                layer.buffer = orig_buf;
                layer.mask = orig_mask;
            }
            return false;
        }
        if !self.is_active_layer_editable() {
            return false;
        }
        // Restore original state first so `push_structural_change` captures the exact pre-drag Undo snapshot!
        if let Some(layer) = self.layers.get_mut(self.active_layer) {
            layer.buffer = orig_buf;
            layer.mask = orig_mask;
        }
        self.push_structural_change(|doc| {
            if let Some(layer) = doc.layers.get_mut(doc.active_layer) {
                layer.buffer = layer.buffer.shifted(dx, dy, Rgba::TRANSPARENT);
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.shifted(dx, dy, Rgba::BLACK));
                }
            }
        });
        true
    }

    /// Nudge the active raster layer (and its mask) by `(dx, dy)` pixels with Undo support.
    pub fn translate_active_layer(&mut self, dx: i32, dy: i32) -> bool {
        if (dx == 0 && dy == 0) || !self.is_active_layer_editable() {
            return false;
        }
        self.push_structural_change(|doc| {
            if let Some(layer) = doc.layers.get_mut(doc.active_layer) {
                layer.buffer = layer.buffer.shifted(dx, dy, Rgba::TRANSPARENT);
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.shifted(dx, dy, Rgba::BLACK));
                }
            }
        });
        true
    }

    pub fn move_layer(&mut self, from: usize, to: usize) -> bool {
        self.commit_overlays();
        if from >= self.layers.len() || to >= self.layers.len() || from == to {
            return false;
        }
        self.push_structural_change(|doc| {
            let item = doc.layers.remove(from);
            doc.layers.insert(to, item);
            doc.active_layer = to;
        });
        true
    }

    pub fn set_layer_visibility(&mut self, idx: usize, visible: bool) {
        self.push_layer_meta_change(idx, |l| l.visible = visible);
    }

    pub fn set_layer_opacity(&mut self, idx: usize, opacity: f32) {
        let op = opacity.clamp(0.0, 1.0);
        let Some(layer) = self.layers.get_mut(idx) else {
            return;
        };
        let before = layer.opacity;
        if (before - op).abs() <= 0.001 {
            return;
        }
        layer.opacity = op;
        self.history.push_or_coalesce_opacity(idx, before, op);
        self.dirty = true;
    }

    pub fn set_layer_blend_mode(&mut self, idx: usize, mode: BlendMode) {
        self.push_layer_meta_change(idx, |l| l.blend_mode = mode);
    }

    pub fn rename_layer(&mut self, idx: usize, name: impl Into<String>) {
        let new_name = name.into();
        self.push_layer_meta_change(idx, |l| l.name = new_name);
    }

    pub fn merge_layer_down(&mut self, idx: usize) -> bool {
        self.commit_overlays();
        if idx == 0 || idx >= self.layers.len() {
            return false;
        }
        self.push_structural_change(|doc| {
            let upper = doc.layers.remove(idx);
            let lower = &mut doc.layers[idx - 1];
            let pair = [lower.clone(), upper];
            lower.buffer = composite_layers(&pair, doc.width, doc.height);
            lower.kind = LayerKind::Raster;
            lower.mask = None;
            lower.effects = LayerEffects::default();
            lower.opacity = 1.0;
            lower.blend_mode = BlendMode::Normal;
            lower.visible = true;
            lower.locked = false;
            doc.active_layer = idx - 1;
            doc.editing_mask = false;
        });
        true
    }

    pub fn flatten_layers(&mut self, name: impl Into<String>) {
        self.commit_overlays();
        if self.layers.len() <= 1 {
            return;
        }
        let name = name.into();
        self.push_structural_change(|doc| {
            let merged = composite_layers(&doc.layers, doc.width, doc.height);
            let id = doc.next_layer_id;
            doc.next_layer_id += 1;
            doc.layers = vec![Layer::from_buffer(id, name, merged)];
            doc.active_layer = 0;
            doc.editing_mask = false;
        });
    }

    // ---- Freehand Brush Strokes (supports painting on Layer OR on Layer Mask!) ----

    pub fn begin_stroke(&mut self, settings: &BrushSettings, x: f32, y: f32, pressure: f32) {
        self.commit_overlays();
        if !self.is_active_layer_editable() {
            return;
        }
        let sel = self.selection.as_ref();
        if self.editing_mask {
            let before = self.snapshot();
            let mut mask_settings = *settings;
            // In mask mode, convert brush color to grayscale luminance; eraser paints black (hide)
            if mask_settings.kind == brush::BrushKind::Eraser {
                mask_settings.kind = brush::BrushKind::Brush;
                mask_settings.color = Rgba::BLACK;
            } else {
                let l = (0.299 * mask_settings.color.r as f32
                    + 0.587 * mask_settings.color.g as f32
                    + 0.114 * mask_settings.color.b as f32)
                    .round() as u8;
                mask_settings.color = Rgba::rgb(l, l, l);
            }
            if let Some(ref mut mask_buf) = self.layers[self.active_layer].mask {
                let st = StrokeState::begin(mask_buf, None, sel, &mask_settings, x, y, pressure);
                self.active_stroke = Some(st);
                let after = self.snapshot();
                self.history
                    .push(HistoryEntry::FullSnapshot { before, after });
                self.dirty = true;
            }
            return;
        }
        let mut tx = TileTransaction::new(self.active_layer);
        let buf = &mut self.layers[self.active_layer].buffer;
        let st = StrokeState::begin(buf, Some(&mut tx), sel, settings, x, y, pressure);
        self.active_tx = Some(tx);
        self.active_stroke = Some(st);
        self.dirty = true;
    }

    pub fn continue_stroke(&mut self, settings: &BrushSettings, x: f32, y: f32, pressure: f32) {
        let Some(ref mut st) = self.active_stroke else {
            return;
        };
        let sel = self.selection.as_ref();
        if self.editing_mask {
            let mut mask_settings = *settings;
            if mask_settings.kind == brush::BrushKind::Eraser {
                mask_settings.kind = brush::BrushKind::Brush;
                mask_settings.color = Rgba::BLACK;
            } else {
                let l = (0.299 * mask_settings.color.r as f32
                    + 0.587 * mask_settings.color.g as f32
                    + 0.114 * mask_settings.color.b as f32)
                    .round() as u8;
                mask_settings.color = Rgba::rgb(l, l, l);
            }
            if let Some(ref mut mask_buf) = self.layers[self.active_layer].mask {
                st.stroke_to(mask_buf, None, sel, &mask_settings, x, y, pressure);
            }
            return;
        }
        let buf = &mut self.layers[self.active_layer].buffer;
        st.stroke_to(buf, self.active_tx.as_mut(), sel, settings, x, y, pressure);
    }

    pub fn end_stroke(&mut self) {
        self.active_stroke = None;
        if let Some(tx) = self.active_tx.take() {
            if let Some(layer) = self.layers.get(tx.layer_index) {
                if let Some(entry) = tx.finish(&layer.buffer) {
                    self.history.push(entry);
                    self.dirty = true;
                }
            }
        }
    }

    fn cancel_stroke(&mut self) {
        self.active_stroke = None;
        self.active_tx = None;
    }

    // ---- Step Annotation Stamp ----

    pub fn apply_step_stamp(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba, number: u32) {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        let mut tx = TileTransaction::new(self.active_layer);
        let pad = radius.ceil() as i32 + 4;
        let buf = &mut self.layers[self.active_layer].buffer;
        tx.touch_rect(
            buf,
            cx.floor() as i32 - pad,
            cy.floor() as i32 - pad,
            cx.ceil() as i32 + pad,
            cy.ceil() as i32 + pad,
        );
        stamp_step_badge(buf, cx, cy, radius, color, number);
        if let Some(entry) = tx.finish(buf) {
            self.history.push(entry);
            self.dirty = true;
        }
    }

    // ---- Live Shape & Floating Selection Commit ----

    pub fn commit_live_shape(&mut self) {
        let Some(shape) = self.live_shape.take() else {
            return;
        };
        if !self.is_active_layer_editable() {
            return;
        }
        if self.editing_mask {
            self.push_active_layer_change(|layer| {
                if let Some(ref mut mask_buf) = layer.mask {
                    shape.render_into(mask_buf);
                }
            });
        } else {
            self.push_active_layer_pixels_change(|buf| {
                shape.render_into(buf);
            });
        }
    }

    pub fn commit_floating(&mut self) {
        let Some(fl) = self.floating.take() else {
            return;
        };
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        self.push_active_layer_pixels_change(|buf| {
            fl.render_into(buf);
        });
    }

    pub fn commit_overlays(&mut self) {
        self.commit_live_shape();
        self.commit_floating();
    }

    pub fn commit_rgba_overlay(&mut self, overlay: &PixelBuffer, dx: i32, dy: i32) {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        let mut tx = TileTransaction::new(self.active_layer);
        let buf = &mut self.layers[self.active_layer].buffer;
        tx.touch_rect(
            buf,
            dx,
            dy,
            dx + overlay.width as i32,
            dy + overlay.height as i32,
        );
        buf.blit_over(overlay, dx, dy, 1.0);
        if let Some(entry) = tx.finish(buf) {
            self.history.push(entry);
            self.dirty = true;
        }
    }

    // ---- Flood Fill & Gradient ----

    pub fn apply_flood_fill(&mut self, x: u32, y: u32, color: Rgba, tolerance: u8) -> bool {
        self.commit_overlays();
        if !self.is_active_layer_editable() {
            return false;
        }
        let sel = self.selection.clone();
        let mut changed = false;
        if self.editing_mask {
            let l = (0.299 * color.r as f32 + 0.587 * color.g as f32 + 0.114 * color.b as f32).round() as u8;
            let idx = self.active_layer;
            let before = self.layers[idx].clone();
            if let Some(ref mut mask_buf) = self.layers[idx].mask {
                changed = flood_fill(mask_buf, x, y, Rgba::rgb(l, l, l), tolerance, sel.as_ref());
            }
            if changed {
                let after = self.layers[idx].clone();
                self.history.push(HistoryEntry::LayerSnapshot {
                    layer_index: idx,
                    before,
                    after,
                });
                self.dirty = true;
            }
        } else {
            self.push_active_layer_pixels_change(|buf| {
                changed = flood_fill(buf, x, y, color, tolerance, sel.as_ref());
            });
        }
        changed
    }

    pub fn apply_gradient(
        &mut self,
        kind: GradientKind,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        c0: Rgba,
        c1: Rgba,
    ) {
        self.commit_overlays();
        if !self.is_active_layer_editable() {
            return;
        }
        let sel = self.selection.clone();
        if self.editing_mask {
            self.push_active_layer_change(|layer| {
                if let Some(ref mut mask_buf) = layer.mask {
                    apply_gradient(mask_buf, kind, x0, y0, x1, y1, Rgba::WHITE, Rgba::BLACK, sel.as_ref());
                }
            });
        } else {
            self.push_active_layer_pixels_change(|buf| {
                apply_gradient(buf, kind, x0, y0, x1, y1, c0, c1, sel.as_ref());
            });
        }
    }

    // ---- Selection Operations ----

    pub fn select_all(&mut self) {
        self.commit_overlays();
        self.selection = Some(SelectionMask::full(self.width, self.height));
    }

    pub fn clear_selection(&mut self) {
        self.commit_floating();
        self.selection = None;
    }

    pub fn invert_selection(&mut self) {
        self.commit_floating();
        if let Some(ref mut sel) = self.selection {
            sel.invert();
        } else {
            self.selection = Some(SelectionMask::full(self.width, self.height));
        }
    }

    pub fn lift_selection(&mut self, transparent_bg: bool, bg_color: Rgba) -> bool {
        if self.floating.is_some() {
            return true;
        }
        let Some(sel) = self.selection.clone() else {
            return false;
        };
        if !self.is_active_layer_editable() || self.editing_mask {
            return false;
        }
        let clear_fill = if self.active_layer == 0 && self.layers.len() == 1 {
            bg_color
        } else {
            Rgba::TRANSPARENT
        };
        let before = self.snapshot();
        if let Some(fl) = FloatingSelection::lift_from_layer(
            &mut self.layers[self.active_layer].buffer,
            &sel,
            clear_fill,
            transparent_bg,
            bg_color,
        ) {
            let after = self.snapshot();
            self.history
                .push(HistoryEntry::FullSnapshot { before, after });
            self.floating = Some(fl);
            self.selection = None;
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn delete_selection_pixels(&mut self, bg_color: Rgba) -> bool {
        if self.floating.take().is_some() {
            self.dirty = true;
            return true;
        }
        let Some(sel) = self.selection.clone() else {
            return false;
        };
        if !self.is_active_layer_editable() {
            return false;
        }
        let clear_fill = if self.editing_mask {
            Rgba::BLACK
        } else if self.active_layer == 0 && self.layers.len() == 1 {
            bg_color
        } else {
            Rgba::TRANSPARENT
        };
        if self.editing_mask {
            self.push_active_layer_change(|layer| {
                if let Some(ref mut buf) = layer.mask {
                    for y in 0..buf.height {
                        for x in 0..buf.width {
                            if sel.contains(x, y) {
                                buf.set_pixel(x, y, clear_fill);
                            }
                        }
                    }
                }
            });
        } else {
            self.push_active_layer_pixels_change(|buf| {
                for y in 0..buf.height {
                    for x in 0..buf.width {
                        if sel.contains(x, y) {
                            buf.set_pixel(x, y, clear_fill);
                        }
                    }
                }
            });
        }
        true
    }

    pub fn copy_selection(&self) -> Option<PixelBuffer> {
        if let Some(ref fl) = self.floating {
            return Some(fl.buffer.clone());
        }
        if let Some(ref sel) = self.selection {
            let layer = self.active_layer_ref()?;
            return FloatingSelection::copy_from_layer(&layer.buffer, sel);
        }
        Some(self.composite())
    }

    pub fn paste_buffer(&mut self, buf: PixelBuffer, transparent_bg: bool, bg_color: Rgba) {
        self.commit_overlays();
        self.selection = None;
        self.floating = Some(FloatingSelection {
            buffer: buf,
            x: 0,
            y: 0,
            transparent_bg,
            bg_color,
        });
        self.dirty = true;
    }

    // ---- Canvas & Image Transforms (also transform every layer mask cleanly!) ----

    pub fn crop_to_rect(&mut self, x: u32, y: u32, w: u32, h: u32) {
        self.commit_overlays();
        self.push_structural_change(|doc| {
            let cw = w.max(1).min(doc.width.saturating_sub(x));
            let ch = h.max(1).min(doc.height.saturating_sub(y));
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.crop(x, y, cw, ch);
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.crop(x, y, cw, ch));
                }
            }
            doc.width = cw;
            doc.height = ch;
            doc.selection = None;
        });
    }

    pub fn crop_to_selection(&mut self) -> bool {
        let Some((x, y, w, h)) = self.selection.as_ref().and_then(|s| s.bounds()) else {
            return false;
        };
        self.crop_to_rect(x, y, w, h);
        true
    }

    pub fn resize_canvas(&mut self, new_w: u32, new_h: u32, anchor: CanvasAnchor, bg: Rgba) {
        self.commit_overlays();
        let nw = new_w.clamp(1, 16384);
        let nh = new_h.clamp(1, 16384);
        self.push_structural_change(|doc| {
            for (i, layer) in doc.layers.iter_mut().enumerate() {
                let fill = if i == 0 { bg } else { Rgba::TRANSPARENT };
                layer.buffer = layer.buffer.resize_canvas(nw, nh, anchor, fill);
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.resize_canvas(nw, nh, anchor, Rgba::WHITE));
                }
            }
            doc.width = nw;
            doc.height = nh;
            doc.selection = None;
        });
    }

    pub fn scale_image(&mut self, new_w: u32, new_h: u32, filter: ResizeFilter) {
        self.commit_overlays();
        let nw = new_w.clamp(1, 16384);
        let nh = new_h.clamp(1, 16384);
        self.push_structural_change(|doc| {
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.scale(nw, nh, filter);
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.scale(nw, nh, filter));
                }
            }
            doc.width = nw;
            doc.height = nh;
            doc.selection = None;
        });
    }

    pub fn skew_image(&mut self, deg_x: f32, deg_y: f32) {
        self.commit_overlays();
        self.push_structural_change(|doc| {
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.skew(deg_x, deg_y);
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.skew(deg_x, deg_y));
                }
            }
            if let Some(first) = doc.layers.first() {
                doc.width = first.buffer.width;
                doc.height = first.buffer.height;
            }
            doc.selection = None;
        });
    }

    pub fn rotate_90_cw(&mut self) {
        if let Some(ref mut fl) = self.floating {
            fl.rotate_90_cw();
            self.dirty = true;
            return;
        }
        self.commit_overlays();
        self.push_structural_change(|doc| {
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.rotate_90_cw();
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.rotate_90_cw());
                }
            }
            std::mem::swap(&mut doc.width, &mut doc.height);
            doc.selection = None;
        });
    }

    pub fn rotate_90_ccw(&mut self) {
        if let Some(ref mut fl) = self.floating {
            fl.rotate_90_ccw();
            self.dirty = true;
            return;
        }
        self.commit_overlays();
        self.push_structural_change(|doc| {
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.rotate_90_ccw();
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.rotate_90_ccw());
                }
            }
            std::mem::swap(&mut doc.width, &mut doc.height);
            doc.selection = None;
        });
    }

    pub fn rotate_180(&mut self) {
        self.commit_overlays();
        self.push_structural_change(|doc| {
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.rotate_180();
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.rotate_180());
                }
            }
            doc.selection = None;
        });
    }

    pub fn flip_horizontal(&mut self) {
        if let Some(ref mut fl) = self.floating {
            fl.flip_horizontal();
            self.dirty = true;
            return;
        }
        self.commit_overlays();
        self.push_structural_change(|doc| {
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.flip_horizontal();
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.flip_horizontal());
                }
            }
            doc.selection = None;
        });
    }

    pub fn flip_vertical(&mut self) {
        if let Some(ref mut fl) = self.floating {
            fl.flip_vertical();
            self.dirty = true;
            return;
        }
        self.commit_overlays();
        self.push_structural_change(|doc| {
            for layer in &mut doc.layers {
                layer.buffer = layer.buffer.flip_vertical();
                if let Some(ref m) = layer.mask {
                    layer.mask = Some(m.flip_vertical());
                }
            }
            doc.selection = None;
        });
    }

    // ---- Filters & Background Removal ----

    pub fn apply_adjust_colors(&mut self, adj: ColorAdjustments) {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        let sel = self.selection.clone();
        self.push_active_layer_pixels_change(|buf| {
            adjust_colors(buf, adj, sel.as_ref());
        });
    }

    pub fn apply_invert(&mut self) {
        self.commit_overlays();
        if !self.is_active_layer_editable() {
            return;
        }
        let sel = self.selection.clone();
        if self.editing_mask {
            self.push_active_layer_change(|layer| {
                if let Some(ref mut m) = layer.mask {
                    invert_colors(m, sel.as_ref());
                }
            });
        } else {
            self.push_active_layer_pixels_change(|buf| {
                invert_colors(buf, sel.as_ref());
            });
        }
    }

    pub fn apply_grayscale(&mut self) {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        let sel = self.selection.clone();
        self.push_active_layer_pixels_change(|buf| {
            grayscale(buf, sel.as_ref());
        });
    }

    pub fn apply_sepia(&mut self) {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        let sel = self.selection.clone();
        self.push_active_layer_pixels_change(|buf| {
            sepia(buf, sel.as_ref());
        });
    }

    pub fn apply_blur(&mut self, radius: u32) {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        let sel = self.selection.clone();
        self.push_active_layer_pixels_change(|buf| {
            gaussian_blur(buf, radius, sel.as_ref());
        });
    }

    pub fn apply_sharpen(&mut self, amount: f32) {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return;
        }
        let sel = self.selection.clone();
        self.push_active_layer_pixels_change(|buf| {
            sharpen(buf, amount, sel.as_ref());
        });
    }

    pub fn remove_background(&mut self, sensitivity: u8) -> u64 {
        self.commit_overlays();
        if !self.is_active_layer_editable() || self.editing_mask {
            return 0;
        }
        let mut removed = 0u64;
        self.push_active_layer_pixels_change(|buf| {
            removed = remove_background_smart(buf, sensitivity);
        });
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::{BlurMode, BrushKind};
    use crate::shapes::{FillStyle, OutlineStyle, ShapeKind};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_path(name: &str) -> PathBuf {
        let ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("sadeem_paint_test_{ns}_{name}"))
    }

    #[test]
    fn test_layers_compositing_blend_modes_and_merge() {
        let mut doc = Document::new(64, 64, Rgba::WHITE, "Background");
        doc.add_layer("Red", Rgba::new(200, 50, 50, 128));
        doc.set_layer_blend_mode(1, BlendMode::Multiply);
        let merged = doc.composite();
        let px = merged.get_pixel(10, 10);
        assert!(px.r > 200 && px.g < 200 && px.b < 200 && px.a == 255);
        assert!(doc.merge_layer_down(1));
        assert_eq!(doc.layers.len(), 1);
        assert!(doc.undo());
        assert_eq!(doc.layers.len(), 2);
        assert!(doc.redo());
        assert_eq!(doc.layers.len(), 1);
    }

    #[test]
    fn test_masks_adjustment_layers_effects_and_original_lock() {
        let mut doc = Document::new(64, 64, Rgba::rgb(120, 120, 120), "Original");
        doc.layers[0].locked = true;
        doc.layers[0].is_original = true;
        assert!(doc.is_active_layer_original_locked());
        assert!(!doc.is_active_layer_editable());

        // Adding a non-destructive Lighting/Adjustment layer brightens image without touching original pixels
        let adj = AdjustmentLayerParams {
            exposure: 0.8,
            warmth: 0.4,
            vignette: 0.3,
            ..AdjustmentLayerParams::default()
        };
        doc.add_adjustment_layer("Lighting", adj);
        let brightened = doc.composite().get_pixel(32, 32);
        assert!(brightened.r > 150);
        assert_eq!(doc.layers[0].buffer.get_pixel(32, 32), Rgba::rgb(120, 120, 120));

        // Mask hides half of a painted layer non-destructively
        doc.add_layer("Shape", Rgba::SADEEM_BURGUNDY);
        doc.add_mask_to_active(false); // black mask hides everything
        assert_eq!(doc.composite().get_pixel(32, 32), brightened);
        doc.invert_active_mask(); // white mask reveals burgundy
        assert_eq!(doc.composite().get_pixel(32, 32), Rgba::SADEEM_BURGUNDY);

        // Layer FX (Drop Shadow + Stroke)
        doc.add_layer("Dot", Rgba::TRANSPARENT);
        for y in 26..38 {
            for x in 26..38 {
                doc.layers[doc.active_layer].buffer.set_pixel(x, y, Rgba::WHITE);
            }
        }
        let mut fx = LayerEffects::default();
        fx.drop_shadow = true;
        fx.stroke = true;
        doc.update_active_effects(fx);
        let with_fx = doc.composite();
        // Stroke pixel right outside dot (24, 32) becomes burgundy
        assert_eq!(with_fx.get_pixel(24, 32), Rgba::SADEEM_BURGUNDY);
    }

    #[test]
    fn test_tile_undo_redo_all_brushes_blur_modes_and_step_stamp() {
        let mut doc = Document::new(128, 128, Rgba::WHITE, "Background");
        for &kind in BrushKind::ALL {
            for &bm in &[BlurMode::Gaussian, BlurMode::Pixelate, BlurMode::Smudge] {
                let settings = BrushSettings {
                    kind,
                    size: 12.0,
                    opacity: 0.9,
                    hardness: 0.7,
                    color: Rgba::SADEEM_BURGUNDY,
                    blur_mode: bm,
                    blur_strength: 0.8,
                };
                doc.begin_stroke(&settings, 20.0, 20.0, 1.0);
                doc.continue_stroke(&settings, 80.0, 60.0, 0.8);
                doc.end_stroke();
                if kind != BrushKind::BlurPixelate {
                    break;
                }
            }
        }
        assert!(doc.can_undo());
        while doc.can_undo() {
            assert!(doc.undo());
        }
        assert_eq!(doc.composite().get_pixel(50, 40), Rgba::WHITE);

        doc.apply_step_stamp(64.0, 64.0, 18.0, Rgba::SADEEM_BURGUNDY, 1);
        assert_eq!(doc.composite().get_pixel(54, 64), Rgba::SADEEM_BURGUNDY);
    }

    #[test]
    fn test_live_shapes_all_22_render_and_commit() {
        let mut doc = Document::new(160, 160, Rgba::TRANSPARENT, "Layer 1");
        for &kind in ShapeKind::ALL {
            doc.live_shape = Some(LiveShape {
                kind,
                x0: 20.0,
                y0: 20.0,
                x1: 140.0,
                y1: 130.0,
                ctrl_x: Some(80.0),
                ctrl_y: Some(10.0),
                points: vec![(30.0, 30.0), (120.0, 40.0), (90.0, 130.0)],
                rotation_deg: 10.0,
                stroke_width: 4.0,
                outline_style: OutlineStyle::Solid,
                fill_style: FillStyle::Solid,
                outline_color: Rgba::SADEEM_BURGUNDY,
                fill_color: Rgba::rgb(220, 200, 210),
            });
            let preview = doc.composite();
            assert!(preview.data.chunks_exact(4).any(|p| p[3] > 0), "Shape {kind:?} rendered empty");
            doc.commit_live_shape();
        }
        assert!(doc.live_shape.is_none());
        assert!(doc.can_undo());
    }

    #[test]
    fn test_selection_lasso_contour_magic_wand_flood_fill_and_crop() {
        let mut doc = Document::new(100, 100, Rgba::WHITE, "Background");
        doc.live_shape = Some(LiveShape {
            kind: ShapeKind::Rectangle,
            x0: 20.0,
            y0: 20.0,
            x1: 79.0,
            y1: 79.0,
            ctrl_x: None,
            ctrl_y: None,
            points: vec![],
            rotation_deg: 0.0,
            stroke_width: 4.0,
            outline_style: OutlineStyle::Solid,
            fill_style: FillStyle::None,
            outline_color: Rgba::BLACK,
            fill_color: Rgba::TRANSPARENT,
        });
        doc.commit_live_shape();

        assert!(doc.apply_flood_fill(50, 50, Rgba::SADEEM_BURGUNDY, 10));
        let wand = SelectionMask::from_magic_wand(&doc.layers[0].buffer, 50, 50, 10);
        assert!(wand.contains(50, 50));
        assert!(!wand.contains(5, 5));
        assert!(wand.contour_segments().len() >= 4);

        let lasso = SelectionMask::from_lasso(100, 100, &[(10.0, 10.0), (90.0, 10.0), (50.0, 90.0)]);
        assert!(lasso.contains(50, 30));
        assert!(!lasso.contains(2, 2));
        // Triangular lasso has way more contour segments than a simple 4-segment rectangle!
        assert!(lasso.contour_segments().len() > 20);

        doc.selection = Some(lasso);
        assert!(doc.copy_selection_to_new_layer("Cutout"));
        assert_eq!(doc.layers.len(), 2);

        doc.selection = Some(SelectionMask::from_rect(100, 100, 10, 10, 49, 49));
        assert!(doc.crop_to_selection());
        assert_eq!((doc.width, doc.height), (40, 40));
    }

    #[test]
    fn test_transforms_filters_remove_background_and_ora_roundtrip() {
        let mut doc = Document::new(80, 60, Rgba::WHITE, "Background");
        for y in 20..40 {
            for x in 25..55 {
                doc.layers[0].buffer.set_pixel(x, y, Rgba::SADEEM_BURGUNDY);
            }
        }
        // Instant non-destructive BG mask
        let mask = ai_bg::compute_instant_bg_mask(&doc.layers[0].buffer, 24);
        doc.set_active_layer_mask(mask);
        assert_eq!(doc.composite().get_pixel(2, 2).a, 0);
        assert_eq!(doc.composite().get_pixel(40, 30), Rgba::SADEEM_BURGUNDY);

        let ora_file = tmp_path("project.ora");
        doc.save_file(&ora_file).unwrap();
        let reloaded = Document::open_file(&ora_file, "BG").unwrap();
        assert_eq!((reloaded.width, reloaded.height), (80, 60));
        let _ = std::fs::remove_file(&ora_file);

        // Opened PNG protects original background layer with lock!
        let png_file = tmp_path("photo.png");
        doc.save_file(&png_file).unwrap();
        let opened = Document::open_file(&png_file, "Original").unwrap();
        assert!(opened.is_active_layer_original_locked());
        let _ = std::fs::remove_file(&png_file);

        // Layer Move tool translation + single-step Undo roundtrip
        let mut move_doc = Document::new(40, 40, Rgba::TRANSPARENT, "Layer 1");
        move_doc.layers[0].buffer.set_pixel(10, 10, Rgba::SADEEM_BURGUNDY);
        assert!(move_doc.translate_active_layer(5, 7));
        assert_eq!(move_doc.layers[0].buffer.get_pixel(15, 17), Rgba::SADEEM_BURGUNDY);
        assert_eq!(move_doc.layers[0].buffer.get_pixel(10, 10), Rgba::TRANSPARENT);
        assert!(move_doc.undo());
        assert_eq!(move_doc.layers[0].buffer.get_pixel(10, 10), Rgba::SADEEM_BURGUNDY);

        // PDF & SVG export bytes validation
        let pdf_bytes = doc.composite().encode_format("pdf", 90).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-1.4"));
        assert!(pdf_bytes.ends_with(b"%%EOF\n"));
        let svg_bytes = doc.composite().encode_format("svg", 90).unwrap();
        let svg_str = String::from_utf8(svg_bytes).unwrap();
        assert!(svg_str.contains("<svg") && svg_str.contains("data:image/png;base64,"));
    }

    #[test]
    fn test_real_onnxruntime_all_ai_models_if_present() {
        if !ai_bg::is_onnxruntime_available() {
            return;
        }
        let mut img = PixelBuffer::new(128, 96, Rgba::rgb(235, 238, 245));
        for y in 20..76 {
            for x in 36..92 {
                img.set_pixel(x, y, Rgba::SADEEM_BURGUNDY);
            }
        }

        // 1. ORMBG-1024 (Primary 1024x1024 background removal model)
        if let Some(model) = ai_bg::resolve_installed_model(ai_bg::AiBgModel::Ormbg1024) {
            let mask = ai_bg::compute_ai_foreground_mask_for(&img, ai_bg::AiBgModel::Ormbg1024, &model)
                .expect("ORMBG-1024 ONNX inference must succeed");
            assert_eq!((mask.width, mask.height), (128, 96));
            assert!(mask.data.chunks_exact(4).any(|p| p[0] > 180));
        }

        // 2. Silueta (if present)
        if let Some(model) = ai_bg::resolve_installed_model(ai_bg::AiBgModel::Silueta) {
            let mask = ai_bg::compute_ai_foreground_mask_for(&img, ai_bg::AiBgModel::Silueta, &model)
                .expect("Silueta ONNX inference must succeed");
            assert_eq!((mask.width, mask.height), (128, 96));
            assert!(mask.data.chunks_exact(4).any(|p| p[0] > 180));
        }

        // 2. IS-Net General Use (1024x1024)
        if let Some(model) = ai_bg::resolve_installed_model(ai_bg::AiBgModel::IsNetGeneral) {
            let mask = ai_bg::compute_ai_foreground_mask_for(&img, ai_bg::AiBgModel::IsNetGeneral, &model)
                .expect("IS-Net 1024px ONNX inference must succeed");
            assert_eq!((mask.width, mask.height), (128, 96));
            assert!(mask.data.chunks_exact(4).any(|p| p[0] > 180));
        }

        // 3. LaMa Inpainting (Magic Eraser — verify clean crimson-red restoration, zero channel/range blowup!)
        if let Some(model) = ai_bg::resolve_installed_model(ai_bg::AiBgModel::LamaInpaint) {
            let mut red_bg = PixelBuffer::new(200, 240, Rgba::rgb(185, 18, 22));
            for y in 70..170 {
                for x in 65..135 {
                    red_bg.set_pixel(x, y, Rgba::rgb(240, 240, 240));
                }
            }
            let mut erase = SelectionMask::empty(200, 240);
            for y in 68..172 {
                for x in 63..137 {
                    erase.mask[y * 200 + x] = 255;
                }
            }
            let restored = ai_bg::compute_lama_inpaint(&red_bg, &erase, &model)
                .expect("LaMa inpainting ONNX inference must succeed");
            assert_eq!((restored.width, restored.height), (200, 240));
            let center = restored.get_pixel(100, 120);
            assert!(
                center.r > 120 && center.g < 75 && center.b < 75,
                "LaMa center should reconstruct crimson background, got {:?}",
                center
            );
        }

        // 4. Real-ESRGAN x4v3 Super-Resolution (2x)
        if let Some(model) = ai_bg::resolve_installed_model(ai_bg::AiBgModel::RealEsrganX4) {
            let small = PixelBuffer::new(48, 36, Rgba::SADEEM_BURGUNDY);
            let up2 = ai_bg::compute_realesrgan_upscale(&small, 2, &model)
                .expect("Real-ESRGAN x4v3 ONNX inference must succeed");
            assert_eq!((up2.width, up2.height), (96, 72));
        }

        // 5. Depth-Anything-V2-Small INT8 (3D Depth + Portrait Bokeh)
        if let Some(model) = ai_bg::resolve_installed_model(ai_bg::AiBgModel::DepthAnythingV2) {
            let depth = ai_bg::compute_depth_map(&img, &model)
                .expect("Depth-Anything-V2 ONNX inference must succeed");
            assert_eq!((depth.width, depth.height), (128, 96));
            let bokeh = ai_bg::apply_depth_bokeh(&img, &depth, 0.85, 0.25, 0.65);
            assert_eq!((bokeh.width, bokeh.height), (128, 96));
        }

        // 6. MobileSAM Encoder + Decoder (verify exact coordinate alignment on non-square 399x501!)
        if let (Some(enc), Some(dec)) = (
            ai_bg::resolve_installed_model(ai_bg::AiBgModel::MobileSamEncoder),
            ai_bg::resolve_installed_model(ai_bg::AiBgModel::MobileSamDecoder),
        ) {
            let mut sam_img = PixelBuffer::new(399, 501, Rgba::rgb(150, 10, 10));
            for y in 100..420 {
                for x in 120..300 {
                    sam_img.set_pixel(x, y, Rgba::rgb(225, 225, 225));
                }
            }
            let emb = ai_bg::compute_sam_embeddings(&sam_img, &enc)
                .expect("MobileSAM encoder ONNX inference must succeed");
            let sel = ai_bg::compute_sam_point_mask(&emb, &[(200.0, 250.0, true)], &dec)
                .expect("MobileSAM decoder ONNX inference must succeed");
            assert_eq!((sel.width, sel.height), (399, 501));
            let (bx, by, bw, bh) = sel.bounds().expect("MobileSAM must detect centered object");
            assert!(
                bx >= 110 && bx <= 130 && by >= 90 && by <= 115 && bw >= 165 && bh >= 300,
                "MobileSAM bbox must align accurately with (120,100,180x320), got ({bx},{by},{bw}x{bh})"
            );
        }
    }

    #[test]
    fn test_jpeg_exif_orientation_metadata_quality_and_save_protection() {
        // Create a landscape 120x80 JPEG and inject EXIF APP1 with Orientation=6 (90° CW -> portrait 80x120) + ICC APP2
        let src = PixelBuffer::new(120, 80, Rgba::rgb(40, 110, 200));
        let base_jpg = src.encode_format("jpg", 95).unwrap();
        // Minimal little-endian TIFF EXIF with 1 IFD0 entry: Orientation (0x0112) = 6
        let mut exif_payload = b"Exif\0\0II".to_vec();
        exif_payload.extend_from_slice(&42u16.to_le_bytes());
        exif_payload.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset
        exif_payload.extend_from_slice(&1u16.to_le_bytes()); // 1 entry
        exif_payload.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation tag
        exif_payload.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        exif_payload.extend_from_slice(&1u32.to_le_bytes()); // count 1
        exif_payload.extend_from_slice(&6u16.to_le_bytes()); // Rotate 90 CW
        exif_payload.extend_from_slice(&0u16.to_le_bytes()); // pad
        exif_payload.extend_from_slice(&0u32.to_le_bytes()); // next IFD = 0
        let icc_payload = b"ICC_PROFILE\0\x01\x01DUMMY_ICC_DATA".to_vec();

        let meta = buffer::JpegMetadata {
            segments: vec![(0xE1, exif_payload), (0xE2, icc_payload)],
        };
        let photo_bytes = buffer::inject_jpeg_metadata(&base_jpg, &meta);
        let in_path = tmp_path("phone_portrait.jpg");
        let out_path = tmp_path("phone_portrait_saved.jpg");
        std::fs::write(&in_path, &photo_bytes).unwrap();

        let mut doc = Document::open_file(&in_path, "BG").unwrap();
        // 1. EXIF Orientation=6 applied -> upright portrait 80x120
        assert_eq!((doc.width, doc.height), (80, 120));
        // 2. Opened photo requires Save As confirmation before overwriting original
        assert!(doc.needs_save_as_confirm);
        assert!(doc.source_metadata.is_some());

        // 3. Save to new path preserves EXIF (with Orientation reset to 1) & ICC profile, and uses high quality >= 92
        doc.save_file(&out_path).unwrap();
        assert!(!doc.needs_save_as_confirm);
        let saved_bytes = std::fs::read(&out_path).unwrap();
        assert!(saved_bytes.windows(6).any(|w| w == b"Exif\0\0"));
        assert!(saved_bytes.windows(12).any(|w| w == b"ICC_PROFILE\0"));
        // Re-opening saved JPEG must stay upright 80x120 (not double-rotated!)
        let reopened = Document::open_file(&out_path, "BG").unwrap();
        assert_eq!((reopened.width, reopened.height), (80, 120));

        let _ = std::fs::remove_file(&in_path);
        let _ = std::fs::remove_file(&out_path);
    }

    #[test]
    fn test_single_layer_tile_diff_undo_and_memory_cap() {
        let mut doc = Document::new(256, 256, Rgba::rgb(200, 100, 50), "BG");
        // Add 2 extra layers so full-doc snapshot would be 3x larger than 1 layer
        doc.add_layer("L2", Rgba::TRANSPARENT);
        doc.add_layer("L3", Rgba::TRANSPARENT);
        doc.active_layer = 0;
        // Set a strict 1 MiB cap for testing
        doc.history.set_max_bytes(1024 * 1024);

        let orig_px = doc.layers[0].buffer.get_pixel(10, 10);
        // Apply 12 filter operations on layer 0 only
        for _ in 0..12 {
            doc.apply_invert();
        }
        // Memory MUST stay within the configured byte cap!
        assert!(
            doc.history.total_bytes() <= 1024 * 1024,
            "History bytes {} exceeded 1 MiB cap",
            doc.history.total_bytes()
        );
        // Most recent operation can still be undone and redone accurately
        let before_undo = doc.layers[0].buffer.get_pixel(10, 10);
        assert!(doc.undo());
        let after_undo = doc.layers[0].buffer.get_pixel(10, 10);
        assert_ne!(before_undo, after_undo);
        assert!(doc.redo());
        assert_eq!(doc.layers[0].buffer.get_pixel(10, 10), before_undo);
        let _ = orig_px;
    }

    #[test]
    fn test_slider_coalescing_for_opacity_adjustments_and_effects() {
        let mut doc = Document::new(64, 64, Rgba::rgb(80, 120, 160), "BG");
        doc.add_layer("Obj", Rgba::rgb(200, 100, 50));
        let idx = doc.active_layer;

        // Two separate opacity drags separated by seal_history_coalescing -> 2 undo steps
        for v in (60..100).rev() {
            doc.set_layer_opacity(idx, v as f32 / 100.0);
        }
        doc.seal_history_coalescing();
        for v in (20..60).rev() {
            doc.set_layer_opacity(idx, v as f32 / 100.0);
        }
        assert!(doc.undo());
        assert!((doc.layers[idx].opacity - 0.60).abs() < 0.002);
        assert!(doc.undo());
        assert!((doc.layers[idx].opacity - 1.0).abs() < 0.002);
        assert!(doc.redo());
        assert!((doc.layers[idx].opacity - 0.60).abs() < 0.002);
        assert!(doc.redo());
        assert!((doc.layers[idx].opacity - 0.20).abs() < 0.002);

        // Effects live drag coalesces into 1 undo step preserving before & after
        let fx_before = doc.layers[idx].effects;
        for b in 1..=12u32 {
            doc.update_active_effects(LayerEffects {
                drop_shadow: true,
                shadow_blur: b,
                ..fx_before
            });
        }
        let fx_after = doc.layers[idx].effects;
        assert_eq!(fx_after.shadow_blur, 12);
        assert!(doc.undo());
        assert_eq!(doc.layers[idx].effects, fx_before);
        assert!(doc.redo());
        assert_eq!(doc.layers[idx].effects, fx_after);

        // Adjustment drag coalesces into 1 undo step and never deletes the layer
        doc.add_adjustment_layer("Adj", AdjustmentLayerParams::default());
        let adj_count = doc.layers.len();
        for step in 1..=20 {
            doc.update_active_adjustment(AdjustmentLayerParams {
                exposure: step as f32 * 0.05,
                ..Default::default()
            });
        }
        assert!(doc.undo());
        assert_eq!(doc.layers.len(), adj_count);
        assert_eq!(
            doc.layers[doc.active_layer].kind,
            LayerKind::Adjustment(AdjustmentLayerParams::default())
        );
        assert!(doc.redo());
        assert_eq!(
            doc.layers[doc.active_layer].kind,
            LayerKind::Adjustment(AdjustmentLayerParams {
                exposure: 1.0,
                ..Default::default()
            })
        );
    }
}
