//! Shared interactive canvas & tool state for Sadeem Paint v2.

use crate::text_render::{render_text_to_buffer, TextSpec};
use cairo::{Format, ImageSurface};
use sadeem_paint_core::ai_bg::SamImageEmbeddings;
use sadeem_paint_core::brush::{BlurMode, BrushKind, BrushSettings};
use sadeem_paint_core::buffer::PixelBuffer;
use sadeem_paint_core::color::Rgba;
use sadeem_paint_core::fill::GradientKind;
use sadeem_paint_core::layer::{AdjustmentPreviewProxy, LayerKind};
use sadeem_paint_core::selection::SelectionMask;
use sadeem_paint_core::shapes::{FillStyle, OutlineStyle, ShapeKind};
use sadeem_paint_core::Document;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    SmartSelect,
    SelectRect,
    SelectLasso,
    MagicWand,
    Brush,
    Eraser,
    MagicEraser,
    Fill,
    Gradient,
    Text,
    Shape,
    Eyedropper,
    StepStamp,
    BlurBrush,
    Crop,
    Zoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasResizeHandle {
    Right,
    Bottom,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeHandle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropAspect {
    Free,
    Square,
    Ratio16x9,
    Ratio4x3,
}

#[derive(Debug, Clone)]
pub struct ActiveTextOverlay {
    pub x: f32,
    pub y: f32,
    pub spec: TextSpec,
}

pub struct AppState {
    pub doc: Document,
    pub tool: Tool,
    pub brush_kind: BrushKind,
    pub brush_size: f32,
    pub brush_opacity: f32,
    pub brush_hardness: f32,
    pub blur_mode: BlurMode,
    pub blur_strength: f32,
    pub fill_tolerance: u8,
    pub gradient_kind: GradientKind,
    pub shape_kind: ShapeKind,
    pub outline_style: OutlineStyle,
    pub fill_style: FillStyle,
    pub color1: Rgba,
    pub color2: Rgba,
    pub active_color_slot: u8,
    pub transparent_selection: bool,
    pub step_counter: u32,
    pub zoom: f64,
    pub pan_x: f64,
    pub pan_y: f64,
    pub user_panned_or_zoomed: bool,
    pub show_rulers: bool,
    pub show_grid: bool,
    pub cursor_doc_pos: Option<(i32, i32)>,
    pub shift_held: bool,

    // Interactive drag states
    pub space_panning: bool,
    pub is_panning: bool,
    pub pan_start: (f64, f64),
    pub pan_origin: (f64, f64),
    pub drag_start_doc: Option<(f32, f32)>,
    pub drag_curr_doc: Option<(f32, f32)>,
    pub lasso_points: Vec<(f32, f32)>,
    pub moving_floating_offset: Option<(f32, f32)>,
    pub moving_layer_snapshot: Option<(PixelBuffer, Option<PixelBuffer>, (f32, f32))>,
    pub moving_shape_last: Option<(f32, f32)>,
    pub resizing_shape_handle: Option<ShapeHandle>,
    pub moving_text_offset: Option<(f32, f32)>,
    pub scaling_text_start: Option<(f32, f64)>,
    pub resizing_handle: Option<CanvasResizeHandle>,
    pub resize_preview: Option<(u32, u32)>,
    pub crop_aspect: CropAspect,
    pub crop_rect: Option<(u32, u32, u32, u32)>,
    pub active_text: Option<ActiveTextOverlay>,
    pub text_spec: TextSpec,

    // AI Studio interactive tool states (Magic Eraser stroke mask + MobileSAM cached embeddings/points)
    pub magic_erase_mask: Option<SelectionMask>,
    pub magic_erase_last: Option<(f32, f32)>,
    pub sam_cache: Option<(u32, u32, u64, SamImageEmbeddings)>,
    pub sam_points: Vec<(f32, f32, bool)>,
    pub ai_busy: bool,

    // Cached composite, GPU/Cairo surfaces, Pango text preview & selection contours
    pub cached_composite: Option<PixelBuffer>,
    pub cached_cairo_surface: Option<ImageSurface>,
    pub composite_dirty: bool,
    pub adj_preview_dragging: bool,
    pub adj_preview_proxy: Option<AdjustmentPreviewProxy>,
    pub adj_preview_surface: Option<ImageSurface>,
    pub adj_preview_dirty: bool,
    pub cached_text_preview: Option<(TextSpec, ImageSurface, u32, u32)>,
    pub cached_magic_surface: Option<ImageSurface>,
    pub magic_surface_dirty: bool,
    pub cached_sel_contours: Vec<(u32, u32, u32, u32)>,
    pub sel_contour_dirty: bool,
    pub ui_layers_rev: u64,
}

impl AppState {
    pub fn new(bg_name: &str) -> Self {
        Self {
            doc: Document::new(1280, 720, Rgba::WHITE, bg_name),
            tool: Tool::Move,
            brush_kind: BrushKind::Brush,
            brush_size: 8.0,
            brush_opacity: 1.0,
            brush_hardness: 0.85,
            blur_mode: BlurMode::Gaussian,
            blur_strength: 0.65,
            fill_tolerance: 28,
            gradient_kind: GradientKind::Linear,
            shape_kind: ShapeKind::Rectangle,
            outline_style: OutlineStyle::Solid,
            fill_style: FillStyle::None,
            color1: Rgba::BLACK,
            color2: Rgba::WHITE,
            active_color_slot: 1,
            transparent_selection: false,
            step_counter: 1,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            user_panned_or_zoomed: false,
            show_rulers: false,
            show_grid: false,
            cursor_doc_pos: None,
            shift_held: false,
            space_panning: false,
            is_panning: false,
            pan_start: (0.0, 0.0),
            pan_origin: (0.0, 0.0),
            drag_start_doc: None,
            drag_curr_doc: None,
            lasso_points: Vec::new(),
            moving_floating_offset: None,
            moving_layer_snapshot: None,
            moving_shape_last: None,
            resizing_shape_handle: None,
            moving_text_offset: None,
            scaling_text_start: None,
            resizing_handle: None,
            resize_preview: None,
            crop_aspect: CropAspect::Free,
            crop_rect: None,
            active_text: None,
            text_spec: TextSpec::default(),
            magic_erase_mask: None,
            magic_erase_last: None,
            sam_cache: None,
            sam_points: Vec::new(),
            ai_busy: false,
            cached_composite: None,
            cached_cairo_surface: None,
            composite_dirty: true,
            adj_preview_dragging: false,
            adj_preview_proxy: None,
            adj_preview_surface: None,
            adj_preview_dirty: false,
            cached_text_preview: None,
            cached_magic_surface: None,
            magic_surface_dirty: true,
            cached_sel_contours: Vec::new(),
            sel_contour_dirty: true,
            ui_layers_rev: 1,
        }
    }

    pub fn invalidate(&mut self) {
        self.composite_dirty = true;
        self.adj_preview_proxy = None;
        self.adj_preview_surface = None;
        self.adj_preview_dirty = false;
        self.ui_layers_rev = self.ui_layers_rev.wrapping_add(1);
    }

    pub fn begin_adjustment_preview(&mut self) {
        self.adj_preview_dragging = true;
        self.adj_preview_dirty = true;
    }

    pub fn mark_adjustment_preview_dirty(&mut self) {
        self.adj_preview_dirty = true;
        self.composite_dirty = true;
    }

    pub fn end_adjustment_preview(&mut self) {
        self.adj_preview_dragging = false;
        self.adj_preview_proxy = None;
        self.adj_preview_surface = None;
        self.adj_preview_dirty = false;
        self.invalidate();
    }

    pub fn mark_layers_dirty(&mut self) {
        self.ui_layers_rev = self.ui_layers_rev.wrapping_add(1);
    }

    pub fn mark_magic_dirty(&mut self) {
        self.magic_surface_dirty = true;
    }

    pub fn invalidate_selection(&mut self) {
        self.sel_contour_dirty = true;
    }

    pub fn ensure_composite(&mut self) -> &PixelBuffer {
        if self.composite_dirty || self.cached_composite.is_none() {
            self.cached_composite = Some(self.doc.composite());
            self.cached_cairo_surface = None;
            self.composite_dirty = false;
        }
        self.cached_composite.as_ref().unwrap()
    }

    pub fn ensure_composite_surface(&mut self) -> Option<&ImageSurface> {
        if self.composite_dirty || self.cached_composite.is_none() {
            self.cached_composite = Some(self.doc.composite());
            self.cached_cairo_surface = None;
            self.composite_dirty = false;
        }
        if self.cached_cairo_surface.is_none() {
            if let Some(ref comp) = self.cached_composite {
                self.cached_cairo_surface = pixel_buffer_to_surface(comp);
            }
        }
        self.cached_cairo_surface.as_ref()
    }

    /// Returns the viewport surface & its pixel dimensions:
    /// uses a screen-sized downscaled proxy while dragging adjustment sliders,
    /// and full-resolution composite at all other times (including on release, save, and export).
    pub fn ensure_viewport_surface(&mut self, max_w: u32, max_h: u32) -> Option<(&ImageSurface, u32, u32)> {
        if self.adj_preview_dragging {
            let active_params = self.doc.active_layer_ref().and_then(|l| match l.kind {
                LayerKind::Adjustment(p) => Some(p),
                LayerKind::Raster => None,
            });
            if let Some(params) = active_params {
                let needs_proxy = match self.adj_preview_proxy {
                    Some(ref p) => p.layer_index != self.doc.active_layer,
                    None => true,
                };
                if needs_proxy {
                    self.adj_preview_proxy = self.doc.build_adjustment_preview_proxy(max_w, max_h);
                    self.adj_preview_surface = None;
                    self.adj_preview_dirty = true;
                }
                if let Some(ref proxy) = self.adj_preview_proxy {
                    let pw = proxy.width;
                    let ph = proxy.height;
                    if self.adj_preview_dirty || self.adj_preview_surface.is_none() {
                        let buf = proxy.render(&params);
                        self.adj_preview_surface = pixel_buffer_to_surface(&buf);
                        self.adj_preview_dirty = false;
                    }
                    if let Some(ref surf) = self.adj_preview_surface {
                        return Some((surf, pw, ph));
                    }
                }
            }
        }
        let dw = self.doc.width;
        let dh = self.doc.height;
        self.ensure_composite_surface().map(|s| (s, dw, dh))
    }

    /// Cached Pango+Cairo live text surface & dimensions — zero re-shaping on mouse move or static redraws!
    pub fn ensure_text_preview(&mut self) -> Option<(&ImageSurface, u32, u32)> {
        let spec = self.active_text.as_ref()?.spec.clone();
        if spec.text.is_empty() {
            self.cached_text_preview = None;
            return None;
        }
        let needs_rebuild = match self.cached_text_preview {
            Some((ref prev_spec, _, _, _)) => prev_spec != &spec,
            None => true,
        };
        if needs_rebuild {
            if let Some(buf) = render_text_to_buffer(&spec) {
                let w = buf.width;
                let h = buf.height;
                if let Some(surf) = pixel_buffer_to_surface(&buf) {
                    self.cached_text_preview = Some((spec, surf, w, h));
                } else {
                    self.cached_text_preview = None;
                }
            } else {
                self.cached_text_preview = None;
            }
        }
        self.cached_text_preview
            .as_ref()
            .map(|(_, surf, w, h)| (surf, *w, *h))
    }

    pub fn cached_active_text_size(&self) -> (f64, f64) {
        if let Some(ref ov) = self.active_text {
            if let Some((ref prev_spec, _, w, h)) = self.cached_text_preview {
                if prev_spec == &ov.spec {
                    return (w as f64, h as f64);
                }
            }
            return (130.0, (ov.spec.font_size * 1.35).max(24.0));
        }
        (0.0, 0.0)
    }

    pub fn ensure_magic_surface(&mut self) -> Option<&ImageSurface> {
        let Some(ref emask) = self.magic_erase_mask else {
            self.cached_magic_surface = None;
            self.magic_surface_dirty = false;
            return None;
        };
        if emask.width != self.doc.width || emask.height != self.doc.height {
            self.cached_magic_surface = None;
            return None;
        }
        if self.magic_surface_dirty || self.cached_magic_surface.is_none() {
            let w = emask.width as i32;
            let h = emask.height as i32;
            let mut surf = ImageSurface::create(Format::ARgb32, w, h).ok()?;
            let stride = surf.stride() as usize;
            {
                let mut dst = surf.data().ok()?;
                // Premultiplied burgundy ARGB32 (r=164, g=30, b=62, a=128)
                let a = 128u8;
                let pb = ((62u16 * 128 + 127) / 255) as u8;
                let pg = ((30u16 * 128 + 127) / 255) as u8;
                let pr = ((164u16 * 128 + 127) / 255) as u8;
                let uw = emask.width as usize;
                for y in 0..emask.height as usize {
                    let srow = y * uw;
                    let drow = y * stride;
                    for x in 0..uw {
                        let di = drow + x * 4;
                        if emask.mask[srow + x] >= 128 {
                            dst[di] = pb;
                            dst[di + 1] = pg;
                            dst[di + 2] = pr;
                            dst[di + 3] = a;
                        } else {
                            dst[di] = 0;
                            dst[di + 1] = 0;
                            dst[di + 2] = 0;
                            dst[di + 3] = 0;
                        }
                    }
                }
            }
            surf.mark_dirty();
            self.cached_magic_surface = Some(surf);
            self.magic_surface_dirty = false;
        }
        self.cached_magic_surface.as_ref()
    }

    pub fn ensure_selection_contours(&mut self) -> &[(u32, u32, u32, u32)] {
        if self.sel_contour_dirty {
            self.cached_sel_contours = self
                .doc
                .selection
                .as_ref()
                .map(|s| s.contour_segments())
                .unwrap_or_default();
            self.sel_contour_dirty = false;
        }
        &self.cached_sel_contours
    }

    pub fn current_brush_settings(&self, use_secondary: bool) -> BrushSettings {
        let kind = match self.tool {
            Tool::Eraser => BrushKind::Eraser,
            Tool::BlurBrush => BrushKind::BlurPixelate,
            _ => self.brush_kind,
        };
        let color = if use_secondary { self.color2 } else { self.color1 };
        BrushSettings {
            kind,
            size: self.brush_size,
            opacity: self.brush_opacity,
            hardness: self.brush_hardness,
            color,
            blur_mode: self.blur_mode,
            blur_strength: self.blur_strength,
        }
    }

    pub fn swap_colors(&mut self) {
        std::mem::swap(&mut self.color1, &mut self.color2);
        self.text_spec.color = self.color1;
        self.text_spec.bg_color = self.color2;
        if let Some(ref mut t) = self.active_text {
            t.spec.color = self.color1;
            t.spec.bg_color = self.color2;
        }
        if let Some(ref mut s) = self.doc.live_shape {
            s.outline_color = self.color1;
            s.fill_color = self.color2;
            self.invalidate();
        }
    }

    pub fn set_active_color(&mut self, c: Rgba) {
        if self.active_color_slot == 2 {
            self.color2 = c;
        } else {
            self.color1 = c;
        }
        self.text_spec.color = self.color1;
        self.text_spec.bg_color = self.color2;
        if let Some(ref mut t) = self.active_text {
            t.spec.color = self.color1;
            t.spec.bg_color = self.color2;
        }
        if let Some(ref mut s) = self.doc.live_shape {
            s.outline_color = self.color1;
            s.fill_color = self.color2;
            self.invalidate();
        }
    }

    /// Commit active live text onto its OWN dedicated new transparent layer (Photoshop-style!)
    /// so text never destroys the underlying photo and always works even if the background layer is locked.
    pub fn commit_active_text(&mut self, layer_prefix: &str) -> bool {
        let Some(ov) = self.active_text.take() else {
            return false;
        };
        let trimmed = ov.spec.text.trim();
        if trimmed.is_empty() {
            self.text_spec.text.clear();
            return false;
        }
        if let Some(buf) = crate::text_render::render_text_to_buffer(&ov.spec) {
            let short: String = trimmed.chars().take(18).collect();
            let lname = format!("{layer_prefix}: {short}");
            let mut full = PixelBuffer::transparent(self.doc.width, self.doc.height);
            full.blit_over(&buf, ov.x.round() as i32, ov.y.round() as i32, 1.0);
            self.doc.add_image_as_layer(lname, full);
            self.text_spec.text.clear();
            self.cached_text_preview = None;
            self.sam_cache = None;
            self.invalidate();
            return true;
        }
        self.text_spec.text.clear();
        self.cached_text_preview = None;
        false
    }
}

pub fn pixel_buffer_to_surface(buf: &PixelBuffer) -> Option<ImageSurface> {
    let mut surface =
        ImageSurface::create(Format::ARgb32, buf.width as i32, buf.height as i32).ok()?;
    let stride = surface.stride() as usize;
    {
        let mut dst = surface.data().ok()?;
        let w = buf.width as usize;
        for y in 0..buf.height as usize {
            let src_row = y * w * 4;
            let dst_row = y * stride;
            for x in 0..w {
                let si = src_row + x * 4;
                let di = dst_row + x * 4;
                let a = buf.data[si + 3] as u16;
                if a == 255 {
                    dst[di] = buf.data[si + 2];
                    dst[di + 1] = buf.data[si + 1];
                    dst[di + 2] = buf.data[si];
                    dst[di + 3] = 255;
                } else if a == 0 {
                    dst[di] = 0;
                    dst[di + 1] = 0;
                    dst[di + 2] = 0;
                    dst[di + 3] = 0;
                } else {
                    dst[di] = ((buf.data[si + 2] as u16 * a + 127) / 255) as u8;
                    dst[di + 1] = ((buf.data[si + 1] as u16 * a + 127) / 255) as u8;
                    dst[di + 2] = ((buf.data[si] as u16 * a + 127) / 255) as u8;
                    dst[di + 3] = a as u8;
                }
            }
        }
    }
    surface.mark_dirty();
    Some(surface)
}
