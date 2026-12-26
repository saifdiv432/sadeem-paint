//! Shared interactive canvas & tool state for Sadeem Paint v2.

use crate::text_render::TextSpec;
use sadeem_paint_core::ai_bg::SamImageEmbeddings;
use sadeem_paint_core::brush::{BlurMode, BrushKind, BrushSettings};
use sadeem_paint_core::buffer::PixelBuffer;
use sadeem_paint_core::color::Rgba;
use sadeem_paint_core::fill::GradientKind;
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

    // Cached composite & selection contour segments
    pub cached_composite: Option<PixelBuffer>,
    pub composite_dirty: bool,
    pub cached_sel_contours: Vec<(u32, u32, u32, u32)>,
    pub sel_contour_dirty: bool,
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
            show_rulers: true,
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
            composite_dirty: true,
            cached_sel_contours: Vec::new(),
            sel_contour_dirty: true,
        }
    }

    pub fn invalidate(&mut self) {
        self.composite_dirty = true;
    }

    pub fn invalidate_selection(&mut self) {
        self.sel_contour_dirty = true;
    }

    pub fn ensure_composite(&mut self) -> &PixelBuffer {
        if self.composite_dirty || self.cached_composite.is_none() {
            self.cached_composite = Some(self.doc.composite());
            self.composite_dirty = false;
        }
        self.cached_composite.as_ref().unwrap()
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
            self.sam_cache = None;
            self.invalidate();
            return true;
        }
        self.text_spec.text.clear();
        false
    }
}
