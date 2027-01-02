//! Interactive high-FPS GTK4 DrawingArea canvas (v2):
//! - True pixel-exact Marching-Ants contours for Free-form Lasso & Magic Wand selections
//! - Background Protection Lock prompt hook (Photoshop-style)
//! - Immediate focus & drag-to-move for Live Text tool
//! - Shift-constrain (perfect square/circle/45° line) for Live Shapes
//! - Aspect-locked interactive Crop + Enter support
//! - Zero-glitch resize auto-centering on maximize/unmaximize

use crate::state::{
    pixel_buffer_to_surface, ActiveTextOverlay, AppState, CanvasResizeHandle, CropAspect,
    ShapeHandle, Tool,
};
use cairo::{Context, Extend, Filter, Format, ImageSurface, SurfacePattern};
use gtk4::gdk;
use gtk4::prelude::*;
use gtk4::{
    DrawingArea, EventControllerMotion, EventControllerScroll, EventControllerScrollFlags,
    GestureClick, GestureDrag,
};
use sadeem_paint_core::buffer::{CanvasAnchor, PixelBuffer};
use sadeem_paint_core::selection::SelectionMask;
use sadeem_paint_core::shapes::{LiveShape, ShapeKind};
use std::cell::RefCell;
use std::rc::Rc;

const RULER_THICKNESS: f64 = 22.0;

#[derive(Clone, Copy, Debug)]
pub struct FreeViewportRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Fit and center the document strictly inside the free viewport rectangle (between floating UI elements).
pub fn fit_document_to_free_rect(
    state: &mut AppState,
    view_w: f64,
    view_h: f64,
    free: FreeViewportRect,
) {
    let ruler_off = if state.show_rulers { RULER_THICKNESS } else { 0.0 };
    let fx = free.x.max(ruler_off + 16.0);
    let fy = free.y.max(ruler_off + 16.0);
    let fw = (free.width - (fx - free.x)).max(40.0);
    let fh = (free.height - (fy - free.y)).max(40.0);

    let zx = fw / state.doc.width.max(1) as f64;
    let zy = fh / state.doc.height.max(1) as f64;
    state.zoom = zx.min(zy).clamp(0.1, 8.0);

    // Center inside (fx, fy, fw, fh) relative to canvas_origin's default center
    let avail_w = (view_w - ruler_off).max(1.0);
    let avail_h = (view_h - ruler_off).max(1.0);
    let default_cx = ruler_off + avail_w * 0.5;
    let default_cy = ruler_off + avail_h * 0.5;
    let free_cx = fx + fw * 0.5;
    let free_cy = fy + fh * 0.5;
    state.pan_x = free_cx - default_cx;
    state.pan_y = free_cy - default_cy;
}

pub struct CanvasCallbacks {
    pub on_ui_sync: Rc<dyn Fn()>,
    pub on_cursor_moved: Rc<dyn Fn(i32, i32)>,
    pub on_zoom_changed: Rc<dyn Fn(f64)>,
    pub on_locked_edit_attempt: Rc<dyn Fn()>,
    pub on_text_focus_request: Rc<dyn Fn(bool)>,
    pub on_smart_select_click: Rc<dyn Fn(f32, f32, bool, bool)>,
    pub compute_free_rect: Rc<dyn Fn(&DrawingArea) -> FreeViewportRect>,
}

pub fn canvas_origin(state: &AppState, view_w: f64, view_h: f64) -> (f64, f64) {
    let ruler_off = if state.show_rulers { RULER_THICKNESS } else { 0.0 };
    let avail_w = (view_w - ruler_off).max(1.0);
    let avail_h = (view_h - ruler_off).max(1.0);
    let cw = state.doc.width as f64 * state.zoom;
    let ch = state.doc.height as f64 * state.zoom;
    let ox = ruler_off + (avail_w - cw) * 0.5 + state.pan_x;
    let oy = ruler_off + (avail_h - ch) * 0.5 + state.pan_y;
    (ox, oy)
}

pub fn view_to_doc(state: &AppState, view_w: f64, view_h: f64, vx: f64, vy: f64) -> (f32, f32) {
    let (ox, oy) = canvas_origin(state, view_w, view_h);
    (((vx - ox) / state.zoom) as f32, ((vy - oy) / state.zoom) as f32)
}

fn hit_shape_handle(
    state: &AppState,
    view_w: f64,
    view_h: f64,
    vx: f64,
    vy: f64,
) -> Option<ShapeHandle> {
    let sh = state.doc.live_shape.as_ref()?;
    if sh.kind == ShapeKind::Polygon {
        return None;
    }
    let (ox, oy) = canvas_origin(state, view_w, view_h);
    let (lx, ty, rx, by) = sh.bounds();
    let z = state.zoom;
    let sx0 = ox + lx as f64 * z;
    let sy0 = oy + ty as f64 * z;
    let sx1 = ox + rx as f64 * z;
    let sy1 = oy + by as f64 * z;
    let mx = (sx0 + sx1) * 0.5;
    let my = (sy0 + sy1) * 0.5;
    let tol = 9.0;
    let pts = [
        (ShapeHandle::TopLeft, sx0, sy0),
        (ShapeHandle::Top, mx, sy0),
        (ShapeHandle::TopRight, sx1, sy0),
        (ShapeHandle::Right, sx1, my),
        (ShapeHandle::BottomRight, sx1, sy1),
        (ShapeHandle::Bottom, mx, sy1),
        (ShapeHandle::BottomLeft, sx0, sy1),
        (ShapeHandle::Left, sx0, my),
    ];
    for (h, hx, hy) in pts {
        if (vx - hx).abs() <= tol && (vy - hy).abs() <= tol {
            return Some(h);
        }
    }
    None
}

fn hit_text_scale_handle(
    state: &AppState,
    view_w: f64,
    view_h: f64,
    vx: f64,
    vy: f64,
) -> bool {
    let Some(ref ov) = state.active_text else {
        return false;
    };
    let (ox, oy) = canvas_origin(state, view_w, view_h);
    let (bw, bh) = state.cached_active_text_size();
    let hx = ox + (ov.x as f64 + bw) * state.zoom;
    let hy = oy + (ov.y as f64 + bh) * state.zoom;
    (vx - hx).abs() <= 10.0 && (vy - hy).abs() <= 10.0
}

fn hit_resize_handle(
    state: &AppState,
    view_w: f64,
    view_h: f64,
    vx: f64,
    vy: f64,
) -> Option<CanvasResizeHandle> {
    let (ox, oy) = canvas_origin(state, view_w, view_h);
    let cw = state.doc.width as f64 * state.zoom;
    let ch = state.doc.height as f64 * state.zoom;
    let hx_r = ox + cw;
    let hy_b = oy + ch;
    let hy_m = oy + ch * 0.5;
    let hx_m = ox + cw * 0.5;
    let tol = 9.0;
    if (vx - hx_r).abs() <= tol && (vy - hy_b).abs() <= tol {
        return Some(CanvasResizeHandle::BottomRight);
    }
    if (vx - hx_r).abs() <= tol && (vy - hy_m).abs() <= tol {
        return Some(CanvasResizeHandle::Right);
    }
    if (vx - hx_m).abs() <= tol && (vy - hy_b).abs() <= tol {
        return Some(CanvasResizeHandle::Bottom);
    }
    None
}

pub fn buffer_to_cairo_surface(buf: &PixelBuffer) -> Option<ImageSurface> {
    pixel_buffer_to_surface(buf)
}

fn is_editing_tool(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Brush
            | Tool::Eraser
            | Tool::BlurBrush
            | Tool::Fill
            | Tool::Gradient
            | Tool::Shape
            | Tool::Text
            | Tool::StepStamp
    )
}

pub fn build_canvas_widget(state: Rc<RefCell<AppState>>, cbs: Rc<CanvasCallbacks>) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_focusable(true);
    area.add_css_class("sadeem-canvas-viewport");

    // Draw callback
    {
        let st_rc = state.clone();
        area.set_draw_func(move |da, cr, w, h| {
            let mut st = st_rc.borrow_mut();
            draw_viewport(cr, &da.color(), &mut st, w as f64, h as f64);
        });
    }

    // Smooth auto-fit & recentering whenever window resizes (maximize/unmaximize) using live floating-chrome free rect!
    {
        let st_rc = state.clone();
        let on_zoom = cbs.on_zoom_changed.clone();
        let free_fn = cbs.compute_free_rect.clone();
        area.connect_resize(move |da, w, h| {
            if w < 100 || h < 100 {
                return;
            }
            let Ok(mut st) = st_rc.try_borrow_mut() else {
                return;
            };
            if !st.user_panned_or_zoomed {
                let free = free_fn(da);
                fit_document_to_free_rect(&mut st, w as f64, h as f64, free);
            } else {
                // Clamp pan so canvas can NEVER fly off-screen on unmaximize
                let max_px = (st.doc.width as f64 * st.zoom * 0.75).max(w as f64 * 0.5);
                let max_py = (st.doc.height as f64 * st.zoom * 0.75).max(h as f64 * 0.5);
                st.pan_x = st.pan_x.clamp(-max_px, max_px);
                st.pan_y = st.pan_y.clamp(-max_py, max_py);
            }
            let z = st.zoom;
            drop(st);
            on_zoom(z);
        });
    }

    // Motion tracking (O(1) lightweight — NEVER triggers layer thumbnail/widget rebuilds!)
    {
        let motion = EventControllerMotion::new();
        let st_rc = state.clone();
        let area_c = area.clone();
        let on_cur = cbs.on_cursor_moved.clone();
        motion.connect_motion(move |_, vx, vy| {
            let Ok(mut st) = st_rc.try_borrow_mut() else {
                return;
            };
            let vw = area_c.width() as f64;
            let vh = area_c.height() as f64;
            let (dx, dy) = view_to_doc(&st, vw, vh, vx, vy);
            let cx = dx.floor() as i32;
            let cy = dy.floor() as i32;
            st.cursor_doc_pos = Some((cx, cy));
            let cursor_name = if st.space_panning || st.is_panning {
                "grab"
            } else if let Some(sh) = hit_shape_handle(&st, vw, vh, vx, vy) {
                match sh {
                    ShapeHandle::TopLeft | ShapeHandle::BottomRight => "nwse-resize",
                    ShapeHandle::TopRight | ShapeHandle::BottomLeft => "nesw-resize",
                    ShapeHandle::Top | ShapeHandle::Bottom => "ns-resize",
                    ShapeHandle::Left | ShapeHandle::Right => "ew-resize",
                }
            } else if hit_text_scale_handle(&st, vw, vh, vx, vy) {
                "nwse-resize"
            } else if let Some(h) = hit_resize_handle(&st, vw, vh, vx, vy) {
                match h {
                    CanvasResizeHandle::Right => "ew-resize",
                    CanvasResizeHandle::Bottom => "ns-resize",
                    CanvasResizeHandle::BottomRight => "nwse-resize",
                }
            } else {
                match st.tool {
                    Tool::Move => "move",
                    Tool::Zoom => "zoom-in",
                    Tool::Text => "text",
                    _ => "crosshair",
                }
            };
            area_c.set_cursor_from_name(Some(cursor_name));
            let need_redraw = st.show_rulers
                || matches!(
                    st.tool,
                    Tool::Brush | Tool::Eraser | Tool::MagicEraser | Tool::BlurBrush
                );
            drop(st);
            if need_redraw {
                area_c.queue_draw();
            }
            on_cur(cx, cy);
        });
        area.add_controller(motion);
    }

    // Scroll zoom/pan (lightweight zoom update — zero layer rebuilds!)
    {
        let scroll = EventControllerScroll::new(EventControllerScrollFlags::BOTH_AXES);
        let st_rc = state.clone();
        let area_c = area.clone();
        let on_zoom = cbs.on_zoom_changed.clone();
        scroll.connect_scroll(move |ctrl, dx, dy| {
            let mods = ctrl.current_event_state();
            let mut st = st_rc.borrow_mut();
            st.user_panned_or_zoomed = true;
            let zoomed = mods.contains(gdk::ModifierType::CONTROL_MASK);
            if zoomed {
                let factor = if dy < 0.0 { 1.16 } else { 1.0 / 1.16 };
                st.zoom = (st.zoom * factor).clamp(0.1, 32.0);
            } else {
                st.pan_x -= dx * 28.0;
                st.pan_y -= dy * 28.0;
            }
            let z = st.zoom;
            drop(st);
            area_c.queue_draw();
            if zoomed {
                on_zoom(z);
            }
            gtk4::glib::Propagation::Stop
        });
        area.add_controller(scroll);
    }

    // Right-click gesture
    {
        let rclick = GestureClick::new();
        rclick.set_button(3);
        let st_rc = state.clone();
        let area_c = area.clone();
        let cbs_c = cbs.clone();
        rclick.connect_pressed(move |_, _n, vx, vy| {
            let mut st = st_rc.borrow_mut();
            let (dx, dy) = view_to_doc(&st, area_c.width() as f64, area_c.height() as f64, vx, vy);
            match st.tool {
                Tool::Eyedropper => {
                    if dx >= 0.0 && dy >= 0.0 && (dx as u32) < st.doc.width && (dy as u32) < st.doc.height {
                        let px = st.ensure_composite().get_pixel(dx as u32, dy as u32);
                        st.color2 = px;
                    }
                }
                Tool::Zoom => {
                    st.user_panned_or_zoomed = true;
                    st.zoom = (st.zoom / 1.35).clamp(0.1, 32.0);
                }
                Tool::Fill => {
                    if st.doc.is_active_layer_locked() {
                        drop(st);
                        (cbs_c.on_locked_edit_attempt)();
                        return;
                    }
                    if dx >= 0.0 && dy >= 0.0 && (dx as u32) < st.doc.width && (dy as u32) < st.doc.height {
                        let c2 = st.color2;
                        let tol = st.fill_tolerance;
                        if st.doc.apply_flood_fill(dx as u32, dy as u32, c2, tol) {
                            st.invalidate();
                        }
                    }
                }
                Tool::Shape if st.shape_kind == ShapeKind::Polygon => {
                    st.doc.commit_live_shape();
                    st.invalidate();
                }
                Tool::SmartSelect => {
                    drop(st);
                    (cbs_c.on_smart_select_click)(dx, dy, false, true);
                    return;
                }
                _ => {}
            }
            drop(st);
            area_c.queue_draw();
            (cbs_c.on_ui_sync)();
        });
        area.add_controller(rclick);
    }

    // Middle-button pan drag
    {
        let mid_drag = GestureDrag::new();
        mid_drag.set_button(2);
        let st_rc = state.clone();
        mid_drag.connect_drag_begin(move |_, sx, sy| {
            let mut st = st_rc.borrow_mut();
            st.is_panning = true;
            st.user_panned_or_zoomed = true;
            st.pan_start = (sx, sy);
            st.pan_origin = (st.pan_x, st.pan_y);
        });
        let st_rc2 = state.clone();
        let area_c2 = area.clone();
        mid_drag.connect_drag_update(move |_, ox, oy| {
            let mut st = st_rc2.borrow_mut();
            if st.is_panning {
                st.pan_x = st.pan_origin.0 + ox;
                st.pan_y = st.pan_origin.1 + oy;
                drop(st);
                area_c2.queue_draw();
            }
        });
        let st_rc3 = state.clone();
        mid_drag.connect_drag_end(move |_, _, _| {
            st_rc3.borrow_mut().is_panning = false;
        });
        area.add_controller(mid_drag);
    }

    // Left-button tool engine
    {
        let drag = GestureDrag::new();
        drag.set_button(1);

        let st_b = state.clone();
        let area_b = area.clone();
        let cbs_b = cbs.clone();
        drag.connect_drag_begin(move |_, sx, sy| {
            let mut st = st_b.borrow_mut();
            let vw = area_b.width() as f64;
            let vh = area_b.height() as f64;

            if st.tool != Tool::Text {
                area_b.grab_focus();
            }

            if st.space_panning {
                st.is_panning = true;
                st.user_panned_or_zoomed = true;
                st.pan_start = (sx, sy);
                st.pan_origin = (st.pan_x, st.pan_y);
                return;
            }

            if let Some(handle) = hit_resize_handle(&st, vw, vh, sx, sy) {
                st.resizing_handle = Some(handle);
                st.resize_preview = Some((st.doc.width, st.doc.height));
                return;
            }

            // Photoshop-style Original Protection Lock Guard (Text creates its own new layer so it never blocks!)
            if is_editing_tool(st.tool) && st.tool != Tool::Text && st.doc.is_active_layer_locked() {
                drop(st);
                (cbs_b.on_locked_edit_attempt)();
                return;
            }

            let (dx, dy) = view_to_doc(&st, vw, vh, sx, sy);
            st.drag_start_doc = Some((dx, dy));
            st.drag_curr_doc = Some((dx, dy));

            if !matches!(st.tool, Tool::Text | Tool::Move) && st.active_text.is_some() {
                st.commit_active_text(crate::i18n::tr(crate::i18n::StrKey::TextLayerPrefix));
            }

            match st.tool {
                Tool::Move => {
                    // 1. Live text overlay under cursor (uses cached size — zero Pango re-shaping!)
                    let (tbw, tbh) = st.cached_active_text_size();
                    let hit_text = st.active_text.as_ref().map_or(false, |ov| {
                        dx >= ov.x - 10.0 && dx <= ov.x + tbw as f32 + 10.0 && dy >= ov.y - 10.0 && dy <= ov.y + tbh as f32 + 10.0
                    });
                    if hit_text {
                        if let Some(ref ov) = st.active_text {
                            st.moving_text_offset = Some((dx - ov.x, dy - ov.y));
                        }
                    } else if st.doc.live_shape.as_ref().map_or(false, |sh| {
                        let (lx, ty, rx, by) = sh.bounds();
                        dx >= lx - 10.0 && dx <= rx + 10.0 && dy >= ty - 10.0 && dy <= by + 10.0
                    }) {
                        // 2. Live uncommitted vector shape
                        st.moving_shape_last = Some((dx, dy));
                    } else if st.doc.floating.is_some() {
                        // 3. Existing floating selection
                        if let Some(ref fl) = st.doc.floating {
                            st.moving_floating_offset = Some((dx - fl.x as f32, dy - fl.y as f32));
                        }
                    } else if st.doc.selection.is_some() {
                        // 4. Lift active selection and move it (respects layer lock!)
                        if st.doc.is_active_layer_locked() {
                            drop(st);
                            (cbs_b.on_locked_edit_attempt)();
                            return;
                        }
                        let trans = st.transparent_selection;
                        let bg = st.color2;
                        if st.doc.lift_selection(trans, bg) {
                            if let Some(ref fl) = st.doc.floating {
                                st.moving_floating_offset = Some((dx - fl.x as f32, dy - fl.y as f32));
                            }
                            st.invalidate();
                            st.invalidate_selection();
                        }
                    } else {
                        // 5. Move active layer pixels & mask smoothly (respects Background Protection Lock!)
                        if st.doc.is_active_layer_locked() {
                            drop(st);
                            (cbs_b.on_locked_edit_attempt)();
                            return;
                        }
                        if let Some(layer) = st.doc.active_layer_ref() {
                            if matches!(layer.kind, sadeem_paint_core::layer::LayerKind::Raster) {
                                let snap_buf = layer.buffer.clone();
                                let snap_mask = layer.mask.clone();
                                st.moving_layer_snapshot = Some((snap_buf, snap_mask, (dx, dy)));
                            }
                        }
                    }
                }
                Tool::SmartSelect => {
                    let shift = st.shift_held;
                    drop(st);
                    (cbs_b.on_smart_select_click)(dx, dy, true, shift);
                    return;
                }
                Tool::MagicEraser => {
                    if st.doc.is_active_layer_locked() {
                        drop(st);
                        (cbs_b.on_locked_edit_attempt)();
                        return;
                    }
                    let rad = (st.brush_size * 0.5).clamp(5.0, 96.0);
                    let w = st.doc.width;
                    let h = st.doc.height;
                    let mask = st
                        .magic_erase_mask
                        .get_or_insert_with(|| SelectionMask::empty(w, h));
                    mask.paint_circle(dx, dy, rad);
                    st.magic_erase_last = Some((dx, dy));
                    st.mark_magic_dirty();
                }
                Tool::Brush | Tool::Eraser | Tool::BlurBrush => {
                    let settings = st.current_brush_settings(false);
                    st.doc.begin_stroke(&settings, dx, dy, 1.0);
                    st.invalidate();
                }
                Tool::Fill => {
                    if dx >= 0.0 && dy >= 0.0 && (dx as u32) < st.doc.width && (dy as u32) < st.doc.height {
                        let c1 = st.color1;
                        let tol = st.fill_tolerance;
                        if st.doc.apply_flood_fill(dx as u32, dy as u32, c1, tol) {
                            st.invalidate();
                        }
                    }
                }
                Tool::Eyedropper => {
                    if dx >= 0.0 && dy >= 0.0 && (dx as u32) < st.doc.width && (dy as u32) < st.doc.height {
                        let c = st.ensure_composite().get_pixel(dx as u32, dy as u32);
                        st.set_active_color(c);
                    }
                }
                Tool::MagicWand => {
                    st.doc.commit_overlays();
                    if dx >= 0.0 && dy >= 0.0 && (dx as u32) < st.doc.width && (dy as u32) < st.doc.height {
                        let tol = st.fill_tolerance;
                        // Sample from composited image so Magic Wand works intuitively even on adjustment layers!
                        let comp = st.ensure_composite().clone();
                        let mask = SelectionMask::from_magic_wand(&comp, dx as u32, dy as u32, tol);
                        st.doc.selection = Some(mask);
                        st.invalidate_selection();
                    }
                }
                Tool::SelectRect => {
                    let inside_floating = st.doc.floating.as_ref().map_or(false, |fl| {
                        dx >= fl.x as f32
                            && dy >= fl.y as f32
                            && dx <= (fl.x + fl.buffer.width as i32) as f32
                            && dy <= (fl.y + fl.buffer.height as i32) as f32
                    });
                    if inside_floating {
                        if let Some(ref fl) = st.doc.floating {
                            st.moving_floating_offset = Some((dx - fl.x as f32, dy - fl.y as f32));
                        }
                    } else if st
                        .doc
                        .selection
                        .as_ref()
                        .map_or(false, |s| dx >= 0.0 && dy >= 0.0 && s.contains(dx as u32, dy as u32))
                    {
                        if st.doc.is_active_layer_locked() {
                            drop(st);
                            (cbs_b.on_locked_edit_attempt)();
                            return;
                        }
                        let trans = st.transparent_selection;
                        let bg = st.color2;
                        if st.doc.lift_selection(trans, bg) {
                            if let Some(ref fl) = st.doc.floating {
                                st.moving_floating_offset = Some((dx - fl.x as f32, dy - fl.y as f32));
                            }
                            st.invalidate();
                            st.invalidate_selection();
                        }
                    } else {
                        st.doc.commit_floating();
                        st.doc.selection = None;
                        st.invalidate();
                        st.invalidate_selection();
                    }
                }
                Tool::SelectLasso => {
                    st.doc.commit_floating();
                    st.doc.selection = None;
                    st.lasso_points.clear();
                    st.lasso_points.push((dx, dy));
                    st.invalidate();
                    st.invalidate_selection();
                }
                Tool::Shape => {
                    if let Some(h) = hit_shape_handle(&st, vw, vh, sx, sy) {
                        st.resizing_shape_handle = Some(h);
                        drop(st);
                        area_b.queue_draw();
                        return;
                    }
                    let inside_shape = st.doc.live_shape.as_ref().map_or(false, |sh| {
                        let (lx, ty, rx, by) = sh.bounds();
                        dx >= lx - 8.0 && dx <= rx + 8.0 && dy >= ty - 8.0 && dy <= by + 8.0
                    });
                    if inside_shape && st.shape_kind != ShapeKind::Polygon {
                        st.moving_shape_last = Some((dx, dy));
                    } else if st.shape_kind == ShapeKind::Polygon {
                        if let Some(ref mut sh) = st.doc.live_shape {
                            if sh.kind == ShapeKind::Polygon {
                                sh.points.push((dx, dy));
                                st.invalidate();
                                drop(st);
                                area_b.queue_draw();
                                (cbs_b.on_ui_sync)();
                                return;
                            }
                        }
                        st.doc.commit_live_shape();
                        st.doc.live_shape = Some(LiveShape {
                            kind: ShapeKind::Polygon,
                            x0: dx,
                            y0: dy,
                            x1: dx,
                            y1: dy,
                            ctrl_x: None,
                            ctrl_y: None,
                            points: vec![(dx, dy)],
                            rotation_deg: 0.0,
                            stroke_width: st.brush_size.max(1.0),
                            outline_style: st.outline_style,
                            fill_style: st.fill_style,
                            outline_color: st.color1,
                            fill_color: st.color2,
                        });
                        st.invalidate();
                    } else {
                        st.doc.commit_live_shape();
                        st.doc.live_shape = Some(LiveShape {
                            kind: st.shape_kind,
                            x0: dx,
                            y0: dy,
                            x1: dx + 1.0,
                            y1: dy + 1.0,
                            ctrl_x: None,
                            ctrl_y: None,
                            points: vec![],
                            rotation_deg: 0.0,
                            stroke_width: st.brush_size.max(1.0),
                            outline_style: st.outline_style,
                            fill_style: st.fill_style,
                            outline_color: st.color1,
                            fill_color: st.color2,
                        });
                        st.invalidate();
                    }
                }
                Tool::Text => {
                    if hit_text_scale_handle(&st, vw, vh, sx, sy) {
                        if let Some(ref ov) = st.active_text {
                            st.scaling_text_start = Some((dy, ov.spec.font_size));
                        }
                        drop(st);
                        area_b.queue_draw();
                        return;
                    }
                    // Check if dragging existing live text to reposition it (cached size — zero Pango re-shaping!)
                    let (tbw, tbh) = st.cached_active_text_size();
                    let hit_existing = st.active_text.as_ref().map_or(false, |ov| {
                        dx >= ov.x - 10.0 && dx <= ov.x + tbw as f32 + 10.0 && dy >= ov.y - 10.0 && dy <= ov.y + tbh as f32 + 10.0
                    });
                    if hit_existing {
                        if let Some(ref ov) = st.active_text {
                            st.moving_text_offset = Some((dx - ov.x, dy - ov.y));
                        }
                    } else {
                        if st.active_text.as_ref().map_or(false, |t| !t.spec.text.trim().is_empty()) {
                            st.commit_active_text(crate::i18n::tr(crate::i18n::StrKey::TextLayerPrefix));
                        }
                        st.text_spec.text.clear();
                        let mut spec = st.text_spec.clone();
                        spec.text.clear();
                        spec.color = st.color1;
                        spec.bg_color = st.color2;
                        st.active_text = Some(ActiveTextOverlay { x: dx, y: dy, spec });
                        drop(st);
                        area_b.queue_draw();
                        (cbs_b.on_ui_sync)();
                        (cbs_b.on_text_focus_request)(true);
                        return;
                    }
                }
                Tool::StepStamp => {
                    let num = st.step_counter;
                    let rad = (st.brush_size * 1.6).clamp(16.0, 48.0);
                    let col = st.color1;
                    st.doc.apply_step_stamp(dx, dy, rad, col, num);
                    st.step_counter = num.saturating_add(1);
                    st.invalidate();
                }
                Tool::Zoom => {
                    st.user_panned_or_zoomed = true;
                    st.zoom = (st.zoom * 1.35).clamp(0.1, 32.0);
                }
                Tool::Crop => {
                    st.crop_rect = None;
                }
                Tool::Gradient => {}
            }
            drop(st);
            area_b.queue_draw();
            (cbs_b.on_ui_sync)();
        });

        let st_u = state.clone();
        let area_u = area.clone();
        let cbs_u = cbs.clone();
        drag.connect_drag_update(move |gesture, ox, oy| {
            let Some((sx, sy)) = gesture.start_point() else {
                return;
            };
            let vx = sx + ox;
            let vy = sy + oy;
            let mut st = st_u.borrow_mut();
            let vw = area_u.width() as f64;
            let vh = area_u.height() as f64;

            if st.is_panning {
                st.pan_x = st.pan_origin.0 + ox;
                st.pan_y = st.pan_origin.1 + oy;
                drop(st);
                area_u.queue_draw();
                return;
            }

            let (dx, dy) = view_to_doc(&st, vw, vh, vx, vy);
            st.drag_curr_doc = Some((dx, dy));
            st.cursor_doc_pos = Some((dx.floor() as i32, dy.floor() as i32));

            if let Some(handle) = st.resizing_handle {
                let nw = match handle {
                    CanvasResizeHandle::Right | CanvasResizeHandle::BottomRight => {
                        (dx.round() as i32).clamp(16, 8192) as u32
                    }
                    CanvasResizeHandle::Bottom => st.doc.width,
                };
                let nh = match handle {
                    CanvasResizeHandle::Bottom | CanvasResizeHandle::BottomRight => {
                        (dy.round() as i32).clamp(16, 8192) as u32
                    }
                    CanvasResizeHandle::Right => st.doc.height,
                };
                st.resize_preview = Some((nw, nh));
                drop(st);
                area_u.queue_draw();
                (cbs_u.on_ui_sync)();
                return;
            }

            match st.tool {
                Tool::Move => {
                    if let Some((ox_t, oy_t)) = st.moving_text_offset {
                        if let Some(ref mut ov) = st.active_text {
                            ov.x = dx - ox_t;
                            ov.y = dy - oy_t;
                        }
                    } else if let Some((lx, ly)) = st.moving_shape_last {
                        let ddx = dx - lx;
                        let ddy = dy - ly;
                        if let Some(ref mut sh) = st.doc.live_shape {
                            sh.translate(ddx, ddy);
                            st.moving_shape_last = Some((dx, dy));
                            st.invalidate();
                        }
                    } else if let Some((off_x, off_y)) = st.moving_floating_offset {
                        if let Some(ref mut fl) = st.doc.floating {
                            fl.x = (dx - off_x).round() as i32;
                            fl.y = (dy - off_y).round() as i32;
                            st.invalidate();
                        }
                    } else if let Some((sb, sm, (sx0, sy0))) = st.moving_layer_snapshot.take() {
                        let shift_x = (dx - sx0).round() as i32;
                        let shift_y = (dy - sy0).round() as i32;
                        st.doc.preview_active_layer_move(&sb, sm.as_ref(), shift_x, shift_y);
                        st.moving_layer_snapshot = Some((sb, sm, (sx0, sy0)));
                        st.invalidate();
                    }
                }
                Tool::MagicEraser => {
                    let rad = (st.brush_size * 0.5).clamp(5.0, 96.0);
                    let prev = st.magic_erase_last.unwrap_or((dx, dy));
                    let w = st.doc.width;
                    let h = st.doc.height;
                    let mask = st
                        .magic_erase_mask
                        .get_or_insert_with(|| SelectionMask::empty(w, h));
                    mask.paint_stroke(prev.0, prev.1, dx, dy, rad);
                    st.magic_erase_last = Some((dx, dy));
                    st.mark_magic_dirty();
                }
                Tool::Brush | Tool::Eraser | Tool::BlurBrush => {
                    let settings = st.current_brush_settings(false);
                    st.doc.continue_stroke(&settings, dx, dy, 1.0);
                    st.invalidate();
                }
                Tool::SelectRect => {
                    if let Some((off_x, off_y)) = st.moving_floating_offset {
                        if let Some(ref mut fl) = st.doc.floating {
                            fl.x = (dx - off_x).round() as i32;
                            fl.y = (dy - off_y).round() as i32;
                            st.invalidate();
                        }
                    }
                }
                Tool::SelectLasso => {
                    st.lasso_points.push((dx, dy));
                }
                Tool::Text => {
                    if let Some((start_y, orig_fs)) = st.scaling_text_start {
                        let new_fs = (orig_fs + (dy - start_y) as f64 * 0.65).clamp(8.0, 260.0);
                        st.text_spec.font_size = new_fs;
                        if let Some(ref mut ov) = st.active_text {
                            ov.spec.font_size = new_fs;
                        }
                    } else if let Some((ox_t, oy_t)) = st.moving_text_offset {
                        if let Some(ref mut ov) = st.active_text {
                            ov.x = dx - ox_t;
                            ov.y = dy - oy_t;
                        }
                    }
                }
                Tool::Shape => {
                    if let Some(handle) = st.resizing_shape_handle {
                        if let Some(ref mut sh) = st.doc.live_shape {
                            let (mut lx, mut ty, mut rx, mut by) = sh.bounds();
                            match handle {
                                ShapeHandle::TopLeft => { lx = dx; ty = dy; }
                                ShapeHandle::Top => { ty = dy; }
                                ShapeHandle::TopRight => { rx = dx; ty = dy; }
                                ShapeHandle::Right => { rx = dx; }
                                ShapeHandle::BottomRight => { rx = dx; by = dy; }
                                ShapeHandle::Bottom => { by = dy; }
                                ShapeHandle::BottomLeft => { lx = dx; by = dy; }
                                ShapeHandle::Left => { lx = dx; }
                            }
                            sh.x0 = lx;
                            sh.y0 = ty;
                            sh.x1 = rx;
                            sh.y1 = by;
                            if sh.kind == ShapeKind::Curve {
                                let mx = (sh.x0 + sh.x1) * 0.5;
                                let my = (sh.y0 + sh.y1) * 0.5;
                                sh.ctrl_x = Some(mx - (sh.y1 - sh.y0) * 0.30);
                                sh.ctrl_y = Some(my + (sh.x1 - sh.x0) * 0.30);
                            }
                            st.invalidate();
                        }
                    } else if let Some((lx, ly)) = st.moving_shape_last {
                        let ddx = dx - lx;
                        let ddy = dy - ly;
                        if let Some(ref mut sh) = st.doc.live_shape {
                            sh.translate(ddx, ddy);
                            st.moving_shape_last = Some((dx, dy));
                            st.invalidate();
                        }
                    } else if st.shape_kind != ShapeKind::Polygon {
                        let shift = st.shift_held;
                        if let Some(ref mut sh) = st.doc.live_shape {
                            let (mut ex, mut ey) = (dx, dy);
                            if shift {
                                let ddx = ex - sh.x0;
                                let ddy = ey - sh.y0;
                                let side = ddx.abs().max(ddy.abs());
                                ex = sh.x0 + side * ddx.signum();
                                ey = sh.y0 + side * ddy.signum();
                            }
                            sh.x1 = ex;
                            sh.y1 = ey;
                            if sh.kind == ShapeKind::Curve {
                                let mx = (sh.x0 + sh.x1) * 0.5;
                                let my = (sh.y0 + sh.y1) * 0.5;
                                let ddx = sh.x1 - sh.x0;
                                let ddy = sh.y1 - sh.y0;
                                sh.ctrl_x = Some(mx - ddy * 0.30);
                                sh.ctrl_y = Some(my + ddx * 0.30);
                            }
                            st.invalidate();
                        }
                    }
                }
                Tool::Crop => {
                    if let Some((x0, y0)) = st.drag_start_doc {
                        let (mut ex, mut ey) = (dx, dy);
                        match st.crop_aspect {
                            CropAspect::Square => {
                                let s = (ex - x0).abs().max((ey - y0).abs());
                                ex = x0 + s * (ex - x0).signum();
                                ey = y0 + s * (ey - y0).signum();
                            }
                            CropAspect::Ratio16x9 => {
                                let w = (ex - x0).abs();
                                ey = y0 + (w * 9.0 / 16.0) * (ey - y0).signum();
                            }
                            CropAspect::Ratio4x3 => {
                                let w = (ex - x0).abs();
                                ey = y0 + (w * 3.0 / 4.0) * (ey - y0).signum();
                            }
                            CropAspect::Free => {}
                        }
                        let lx = (x0.min(ex).floor() as i32).clamp(0, st.doc.width as i32 - 1) as u32;
                        let ty = (y0.min(ey).floor() as i32).clamp(0, st.doc.height as i32 - 1) as u32;
                        let rx = (x0.max(ex).ceil() as i32).clamp(0, st.doc.width as i32 - 1) as u32;
                        let by = (y0.max(ey).ceil() as i32).clamp(0, st.doc.height as i32 - 1) as u32;
                        st.crop_rect = Some((lx, ty, (rx - lx + 1).max(1), (by - ty + 1).max(1)));
                    }
                }
                _ => {}
            }
            let (cx_i, cy_i) = (dx.floor() as i32, dy.floor() as i32);
            drop(st);
            area_u.queue_draw();
            (cbs_u.on_cursor_moved)(cx_i, cy_i);
        });

        let st_e = state.clone();
        let area_e = area.clone();
        let cbs_e = cbs.clone();
        drag.connect_drag_end(move |_, _, _| {
            let mut st = st_e.borrow_mut();
            if st.is_panning {
                st.is_panning = false;
                return;
            }
            if st.resizing_handle.take().is_some() {
                if let Some((nw, nh)) = st.resize_preview.take() {
                    let bg = st.color2;
                    st.doc.resize_canvas(nw, nh, CanvasAnchor::TopLeft, bg);
                    st.invalidate();
                }
                drop(st);
                area_e.queue_draw();
                (cbs_e.on_ui_sync)();
                return;
            }

            match st.tool {
                Tool::Move => {
                    st.moving_text_offset = None;
                    st.moving_shape_last = None;
                    st.moving_floating_offset = None;
                    if let Some((snap_buf, snap_mask, (sx0, sy0))) = st.moving_layer_snapshot.take() {
                        if let Some((ex, ey)) = st.drag_curr_doc {
                            let shift_x = (ex - sx0).round() as i32;
                            let shift_y = (ey - sy0).round() as i32;
                            st.doc.commit_active_layer_move(snap_buf, snap_mask, shift_x, shift_y);
                            st.invalidate();
                        }
                    }
                }
                Tool::MagicEraser => {
                    st.magic_erase_last = None;
                }
                Tool::Brush | Tool::Eraser | Tool::BlurBrush => {
                    st.doc.end_stroke();
                    st.invalidate();
                }
                Tool::SelectRect => {
                    if st.moving_floating_offset.take().is_none() {
                        if let (Some((x0, y0)), Some((x1, y1))) = (st.drag_start_doc, st.drag_curr_doc) {
                            if (x1 - x0).abs() >= 2.0 && (y1 - y0).abs() >= 2.0 {
                                let lx = (x0.min(x1).floor() as i32).clamp(0, st.doc.width as i32 - 1) as u32;
                                let ty = (y0.min(y1).floor() as i32).clamp(0, st.doc.height as i32 - 1) as u32;
                                let rx = (x0.max(x1).ceil() as i32).clamp(0, st.doc.width as i32 - 1) as u32;
                                let by = (y0.max(y1).ceil() as i32).clamp(0, st.doc.height as i32 - 1) as u32;
                                st.doc.selection = Some(SelectionMask::from_rect(
                                    st.doc.width,
                                    st.doc.height,
                                    lx,
                                    ty,
                                    rx,
                                    by,
                                ));
                                st.invalidate_selection();
                            }
                        }
                    }
                }
                Tool::SelectLasso => {
                    if st.lasso_points.len() >= 3 {
                        let pts = st.lasso_points.clone();
                        st.doc.selection = Some(SelectionMask::from_lasso(st.doc.width, st.doc.height, &pts));
                        st.invalidate_selection();
                    }
                    st.lasso_points.clear();
                }
                Tool::Gradient => {
                    if let (Some((x0, y0)), Some((x1, y1))) = (st.drag_start_doc, st.drag_curr_doc) {
                        if (x1 - x0).hypot(y1 - y0) >= 2.0 {
                            let kind = st.gradient_kind;
                            let c1 = st.color1;
                            let c2 = st.color2;
                            st.doc.apply_gradient(kind, x0, y0, x1, y1, c1, c2);
                            st.invalidate();
                        }
                    }
                }
                Tool::Shape => {
                    st.moving_shape_last = None;
                    st.resizing_shape_handle = None;
                }
                Tool::Text => {
                    st.moving_text_offset = None;
                    st.scaling_text_start = None;
                }
                _ => {}
            }
            st.drag_start_doc = None;
            st.drag_curr_doc = None;
            drop(st);
            area_e.queue_draw();
            (cbs_e.on_ui_sync)();
        });

        area.add_controller(drag);
    }

    area
}

fn draw_viewport(cr: &Context, fg_col: &gdk::RGBA, st: &mut AppState, vw: f64, vh: f64) {
    let (ox, oy) = canvas_origin(st, vw, vh);
    let cw = st.doc.width as f64 * st.zoom;
    let ch = st.doc.height as f64 * st.zoom;

    // 1. Subtle drop shadow
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.20);
    cr.rectangle(ox + 3.0, oy + 4.0, cw, ch);
    let _ = cr.fill();

    // 2. Clipped canvas area
    let _ = cr.save();
    cr.rectangle(ox, oy, cw, ch);
    cr.clip();
    draw_checkerboard(cr, ox, oy, cw, ch, 10.0);

    // 3. Cached Composite Cairo Surface (screen-sized proxy while dragging adjustment sliders, full-res otherwise)
    let zoom_f = st.zoom;
    let max_pw = (vw.ceil() as u32).clamp(640, 1920);
    let max_ph = (vh.ceil() as u32).clamp(480, 1200);
    let doc_w = st.doc.width as f64;
    let doc_h = st.doc.height as f64;
    let full_w = st.doc.width;
    if let Some((surface, sw, sh)) = st.ensure_viewport_surface(max_pw, max_ph) {
        let _ = cr.save();
        cr.translate(ox, oy);
        cr.scale(
            zoom_f * (doc_w / sw.max(1) as f64),
            zoom_f * (doc_h / sh.max(1) as f64),
        );
        let _ = cr.set_source_surface(surface, 0.0, 0.0);
        cr.source().set_filter(if zoom_f >= 3.0 && sw == full_w {
            Filter::Nearest
        } else {
            Filter::Good
        });
        let _ = cr.paint();
        let _ = cr.restore();
    }

    // 4. Cached Live Text overlay + crisp interactive anchor frame & caret when empty
    if let Some((ov_x, ov_y, font_size)) = st
        .active_text
        .as_ref()
        .map(|ov| (ov.x as f64, ov.y as f64, ov.spec.font_size))
    {
        let tx = ox + ov_x * zoom_f;
        let ty = oy + ov_y * zoom_f;
        if let Some((tsurf, bw, bh)) = st.ensure_text_preview() {
            let _ = cr.save();
            cr.translate(tx, ty);
            cr.scale(zoom_f, zoom_f);
            let _ = cr.set_source_surface(tsurf, 0.0, 0.0);
            let _ = cr.paint();
            let _ = cr.restore();
            let sw = bw as f64 * zoom_f;
            let sh = bh as f64 * zoom_f;
            draw_accent_dashed_box(cr, tx, ty, sw, sh);
            // Draggable bottom-right font-size handle!
            let hx = tx + sw;
            let hy = ty + sh;
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.96);
            cr.rectangle(hx - 4.5, hy - 4.5, 9.0, 9.0);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(0.48, 0.11, 0.20, 0.98);
            cr.set_line_width(1.4);
            let _ = cr.stroke();
        } else {
            // Visible insertion cursor box even before first character is typed!
            let h = (font_size * 1.35 * zoom_f).max(24.0);
            let w = (130.0 * zoom_f).max(90.0);
            draw_accent_dashed_box(cr, tx, ty, w, h);
            cr.set_source_rgba(0.75, 0.18, 0.32, 0.95);
            cr.set_line_width(2.0);
            cr.move_to(tx + 8.0, ty + 4.0);
            cr.line_to(tx + 8.0, ty + h - 4.0);
            let _ = cr.stroke();
        }
    }

    // 4.5 Cached AI Magic Eraser painted burgundy mask overlay (zero per-frame full-buffer alloc!)
    if let Some(esurf) = st.ensure_magic_surface() {
        let _ = cr.save();
        cr.translate(ox, oy);
        cr.scale(zoom_f, zoom_f);
        let _ = cr.set_source_surface(esurf, 0.0, 0.0);
        let _ = cr.paint();
        let _ = cr.restore();
    }

    // 5. Optional Gridlines
    if st.show_grid {
        let step_doc = if st.zoom >= 6.0 { 1.0 } else { 20.0 };
        let step_px = step_doc * st.zoom;
        if step_px >= 5.0 {
            cr.set_source_rgba(0.5, 0.5, 0.55, 0.28);
            cr.set_line_width(1.0);
            let mut x = step_doc;
            while x < st.doc.width as f64 {
                let vx = (ox + x * st.zoom).round() + 0.5;
                cr.move_to(vx, oy);
                cr.line_to(vx, oy + ch);
                x += step_doc;
            }
            let mut y = step_doc;
            while y < st.doc.height as f64 {
                let vy = (oy + y * st.zoom).round() + 0.5;
                cr.move_to(ox, vy);
                cr.line_to(ox + cw, vy);
                y += step_doc;
            }
            let _ = cr.stroke();
        }
    }
    let _ = cr.restore();

    // 6. Canvas border + 3 draggable resize handles
    cr.set_source_rgba(0.45, 0.45, 0.50, 0.65);
    cr.set_line_width(1.0);
    cr.rectangle(ox - 0.5, oy - 0.5, cw + 1.0, ch + 1.0);
    let _ = cr.stroke();

    for (hx, hy) in [
        (ox + cw, oy + ch * 0.5),
        (ox + cw * 0.5, oy + ch),
        (ox + cw, oy + ch),
    ] {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.96);
        cr.rectangle(hx - 4.0, hy - 4.0, 8.0, 8.0);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(0.32, 0.34, 0.40, 0.95);
        cr.set_line_width(1.2);
        let _ = cr.stroke();
    }

    if let Some((pw, ph)) = st.resize_preview {
        draw_accent_dashed_box(cr, ox, oy, pw as f64 * st.zoom, ph as f64 * st.zoom);
    }

    // 7. TRUE Pixel-Exact Selection Contour (Lasso / Magic Wand / Rectangle!)
    let zoom = st.zoom;
    let contours = st.ensure_selection_contours();
    if !contours.is_empty() {
        cr.set_line_width(1.4);
        // White backing stroke
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
        cr.set_dash(&[], 0.0);
        for &(x0, y0, x1, y1) in contours {
            cr.move_to(ox + x0 as f64 * zoom, oy + y0 as f64 * zoom);
            cr.line_to(ox + x1 as f64 * zoom, oy + y1 as f64 * zoom);
        }
        let _ = cr.stroke();
        // Crisp dark marching dashes on top
        cr.set_source_rgba(0.10, 0.12, 0.16, 0.95);
        cr.set_dash(&[5.0, 4.0], 0.0);
        for &(x0, y0, x1, y1) in contours {
            cr.move_to(ox + x0 as f64 * zoom, oy + y0 as f64 * zoom);
            cr.line_to(ox + x1 as f64 * zoom, oy + y1 as f64 * zoom);
        }
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
    }

    if let Some(ref fl) = st.doc.floating {
        draw_marching_box(
            cr,
            ox + fl.x as f64 * zoom,
            oy + fl.y as f64 * zoom,
            fl.buffer.width as f64 * zoom,
            fl.buffer.height as f64 * zoom,
        );
    }
    if let Some(ref sh) = st.doc.live_shape {
        let (lx, ty, rx, by) = sh.bounds();
        let sx0 = ox + lx as f64 * zoom;
        let sy0 = oy + ty as f64 * zoom;
        let sw = (rx - lx).max(1.0) as f64 * zoom;
        let sh_h = (by - ty).max(1.0) as f64 * zoom;
        draw_marching_box(cr, sx0, sy0, sw, sh_h);
        // 8 crisp Photoshop-style corner & edge resize handles on Live Shapes!
        if sh.kind != ShapeKind::Polygon {
            let sx1 = sx0 + sw;
            let sy1 = sy0 + sh_h;
            let mx = (sx0 + sx1) * 0.5;
            let my = (sy0 + sy1) * 0.5;
            for (hx, hy) in [
                (sx0, sy0), (mx, sy0), (sx1, sy0), (sx1, my),
                (sx1, sy1), (mx, sy1), (sx0, sy1), (sx0, my),
            ] {
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
                cr.rectangle(hx - 4.0, hy - 4.0, 8.0, 8.0);
                let _ = cr.fill_preserve();
                cr.set_source_rgba(0.48, 0.11, 0.20, 0.96);
                cr.set_line_width(1.3);
                let _ = cr.stroke();
            }
        }
    }
    if st.tool == Tool::SelectRect && st.moving_floating_offset.is_none() {
        if let (Some((x0, y0)), Some((x1, y1))) = (st.drag_start_doc, st.drag_curr_doc) {
            let lx = x0.min(x1) as f64;
            let ty = y0.min(y1) as f64;
            let rw = (x1 - x0).abs() as f64;
            let rh = (y1 - y0).abs() as f64;
            draw_marching_box(cr, ox + lx * zoom, oy + ty * zoom, rw * zoom, rh * zoom);
        }
    }
    if st.tool == Tool::SelectLasso && st.lasso_points.len() >= 2 {
        cr.set_line_width(1.6);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.9);
        let p0 = st.lasso_points[0];
        cr.move_to(ox + p0.0 as f64 * zoom, oy + p0.1 as f64 * zoom);
        for &(px, py) in &st.lasso_points[1..] {
            cr.line_to(ox + px as f64 * zoom, oy + py as f64 * zoom);
        }
        let _ = cr.stroke();
        cr.set_source_rgba(0.65, 0.14, 0.27, 0.95);
        cr.set_dash(&[5.0, 4.0], 0.0);
        cr.move_to(ox + p0.0 as f64 * zoom, oy + p0.1 as f64 * zoom);
        for &(px, py) in &st.lasso_points[1..] {
            cr.line_to(ox + px as f64 * zoom, oy + py as f64 * zoom);
        }
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
    }
    if st.tool == Tool::Gradient {
        if let (Some((x0, y0)), Some((x1, y1))) = (st.drag_start_doc, st.drag_curr_doc) {
            cr.set_source_rgba(0.65, 0.14, 0.27, 0.9);
            cr.set_line_width(2.0);
            cr.move_to(ox + x0 as f64 * zoom, oy + y0 as f64 * zoom);
            cr.line_to(ox + x1 as f64 * zoom, oy + y1 as f64 * zoom);
            let _ = cr.stroke();
        }
    }
    if let Some((cx, cy, cw_r, ch_r)) = st.crop_rect {
        let rx = ox + cx as f64 * zoom;
        let ry = oy + cy as f64 * zoom;
        let rw = cw_r as f64 * zoom;
        let rh = ch_r as f64 * zoom;
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.42);
        cr.rectangle(ox, oy, cw, (ry - oy).max(0.0));
        cr.rectangle(ox, ry + rh, cw, (oy + ch - (ry + rh)).max(0.0));
        cr.rectangle(ox, ry, (rx - ox).max(0.0), rh);
        cr.rectangle(rx + rw, ry, (ox + cw - (rx + rw)).max(0.0), rh);
        let _ = cr.fill();
        draw_marching_box(cr, rx, ry, rw, rh);
        // Rule-of-thirds guides inside crop box
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.45);
        cr.set_line_width(1.0);
        for i in [1.0, 2.0] {
            cr.move_to(rx + rw * i / 3.0, ry);
            cr.line_to(rx + rw * i / 3.0, ry + rh);
            cr.move_to(rx, ry + rh * i / 3.0);
            cr.line_to(rx + rw, ry + rh * i / 3.0);
        }
        let _ = cr.stroke();
    }

    // 7.5 MobileSAM click marker points when Smart Select is active
    if st.tool == Tool::SmartSelect && !st.sam_points.is_empty() {
        for &(px, py, fg) in &st.sam_points {
            let vx = ox + px as f64 * zoom;
            let vy = oy + py as f64 * zoom;
            cr.arc(vx, vy, 5.5, 0.0, std::f64::consts::TAU);
            if fg {
                cr.set_source_rgba(0.16, 0.72, 0.38, 0.95);
            } else {
                cr.set_source_rgba(0.84, 0.22, 0.28, 0.95);
            }
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.96);
            cr.set_line_width(1.8);
            let _ = cr.stroke();
        }
    }

    // 7.6 Live Circular Brush Cursor Ring for Brush / Eraser / Magic Eraser / Blur Brush!
    if matches!(
        st.tool,
        Tool::Brush | Tool::Eraser | Tool::MagicEraser | Tool::BlurBrush
    ) {
        if let Some((cx, cy)) = st.cursor_doc_pos {
            let vx = ox + (cx as f64 + 0.5) * zoom;
            let vy = oy + (cy as f64 + 0.5) * zoom;
            let r = (st.brush_size as f64 * 0.5 * zoom).max(2.5);
            cr.set_line_width(1.5);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.85);
            cr.arc(vx, vy, r, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.set_line_width(1.0);
            if st.tool == Tool::MagicEraser {
                cr.set_source_rgba(0.65, 0.14, 0.27, 0.95);
            } else {
                cr.set_source_rgba(0.10, 0.12, 0.16, 0.85);
            }
            cr.arc(vx, vy, r, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
        }
    }

    if st.show_rulers {
        draw_rulers(cr, fg_col, vw, vh, ox, oy, zoom, st.cursor_doc_pos);
    }
}

fn draw_checkerboard(cr: &Context, x: f64, y: f64, w: f64, h: f64, cell: f64) {
    thread_local! {
        static CHECKER_TILE: Option<ImageSurface> = {
            let s = 20i32;
            let surf = ImageSurface::create(Format::Rgb24, s, s).ok()?;
            let c = Context::new(&surf).ok()?;
            c.set_source_rgb(0.92, 0.92, 0.94);
            c.rectangle(0.0, 0.0, s as f64, s as f64);
            let _ = c.fill();
            c.set_source_rgb(0.82, 0.82, 0.85);
            c.rectangle(10.0, 0.0, 10.0, 10.0);
            c.rectangle(0.0, 10.0, 10.0, 10.0);
            let _ = c.fill();
            Some(surf)
        };
    }
    let _ = cell;
    CHECKER_TILE.with(|tile_opt| {
        if let Some(ref tile) = tile_opt {
            let pat = SurfacePattern::create(tile);
            pat.set_extend(Extend::Repeat);
            let mut m = cairo::Matrix::identity();
            m.translate(-x, -y);
            pat.set_matrix(m);
            let _ = cr.set_source(&pat);
            cr.rectangle(x, y, w, h);
            let _ = cr.fill();
        }
    });
}

fn draw_marching_box(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    cr.set_line_width(1.4);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
    cr.set_dash(&[], 0.0);
    cr.rectangle(x, y, w, h);
    let _ = cr.stroke();
    cr.set_source_rgba(0.14, 0.16, 0.20, 0.95);
    cr.set_dash(&[5.0, 4.0], 0.0);
    cr.rectangle(x, y, w, h);
    let _ = cr.stroke();
    cr.set_dash(&[], 0.0);
}

fn draw_accent_dashed_box(cr: &Context, x: f64, y: f64, w: f64, h: f64) {
    cr.set_source_rgba(0.48, 0.11, 0.20, 0.92);
    cr.set_dash(&[6.0, 4.0], 0.0);
    cr.set_line_width(1.5);
    cr.rectangle(x, y, w, h);
    let _ = cr.stroke();
    cr.set_dash(&[], 0.0);
}

fn draw_rulers(
    cr: &Context,
    fg_col: &gdk::RGBA,
    vw: f64,
    vh: f64,
    ox: f64,
    oy: f64,
    zoom: f64,
    cursor: Option<(i32, i32)>,
) {
    let rt = RULER_THICKNESS;
    // Derive ruler surface & tick tones dynamically from CSS widget foreground color (`--sadeem-tx`)
    let fg_r = fg_col.red() as f64;
    let fg_g = fg_col.green() as f64;
    let fg_b = fg_col.blue() as f64;
    let bg_r = 1.0 - fg_r;
    let bg_g = 1.0 - fg_g;
    let bg_b = 1.0 - fg_b;
    cr.set_source_rgba(bg_r, bg_g, bg_b, 0.84);
    cr.rectangle(0.0, 0.0, vw, rt);
    cr.rectangle(0.0, rt, rt, (vh - rt).max(0.0));
    let _ = cr.fill();

    let major: f64 = if zoom >= 4.0 {
        20.0
    } else if zoom >= 1.5 {
        50.0
    } else if zoom >= 0.5 {
        100.0
    } else {
        200.0
    };
    let minor = major / 5.0;

    cr.set_source_rgba(fg_r, fg_g, fg_b, 0.78);
    cr.set_line_width(1.0);
    cr.set_font_size(9.5);

    let start_x = (((rt - ox) / zoom) / minor).floor() * minor;
    let end_x = ((vw - ox) / zoom).ceil();
    let mut gx = start_x;
    while gx <= end_x {
        let vx = ox + gx * zoom;
        if vx >= rt {
            let is_major = (gx / major - (gx / major).round()).abs() < 0.01;
            let tick_h = if is_major { 10.0 } else { 4.5 };
            cr.move_to(vx.round() + 0.5, rt - tick_h);
            cr.line_to(vx.round() + 0.5, rt);
            if is_major {
                cr.move_to(vx + 3.0, 10.0);
                let _ = cr.show_text(&format!("{}", gx.round() as i32));
            }
        }
        gx += minor;
    }

    let start_y = (((rt - oy) / zoom) / minor).floor() * minor;
    let end_y = ((vh - oy) / zoom).ceil();
    let mut gy = start_y;
    while gy <= end_y {
        let vy = oy + gy * zoom;
        if vy >= rt {
            let is_major = (gy / major - (gy / major).round()).abs() < 0.01;
            let tick_w = if is_major { 10.0 } else { 4.5 };
            cr.move_to(rt - tick_w, vy.round() + 0.5);
            cr.line_to(rt, vy.round() + 0.5);
            if is_major {
                let _ = cr.save();
                cr.move_to(10.0, vy + 3.0);
                cr.rotate(-std::f64::consts::FRAC_PI_2);
                let _ = cr.show_text(&format!("{}", gy.round() as i32));
                let _ = cr.restore();
            }
        }
        gy += minor;
    }
    let _ = cr.stroke();

    if let Some((cx, cy)) = cursor {
        cr.set_source_rgba(0.75, 0.22, 0.34, 0.95);
        cr.set_line_width(1.5);
        let vx = ox + cx as f64 * zoom;
        let vy = oy + cy as f64 * zoom;
        if vx >= rt && vx <= vw {
            cr.move_to(vx, 0.0);
            cr.line_to(vx, rt);
        }
        if vy >= rt && vy <= vh {
            cr.move_to(0.0, vy);
            cr.line_to(rt, vy);
        }
        let _ = cr.stroke();
    }
}
