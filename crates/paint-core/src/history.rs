//! Memory-efficient Tile-based (64x64) + Structural Undo/Redo history stack.

use crate::buffer::PixelBuffer;
use crate::layer::{AdjustmentLayerParams, BlendMode, Layer, LayerEffects};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const TILE_SIZE: u32 = 64;
/// Default memory cap for undo/redo history (256 MiB) so multi-layer high-MP editing never OOMs.
pub const DEFAULT_MAX_HISTORY_BYTES: usize = 256 * 1024 * 1024;
/// Consecutive slider updates within this window coalesce into a single Undo step.
const COALESCE_WINDOW: Duration = Duration::from_millis(600);

#[derive(Debug, Clone)]
pub struct TileData {
    pub tx: u32,
    pub ty: u32,
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
}

impl TileData {
    pub fn capture(buf: &PixelBuffer, tx: u32, ty: u32) -> Self {
        let x0 = tx * TILE_SIZE;
        let y0 = ty * TILE_SIZE;
        let w = TILE_SIZE.min(buf.width.saturating_sub(x0));
        let h = TILE_SIZE.min(buf.height.saturating_sub(y0));
        let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
        for row in 0..h {
            let src_start = (((y0 + row) as usize) * (buf.width as usize) + (x0 as usize)) * 4;
            let dst_start = (row as usize) * (w as usize) * 4;
            let bytes = (w as usize) * 4;
            pixels[dst_start..dst_start + bytes]
                .copy_from_slice(&buf.data[src_start..src_start + bytes]);
        }
        Self {
            tx,
            ty,
            w,
            h,
            pixels,
        }
    }

    pub fn restore(&self, buf: &mut PixelBuffer) {
        let x0 = self.tx * TILE_SIZE;
        let y0 = self.ty * TILE_SIZE;
        if x0 >= buf.width || y0 >= buf.height {
            return;
        }
        let w = self.w.min(buf.width - x0);
        let h = self.h.min(buf.height - y0);
        for row in 0..h {
            let src_start = (row as usize) * (self.w as usize) * 4;
            let dst_start = (((y0 + row) as usize) * (buf.width as usize) + (x0 as usize)) * 4;
            let bytes = (w as usize) * 4;
            buf.data[dst_start..dst_start + bytes]
                .copy_from_slice(&self.pixels[src_start..src_start + bytes]);
        }
    }
}

/// Active stroke tracker that captures original tiles lazily before they are mutated.
#[derive(Debug, Clone)]
pub struct TileTransaction {
    pub layer_index: usize,
    pub before_tiles: HashMap<(u32, u32), TileData>,
}

impl TileTransaction {
    pub fn new(layer_index: usize) -> Self {
        Self {
            layer_index,
            before_tiles: HashMap::new(),
        }
    }

    /// Snapshot all tiles intersecting pixel rect `[x0..=x1, y0..=y1]` before mutation.
    pub fn touch_rect(&mut self, buf: &PixelBuffer, x0: i32, y0: i32, x1: i32, y1: i32) {
        if buf.width == 0 || buf.height == 0 {
            return;
        }
        let cx0 = x0.clamp(0, buf.width as i32 - 1) as u32;
        let cy0 = y0.clamp(0, buf.height as i32 - 1) as u32;
        let cx1 = x1.clamp(0, buf.width as i32 - 1) as u32;
        let cy1 = y1.clamp(0, buf.height as i32 - 1) as u32;
        if cx0 > cx1 || cy0 > cy1 {
            return;
        }
        let tx0 = cx0 / TILE_SIZE;
        let ty0 = cy0 / TILE_SIZE;
        let tx1 = cx1 / TILE_SIZE;
        let ty1 = cy1 / TILE_SIZE;
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                self.before_tiles
                    .entry((tx, ty))
                    .or_insert_with(|| TileData::capture(buf, tx, ty));
            }
        }
    }

    pub fn finish(self, after_buf: &PixelBuffer) -> Option<HistoryEntry> {
        if self.before_tiles.is_empty() {
            return None;
        }
        let mut before = Vec::with_capacity(self.before_tiles.len());
        let mut after = Vec::with_capacity(self.before_tiles.len());
        for ((tx, ty), btile) in self.before_tiles {
            let atile = TileData::capture(after_buf, tx, ty);
            if btile.pixels != atile.pixels {
                before.push(btile);
                after.push(atile);
            }
        }
        if before.is_empty() {
            return None;
        }
        Some(HistoryEntry::TileDiff {
            layer_index: self.layer_index,
            before,
            after,
        })
    }
}

/// Build a compact tile-diff entry comparing two same-sized buffers, storing ONLY changed 64x64 tiles.
pub fn diff_buffers_as_tiles(
    layer_index: usize,
    before_buf: &PixelBuffer,
    after_buf: &PixelBuffer,
) -> Option<HistoryEntry> {
    if before_buf.width != after_buf.width || before_buf.height != after_buf.height {
        return None;
    }
    let tiles_x = (before_buf.width + TILE_SIZE - 1) / TILE_SIZE;
    let tiles_y = (before_buf.height + TILE_SIZE - 1) / TILE_SIZE;
    let mut before = Vec::new();
    let mut after = Vec::new();
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let bt = TileData::capture(before_buf, tx, ty);
            let at = TileData::capture(after_buf, tx, ty);
            if bt.pixels != at.pixels {
                before.push(bt);
                after.push(at);
            }
        }
    }
    if before.is_empty() {
        return None;
    }
    Some(HistoryEntry::TileDiff {
        layer_index,
        before,
        after,
    })
}

fn layer_byte_size(layer: &Layer) -> usize {
    layer.buffer.data.len()
        + layer.mask.as_ref().map(|m| m.data.len()).unwrap_or(0)
        + layer.name.len()
        + 128
}

#[derive(Debug, Clone)]
pub struct DocumentSnapshot {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<Layer>,
    pub active_layer: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerMetaState {
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub blend_mode: BlendMode,
    pub locked: bool,
}

impl LayerMetaState {
    pub fn from_layer(l: &Layer) -> Self {
        Self {
            name: l.name.clone(),
            visible: l.visible,
            opacity: l.opacity,
            blend_mode: l.blend_mode,
            locked: l.locked,
        }
    }

    pub fn apply_to(&self, l: &mut Layer) {
        l.name = self.name.clone();
        l.visible = self.visible;
        l.opacity = self.opacity;
        l.blend_mode = self.blend_mode;
        l.locked = self.locked;
    }
}

#[derive(Debug, Clone)]
pub enum HistoryEntry {
    TileDiff {
        layer_index: usize,
        before: Vec<TileData>,
        after: Vec<TileData>,
    },
    LayerMeta {
        layer_index: usize,
        before: LayerMetaState,
        after: LayerMetaState,
    },
    LayerOpacity {
        layer_index: usize,
        before: f32,
        after: f32,
    },
    LayerAdjustment {
        layer_index: usize,
        before: AdjustmentLayerParams,
        after: AdjustmentLayerParams,
    },
    LayerEffects {
        layer_index: usize,
        before: LayerEffects,
        after: LayerEffects,
    },
    LayerSnapshot {
        layer_index: usize,
        before: Layer,
        after: Layer,
    },
    FullSnapshot {
        before: DocumentSnapshot,
        after: DocumentSnapshot,
    },
}

impl HistoryEntry {
    pub fn byte_size(&self) -> usize {
        match self {
            HistoryEntry::TileDiff { before, after, .. } => {
                before.iter().map(|t| t.pixels.len() + 32).sum::<usize>()
                    + after.iter().map(|t| t.pixels.len() + 32).sum::<usize>()
            }
            HistoryEntry::LayerMeta { before, after, .. } => {
                before.name.len() + after.name.len() + 64
            }
            HistoryEntry::LayerOpacity { .. } => 32,
            HistoryEntry::LayerAdjustment { .. } => 96,
            HistoryEntry::LayerEffects { .. } => 128,
            HistoryEntry::LayerSnapshot { before, after, .. } => {
                layer_byte_size(before) + layer_byte_size(after)
            }
            HistoryEntry::FullSnapshot { before, after } => {
                before.layers.iter().map(layer_byte_size).sum::<usize>()
                    + after.layers.iter().map(layer_byte_size).sum::<usize>()
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct HistoryStack {
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    max_entries: usize,
    max_bytes: usize,
    coalesce_open: bool,
    last_coalesce_time: Option<Instant>,
    explicit_group_depth: usize,
}

impl HistoryStack {
    pub fn new(max_entries: usize) -> Self {
        Self::with_limits(max_entries, DEFAULT_MAX_HISTORY_BYTES)
    }

    pub fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_entries: max_entries.max(8),
            max_bytes: max_bytes.max(1024 * 1024),
            coalesce_open: false,
            last_coalesce_time: None,
            explicit_group_depth: 0,
        }
    }

    pub fn total_bytes(&self) -> usize {
        self.undo.iter().map(HistoryEntry::byte_size).sum::<usize>()
            + self.redo.iter().map(HistoryEntry::byte_size).sum::<usize>()
    }

    pub fn set_max_bytes(&mut self, max_bytes: usize) {
        self.max_bytes = max_bytes.max(64 * 1024);
        self.enforce_limits();
    }

    fn enforce_limits(&mut self) {
        while self.undo.len() > self.max_entries {
            self.undo.remove(0);
        }
        while self.undo.len() > 1 && self.total_bytes() > self.max_bytes {
            self.undo.remove(0);
        }
    }

    fn can_coalesce_top(&self) -> bool {
        if !self.coalesce_open {
            return false;
        }
        if self.explicit_group_depth > 0 {
            return true;
        }
        self.last_coalesce_time
            .map(|t| t.elapsed() <= COALESCE_WINDOW)
            .unwrap_or(false)
    }

    /// Seal any open slider coalescing window so the next change starts a new Undo step.
    pub fn seal_coalescing(&mut self) {
        self.coalesce_open = false;
        self.last_coalesce_time = None;
    }

    /// Begin an explicit drag/gesture group so slow slider drags stay in one Undo step.
    pub fn begin_group(&mut self) {
        if self.explicit_group_depth == 0 {
            self.seal_coalescing();
        }
        self.explicit_group_depth += 1;
    }

    /// End an explicit drag/gesture group and seal the coalesced Undo step.
    pub fn end_group(&mut self) {
        if self.explicit_group_depth > 0 {
            self.explicit_group_depth -= 1;
            if self.explicit_group_depth == 0 {
                self.seal_coalescing();
            }
        }
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.redo.clear();
        self.seal_coalescing();
        self.undo.push(entry);
        self.enforce_limits();
    }

    pub fn push_or_coalesce_opacity(&mut self, layer_index: usize, before: f32, after: f32) {
        self.redo.clear();
        if self.can_coalesce_top() {
            if let Some(HistoryEntry::LayerOpacity {
                layer_index: li,
                before: orig_before,
                after: cur_after,
            }) = self.undo.last_mut()
            {
                if *li == layer_index {
                    *cur_after = after;
                    self.last_coalesce_time = Some(Instant::now());
                    if (*cur_after - *orig_before).abs() <= 1e-6 && self.explicit_group_depth == 0 {
                        self.undo.pop();
                        self.seal_coalescing();
                    }
                    return;
                }
            }
        }
        self.undo.push(HistoryEntry::LayerOpacity {
            layer_index,
            before,
            after,
        });
        self.coalesce_open = true;
        self.last_coalesce_time = Some(Instant::now());
        self.enforce_limits();
    }

    pub fn push_or_coalesce_adjustment(
        &mut self,
        layer_index: usize,
        before: AdjustmentLayerParams,
        after: AdjustmentLayerParams,
    ) {
        self.redo.clear();
        if self.can_coalesce_top() {
            if let Some(HistoryEntry::LayerAdjustment {
                layer_index: li,
                before: orig_before,
                after: cur_after,
            }) = self.undo.last_mut()
            {
                if *li == layer_index {
                    *cur_after = after;
                    self.last_coalesce_time = Some(Instant::now());
                    if *cur_after == *orig_before && self.explicit_group_depth == 0 {
                        self.undo.pop();
                        self.seal_coalescing();
                    }
                    return;
                }
            }
        }
        self.undo.push(HistoryEntry::LayerAdjustment {
            layer_index,
            before,
            after,
        });
        self.coalesce_open = true;
        self.last_coalesce_time = Some(Instant::now());
        self.enforce_limits();
    }

    pub fn push_or_coalesce_effects(
        &mut self,
        layer_index: usize,
        before: LayerEffects,
        after: LayerEffects,
    ) {
        self.redo.clear();
        if self.can_coalesce_top() {
            if let Some(HistoryEntry::LayerEffects {
                layer_index: li,
                before: orig_before,
                after: cur_after,
            }) = self.undo.last_mut()
            {
                if *li == layer_index {
                    *cur_after = after;
                    self.last_coalesce_time = Some(Instant::now());
                    if *cur_after == *orig_before && self.explicit_group_depth == 0 {
                        self.undo.pop();
                        self.seal_coalescing();
                    }
                    return;
                }
            }
        }
        self.undo.push(HistoryEntry::LayerEffects {
            layer_index,
            before,
            after,
        });
        self.coalesce_open = true;
        self.last_coalesce_time = Some(Instant::now());
        self.enforce_limits();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.seal_coalescing();
        self.explicit_group_depth = 0;
    }

    pub fn pop_undo(&mut self) -> Option<HistoryEntry> {
        self.seal_coalescing();
        let e = self.undo.pop()?;
        self.redo.push(e.clone());
        Some(e)
    }

    pub fn pop_redo(&mut self) -> Option<HistoryEntry> {
        self.seal_coalescing();
        let e = self.redo.pop()?;
        self.undo.push(e.clone());
        Some(e)
    }
}
