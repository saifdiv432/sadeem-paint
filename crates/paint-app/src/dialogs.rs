//! Calm Libadwaita dialogs for Sadeem Paint v2:
//! - Original Image Protection Lock prompt (Photoshop-style)
//! - Non-Destructive Lighting & Color Adjustment Layer editor
//! - Layer Effects (Drop Shadow / Outer Glow / Outer Stroke) editor
//! - Hybrid Local AI Background Removal (ONNX U2-Net-P / Silueta + Instant Mask)
//! - Resize & Skew + New Canvas

use crate::canvas::buffer_to_cairo_surface;
use crate::i18n::{tr, StrKey};
use crate::state::AppState;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CheckButton, DropDown, DrawingArea, FileDialog, FileFilter, Grid,
    Label, Orientation, PrintOperation, PrintOperationAction, PrintOperationResult, ProgressBar,
    Scale, SpinButton, StringList, Switch,
};
use gtk4::gio;
use libadwaita as adw;
use libadwaita::prelude::*;
use sadeem_paint_core::ai_bg::{
    apply_depth_bokeh_fast, buffer_fingerprint, build_bokeh_mipmaps,
    compute_ai_foreground_mask_for, compute_depth_map, compute_instant_bg_mask,
    compute_lama_inpaint, compute_realesrgan_upscale_with_progress, compute_sam_embeddings,
    compute_sam_point_mask, defringe_foreground_with_mask, download_model, is_model_downloaded,
    is_onnxruntime_available, model_path, resolve_best_bg_model, resolve_installed_model,
    AiBgModel, BokehMipmaps, SamImageEmbeddings,
};
use sadeem_paint_core::buffer::{PixelBuffer, ResizeFilter};
use sadeem_paint_core::color::Rgba;
use sadeem_paint_core::layer::{AdjustmentLayerParams, LayerEffects, LayerKind};
use sadeem_paint_core::selection::SelectionMask;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

/// Safe calm confirmation AlertDialog before deleting a layer (triggered by Delete key OR Trash button).
pub fn show_confirm_delete_layer_dialog(
    win: &adw::ApplicationWindow,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
) {
    let (can_del, layer_name, idx) = {
        let st = state.borrow();
        let i = st.doc.active_layer;
        let name = st
            .doc
            .active_layer_ref()
            .map(|l| l.name.clone())
            .unwrap_or_default();
        (st.doc.layers.len() > 1 || st.doc.editing_mask, name, i)
    };
    if !can_del {
        return;
    }

    let body = format!("{}\n({})", tr(StrKey::ConfirmDeleteLayerBody), layer_name);
    let dlg = adw::AlertDialog::new(Some(tr(StrKey::ConfirmDeleteLayerTitle)), Some(&body));
    dlg.add_response("cancel", tr(StrKey::Cancel));
    dlg.add_response("delete", tr(StrKey::Delete));
    dlg.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dlg.set_default_response(Some("cancel"));
    dlg.set_close_response("cancel");

    dlg.connect_response(None, move |_, resp| {
        if resp == "delete" {
            let mut st = state.borrow_mut();
            if st.doc.editing_mask {
                st.doc.remove_active_mask();
                st.sam_cache = None;
                st.invalidate();
            } else if st.doc.delete_layer(idx) {
                st.sam_cache = None;
                st.invalidate();
            }
            drop(st);
            canvas.queue_draw();
            on_sync();
        }
    });
    dlg.present(Some(win));
}

/// Photoshop-style Original Protection Lock AlertDialog.
pub fn show_original_protected_dialog(
    win: &adw::ApplicationWindow,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
) {
    let dlg = adw::AlertDialog::new(
        Some(tr(StrKey::OriginalProtectedTitle)),
        Some(tr(StrKey::OriginalProtectedBody)),
    );
    dlg.add_response("cancel", tr(StrKey::Cancel));
    dlg.add_response("unlock", tr(StrKey::UnlockOriginal));
    dlg.add_response("new_layer", tr(StrKey::AddNewLayerAbove));
    dlg.set_response_appearance("new_layer", adw::ResponseAppearance::Suggested);
    dlg.set_default_response(Some("new_layer"));
    dlg.set_close_response("cancel");

    dlg.connect_response(None, move |_, resp| match resp {
        "new_layer" => {
            let mut st = state.borrow_mut();
            let n = st.doc.layers.len() + 1;
            st.doc
                .add_layer(format!("{} {n}", tr(StrKey::NewLayerName)), Rgba::TRANSPARENT);
            st.invalidate();
            drop(st);
            canvas.queue_draw();
            on_sync();
        }
        "unlock" => {
            let mut st = state.borrow_mut();
            let idx = st.doc.active_layer;
            st.doc.set_layer_locked(idx, false);
            st.mark_layers_dirty();
            drop(st);
            canvas.queue_draw();
            on_sync();
        }
        _ => {}
    });
    dlg.present(Some(win));
}

/// Non-destructive Lighting & Color Adjustment Layer dialog (superseded by inline Inspector in C4).
#[allow(dead_code)]
pub fn show_adjustment_dialog(
    win: &adw::ApplicationWindow,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
    create_new_layer: bool,
) {
    let initial = {
        let mut st = state.borrow_mut();
        if create_new_layer {
            st.doc.add_adjustment_layer(
                tr(StrKey::LightingAndColor),
                AdjustmentLayerParams::default(),
            );
            st.invalidate();
            AdjustmentLayerParams::default()
        } else if let Some(l) = st.doc.active_layer_ref() {
            match l.kind {
                LayerKind::Adjustment(p) => p,
                _ => {
                    st.doc.add_adjustment_layer(
                        tr(StrKey::LightingAndColor),
                        AdjustmentLayerParams::default(),
                    );
                    st.invalidate();
                    AdjustmentLayerParams::default()
                }
            }
        } else {
            AdjustmentLayerParams::default()
        }
    };
    canvas.queue_draw();
    on_sync();

    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::LightingAndColor))
        .content_width(380)
        .build();
    let content = GtkBox::new(Orientation::Vertical, 8);
    content.set_margin_top(14);
    content.set_margin_bottom(14);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let s_exp = make_slider(-2.0, 2.0, 0.05, initial.exposure as f64);
    let s_br = make_slider(-100.0, 100.0, 1.0, (initial.brightness * 100.0) as f64);
    let s_ct = make_slider(-80.0, 120.0, 1.0, (initial.contrast * 100.0) as f64);
    let s_sa = make_slider(-100.0, 120.0, 1.0, (initial.saturation * 100.0) as f64);
    let s_wm = make_slider(-100.0, 100.0, 1.0, (initial.warmth * 100.0) as f64);
    let s_sh = make_slider(-100.0, 100.0, 1.0, (initial.shadows * 100.0) as f64);
    let s_hi = make_slider(-100.0, 100.0, 1.0, (initial.highlights * 100.0) as f64);
    let s_vg = make_slider(0.0, 100.0, 1.0, (initial.vignette * 100.0) as f64);

    for (key, sc) in [
        (StrKey::Exposure, &s_exp),
        (StrKey::Brightness, &s_br),
        (StrKey::Contrast, &s_ct),
        (StrKey::Saturation, &s_sa),
        (StrKey::Warmth, &s_wm),
        (StrKey::Shadows, &s_sh),
        (StrKey::Highlights, &s_hi),
        (StrKey::Vignette, &s_vg),
    ] {
        let row = GtkBox::new(Orientation::Horizontal, 8);
        let lbl = Label::new(Some(tr(key)));
        lbl.set_xalign(0.0);
        lbl.set_width_chars(12);
        sc.set_hexpand(true);
        row.append(&lbl);
        row.append(sc);
        content.append(&row);
    }

    let apply_live = {
        let st_c = state.clone();
        let cv_c = canvas.clone();
        let e = s_exp.clone();
        let b = s_br.clone();
        let c = s_ct.clone();
        let s = s_sa.clone();
        let w = s_wm.clone();
        let sh = s_sh.clone();
        let hi = s_hi.clone();
        let vg = s_vg.clone();
        Rc::new(move || {
            let params = AdjustmentLayerParams {
                exposure: e.value() as f32,
                brightness: (b.value() / 100.0) as f32,
                contrast: (c.value() / 100.0) as f32,
                saturation: (s.value() / 100.0) as f32,
                warmth: (w.value() / 100.0) as f32,
                shadows: (sh.value() / 100.0) as f32,
                highlights: (hi.value() / 100.0) as f32,
                vignette: (vg.value() / 100.0) as f32,
            };
            let mut st = st_c.borrow_mut();
            st.doc.update_active_adjustment(params);
            st.invalidate();
            drop(st);
            cv_c.queue_draw();
        })
    };

    for sc in [&s_exp, &s_br, &s_ct, &s_sa, &s_wm, &s_sh, &s_hi, &s_vg] {
        let g = gtk4::GestureClick::new();
        let st_p = state.clone();
        g.connect_pressed(move |_, _, _, _| {
            st_p.borrow_mut().doc.begin_history_group();
        });
        let st_r = state.clone();
        let sync_r = on_sync.clone();
        g.connect_released(move |_, _, _, _| {
            st_r.borrow_mut().doc.end_history_group();
            sync_r();
        });
        sc.add_controller(g);

        let f = apply_live.clone();
        sc.connect_value_changed(move |_| f());
    }

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    btn_row.set_margin_top(6);
    let b_ok = Button::with_label(tr(StrKey::Apply));
    b_ok.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_ok);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let st_close = state.clone();
    let sync_close = on_sync.clone();
    dlg.connect_closed(move |_| {
        st_close.borrow_mut().doc.seal_history_coalescing();
        sync_close();
    });

    let d1 = dlg.clone();
    b_ok.connect_clicked(move |_| {
        d1.close();
    });
    dlg.present(Some(win));
}

/// Photoshop-style Layer Effects (fx) dialog (superseded by inline Inspector in C4).
#[allow(dead_code)]
pub fn show_layer_fx_dialog(
    win: &adw::ApplicationWindow,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
) {
    let cur = state
        .borrow()
        .doc
        .active_layer_ref()
        .map(|l| l.effects)
        .unwrap_or_default();

    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::LayerEffects))
        .content_width(360)
        .build();
    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let sw_sh = Switch::builder().active(cur.drop_shadow).valign(Align::Center).build();
    let sp_sh_blur = SpinButton::with_range(0.0, 24.0, 1.0);
    sp_sh_blur.set_value(cur.shadow_blur as f64);

    let sw_gl = Switch::builder().active(cur.outer_glow).valign(Align::Center).build();
    let sp_gl_rad = SpinButton::with_range(1.0, 28.0, 1.0);
    sp_gl_rad.set_value(cur.glow_radius as f64);

    let sw_st = Switch::builder().active(cur.stroke).valign(Align::Center).build();
    let sp_st_w = SpinButton::with_range(1.0, 20.0, 1.0);
    sp_st_w.set_value(cur.stroke_width as f64);

    let grid = Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(12);
    grid.attach(&Label::new(Some(tr(StrKey::DropShadow))), 0, 0, 1, 1);
    grid.attach(&sw_sh, 1, 0, 1, 1);
    grid.attach(&sp_sh_blur, 2, 0, 1, 1);
    grid.attach(&Label::new(Some(tr(StrKey::OuterGlow))), 0, 1, 1, 1);
    grid.attach(&sw_gl, 1, 1, 1, 1);
    grid.attach(&sp_gl_rad, 2, 1, 1, 1);
    grid.attach(&Label::new(Some(tr(StrKey::OuterStroke))), 0, 2, 1, 1);
    grid.attach(&sw_st, 1, 2, 1, 1);
    grid.attach(&sp_st_w, 2, 2, 1, 1);
    content.append(&grid);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    let b_can = Button::with_label(tr(StrKey::Cancel));
    b_can.add_css_class("sadeem-pill-btn");
    let b_ok = Button::with_label(tr(StrKey::Apply));
    b_ok.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_can);
    btn_row.append(&b_ok);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let d1 = dlg.clone();
    b_can.connect_clicked(move |_| {
        d1.close();
    });
    let d2 = dlg.clone();
    b_ok.connect_clicked(move |_| {
        let mut st = state.borrow_mut();
        let stroke_col = st.color1;
        let fx = LayerEffects {
            drop_shadow: sw_sh.is_active(),
            shadow_blur: sp_sh_blur.value().round() as u32,
            outer_glow: sw_gl.is_active(),
            glow_radius: sp_gl_rad.value().round() as u32,
            stroke: sw_st.is_active(),
            stroke_width: sp_st_w.value().round() as u32,
            stroke_color: stroke_col,
            ..cur
        };
        st.doc.update_active_effects(fx);
        st.invalidate();
        drop(st);
        d2.close();
        canvas.queue_draw();
        on_sync();
    });
    dlg.present(Some(win));
}

/// Local Offline AI Background Removal (one-click instant using IS-Net 1024px + Edge Color Decontamination!).
/// Shows the persistent AI Spinner Overlay while processing and applies both defringed foreground + editable Layer Mask!
pub fn show_ai_bg_dialog(
    win: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
    on_busy: Rc<dyn Fn(Option<&str>)>,
) {
    if is_onnxruntime_available() {
        if let Some((model_kind, installed_model)) = resolve_best_bg_model() {
            let src_buf = {
                let mut st = state.borrow_mut();
                if st.ai_busy {
                    return;
                }
                st.ai_busy = true;
                st.doc
                    .active_layer_ref()
                    .map(|l| l.buffer.clone())
                    .unwrap_or_else(|| st.doc.composite())
            };
            on_busy(Some(tr(StrKey::AiProcessing)));
            let (tx, rx) = mpsc::channel::<Result<(PixelBuffer, PixelBuffer), String>>();
            std::thread::spawn(move || {
                let res = compute_ai_foreground_mask_for(&src_buf, model_kind, &installed_model)
                    .map(|mask| {
                        let clean_fg = defringe_foreground_with_mask(&src_buf, &mask);
                        (clean_fg, mask)
                    });
                let _ = tx.send(res);
            });
            let to_c = toast_overlay.clone();
            let busy_c = on_busy.clone();
            glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
                if let Ok(res) = rx.try_recv() {
                    busy_c(None);
                    let mut st = state.borrow_mut();
                    st.ai_busy = false;
                    match res {
                        Ok((clean_fg, mask)) => {
                            st.doc.set_active_layer_bg_removed(clean_fg, mask);
                            st.invalidate();
                            drop(st);
                            to_c.add_toast(adw::Toast::new(tr(StrKey::AiDoneMask)));
                            canvas.queue_draw();
                            on_sync();
                        }
                        Err(err) => {
                            drop(st);
                            to_c.add_toast(adw::Toast::new(&format!(
                                "{}: {err}",
                                tr(StrKey::ErrorTitle)
                            )));
                        }
                    }
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            });
            return;
        }
    }

    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::AiBgTitle))
        .content_width(430)
        .build();
    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let desc = Label::new(Some(tr(StrKey::AiBgDesc)));
    desc.set_wrap(true);
    desc.set_xalign(0.0);
    desc.add_css_class("dim-label");
    content.append(&desc);

    let mode_dd = DropDown::new(
        Some(StringList::new(&[
            tr(StrKey::AiModelPro),
            tr(StrKey::AiInstantMode),
        ])),
        gtk4::Expression::NONE,
    );
    mode_dd.set_selected(if is_onnxruntime_available() { 0 } else { 1 });
    content.append(&mode_dd);

    let progress = ProgressBar::new();
    progress.set_visible(false);
    progress.set_show_text(true);
    content.append(&progress);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    let b_can = Button::with_label(tr(StrKey::Cancel));
    b_can.add_css_class("sadeem-pill-btn");
    let b_run = Button::with_label(tr(StrKey::AiDownloadAndRun));
    b_run.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_can);
    btn_row.append(&b_run);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let d1 = dlg.clone();
    b_can.connect_clicked(move |_| {
        d1.close();
    });

    let d2 = dlg.clone();
    let to_c = toast_overlay.clone();
    b_run.connect_clicked(move |btn| {
        let sel = mode_dd.selected();
        let src_buf = {
            let st = state.borrow();
            st.doc
                .active_layer_ref()
                .map(|l| l.buffer.clone())
                .unwrap_or_else(|| st.doc.composite())
        };

        if sel == 1 {
            let mask = compute_instant_bg_mask(&src_buf, 30);
            let mut st = state.borrow_mut();
            st.doc.set_active_layer_mask(mask);
            st.invalidate();
            drop(st);
            to_c.add_toast(adw::Toast::new(tr(StrKey::AiDoneMask)));
            d2.close();
            canvas.queue_draw();
            on_sync();
            return;
        }

        let model = AiBgModel::Ormbg1024;
        btn.set_sensitive(false);
        mode_dd.set_sensitive(false);
        progress.set_visible(true);
        progress.set_fraction(0.05);
        progress.set_text(Some(if is_model_downloaded(model) {
            tr(StrKey::AiProcessing)
        } else {
            tr(StrKey::AiDownloading)
        }));

        enum BgMsg {
            Progress(f64, String),
            Done(Result<(PixelBuffer, PixelBuffer), String>),
        }
        let (tx, rx) = mpsc::channel::<BgMsg>();
        std::thread::spawn(move || {
            let path = if is_model_downloaded(model) {
                model_path(model)
            } else {
                let tx_p = tx.clone();
                match download_model(model, |dl, tot| {
                    let frac = if tot > 0 {
                        (dl as f64 / tot as f64) * 0.72
                    } else {
                        0.25
                    };
                    let _ = tx_p.send(BgMsg::Progress(
                        frac,
                        format!(
                            "{} ({:.1} MB)",
                            tr(StrKey::AiDownloading),
                            dl as f64 / (1024.0 * 1024.0)
                        ),
                    ));
                }) {
                    Ok(p) => p,
                    Err(e) => {
                        let _ = tx.send(BgMsg::Done(Err(e)));
                        return;
                    }
                }
            };
            let _ = tx.send(BgMsg::Progress(0.82, tr(StrKey::AiProcessing).to_string()));
            let res = compute_ai_foreground_mask_for(&src_buf, model, &path).map(|mask| {
                let clean_fg = defringe_foreground_with_mask(&src_buf, &mask);
                (clean_fg, mask)
            });
            let _ = tx.send(BgMsg::Done(res));
        });

        let prog_c = progress.clone();
        let btn_c = btn.clone();
        let dd_c = mode_dd.clone();
        let st_c = state.clone();
        let cv_c = canvas.clone();
        let sy_c = on_sync.clone();
        let d_c = d2.clone();
        let to_c2 = to_c.clone();

        glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    BgMsg::Progress(frac, txt) => {
                        prog_c.set_fraction(frac.clamp(0.0, 1.0));
                        prog_c.set_text(Some(&txt));
                    }
                    BgMsg::Done(Ok((clean_fg, mask))) => {
                        let mut st = st_c.borrow_mut();
                        st.doc.set_active_layer_bg_removed(clean_fg, mask);
                        st.invalidate();
                        drop(st);
                        to_c2.add_toast(adw::Toast::new(tr(StrKey::AiDoneMask)));
                        d_c.close();
                        cv_c.queue_draw();
                        sy_c();
                        return glib::ControlFlow::Break;
                    }
                    BgMsg::Done(Err(err)) => {
                        prog_c.set_visible(false);
                        btn_c.set_sensitive(true);
                        dd_c.set_sensitive(true);
                        to_c2.add_toast(adw::Toast::new(&format!("{}: {err}", tr(StrKey::ErrorTitle))));
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    });

    dlg.present(Some(win));
}

/// Resize & Skew Dialog.
pub fn show_resize_skew_dialog(
    win: &adw::ApplicationWindow,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
) {
    let (cur_w, cur_h) = {
        let s = state.borrow();
        (s.doc.width, s.doc.height)
    };
    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::ResizeAndSkew))
        .content_width(360)
        .build();
    dlg.add_css_class("sadeem-dialog");
    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let grid = Grid::new();
    grid.set_row_spacing(8);
    grid.set_column_spacing(12);
    let sp_w = SpinButton::with_range(1.0, 8192.0, 1.0);
    sp_w.set_value(cur_w as f64);
    let sp_h = SpinButton::with_range(1.0, 8192.0, 1.0);
    sp_h.set_value(cur_h as f64);
    let chk_ar = CheckButton::with_label(tr(StrKey::KeepAspect));
    chk_ar.set_active(true);
    let sp_sx = SpinButton::with_range(-60.0, 60.0, 1.0);
    let sp_sy = SpinButton::with_range(-60.0, 60.0, 1.0);

    let ar_guard = Rc::new(RefCell::new(false));
    let ratio = cur_w as f64 / cur_h.max(1) as f64;
    {
        let h_c = sp_h.clone();
        let chk_c = chk_ar.clone();
        let g = ar_guard.clone();
        sp_w.connect_value_changed(move |w| {
            if *g.borrow() || !chk_c.is_active() {
                return;
            }
            *g.borrow_mut() = true;
            h_c.set_value((w.value() / ratio).round().max(1.0));
            *g.borrow_mut() = false;
        });
    }
    {
        let w_c = sp_w.clone();
        let chk_c = chk_ar.clone();
        let g = ar_guard.clone();
        sp_h.connect_value_changed(move |h| {
            if *g.borrow() || !chk_c.is_active() {
                return;
            }
            *g.borrow_mut() = true;
            w_c.set_value((h.value() * ratio).round().max(1.0));
            *g.borrow_mut() = false;
        });
    }

    grid.attach(&Label::new(Some(tr(StrKey::WidthPx))), 0, 0, 1, 1);
    grid.attach(&sp_w, 1, 0, 1, 1);
    grid.attach(&Label::new(Some(tr(StrKey::HeightPx))), 0, 1, 1, 1);
    grid.attach(&sp_h, 1, 1, 1, 1);
    grid.attach(&chk_ar, 0, 2, 2, 1);
    grid.attach(&Label::new(Some(tr(StrKey::SkewH))), 0, 3, 1, 1);
    grid.attach(&sp_sx, 1, 3, 1, 1);
    grid.attach(&Label::new(Some(tr(StrKey::SkewV))), 0, 4, 1, 1);
    grid.attach(&sp_sy, 1, 4, 1, 1);
    content.append(&grid);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    let b_can = Button::with_label(tr(StrKey::Cancel));
    b_can.add_css_class("sadeem-pill-btn");
    let b_ok = Button::with_label(tr(StrKey::Apply));
    b_ok.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_can);
    btn_row.append(&b_ok);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let d1 = dlg.clone();
    b_can.connect_clicked(move |_| {
        d1.close();
    });
    let d2 = dlg.clone();
    b_ok.connect_clicked(move |_| {
        let nw = sp_w.value().round() as u32;
        let nh = sp_h.value().round() as u32;
        let sx = sp_sx.value() as f32;
        let sy = sp_sy.value() as f32;
        let mut st = state.borrow_mut();
        if nw != st.doc.width || nh != st.doc.height {
            st.doc.scale_image(nw, nh, ResizeFilter::Bilinear);
        }
        if sx.abs() > 0.1 || sy.abs() > 0.1 {
            st.doc.skew_image(sx, sy);
        }
        st.invalidate();
        drop(st);
        d2.close();
        canvas.queue_draw();
        on_sync();
    });
    dlg.present(Some(win));
}

fn ensure_or_download_model(model: AiBgModel) -> Result<std::path::PathBuf, String> {
    if let Some(p) = resolve_installed_model(model) {
        return Ok(p);
    }
    download_model(model, |_, _| {})
}

/// 2. AI Magic Eraser (LaMa Inpainting) — erases painted `magic_erase_mask` OR active selection cleanly!
pub fn run_ai_magic_erase(
    win: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
    on_busy: Rc<dyn Fn(Option<&str>)>,
) {
    if !is_onnxruntime_available() {
        toast_overlay.add_toast(adw::Toast::new(tr(StrKey::ErrorTitle)));
        return;
    }
    if state.borrow().doc.is_active_layer_locked() {
        show_original_protected_dialog(win, state, canvas, on_sync);
        return;
    }
    let (src_buf, mask_opt) = {
        let mut st = state.borrow_mut();
        if st.ai_busy {
            return;
        }
        let mask = st
            .magic_erase_mask
            .clone()
            .or_else(|| st.doc.selection.clone());
        if mask.as_ref().and_then(|m| m.bounds()).is_none() {
            return;
        }
        st.ai_busy = true;
        let buf = st
            .doc
            .active_layer_ref()
            .map(|l| l.buffer.clone())
            .unwrap_or_else(|| st.doc.composite());
        (buf, mask)
    };
    let Some(mask) = mask_opt else {
        state.borrow_mut().ai_busy = false;
        return;
    };

    on_busy(Some(tr(StrKey::AiProcessing)));
    let (tx, rx) = mpsc::channel::<Result<PixelBuffer, String>>();
    std::thread::spawn(move || {
        let res = ensure_or_download_model(AiBgModel::LamaInpaint)
            .and_then(|p| compute_lama_inpaint(&src_buf, &mask, &p));
        let _ = tx.send(res);
    });

    let to_c = toast_overlay.clone();
    let busy_c = on_busy.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
        if let Ok(res) = rx.try_recv() {
            busy_c(None);
            let mut st = state.borrow_mut();
            st.ai_busy = false;
            match res {
                Ok(restored) => {
                    st.doc.replace_active_layer_buffer(restored);
                    st.magic_erase_mask = None;
                    st.doc.clear_selection();
                    st.sam_cache = None;
                    st.sam_points.clear();
                    st.invalidate();
                    st.invalidate_selection();
                    drop(st);
                    to_c.add_toast(adw::Toast::new(tr(StrKey::AiMagicEraseDone)));
                    canvas.queue_draw();
                    on_sync();
                }
                Err(err) => {
                    drop(st);
                    to_c.add_toast(adw::Toast::new(&format!(
                        "{}: {err}",
                        tr(StrKey::ErrorTitle)
                    )));
                }
            }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

/// 3. AI Super-Resolution Upscale Dialog (Real-ESRGAN-General-x4v3, 2× / 4×).
pub fn show_ai_upscale_dialog(
    win: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
) {
    let (cur_w, cur_h) = {
        let s = state.borrow();
        (s.doc.width, s.doc.height)
    };
    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::AiUpscaleTitle))
        .content_width(400)
        .build();
    dlg.add_css_class("sadeem-dialog");
    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let desc = Label::new(Some(tr(StrKey::AiUpscaleDesc)));
    desc.set_wrap(true);
    desc.set_xalign(0.0);
    desc.add_css_class("dim-label");
    content.append(&desc);

    let factor_dd = DropDown::new(
        Some(StringList::new(&[
            tr(StrKey::AiUpscale2x),
            tr(StrKey::AiUpscale4x),
        ])),
        gtk4::Expression::NONE,
    );
    content.append(&factor_dd);

    let dim_lbl = Label::new(Some(&format!(
        "{cur_w} × {cur_h} px  →  {} × {} px",
        cur_w * 2,
        cur_h * 2
    )));
    dim_lbl.set_xalign(0.0);
    dim_lbl.add_css_class("caption-heading");
    content.append(&dim_lbl);

    {
        let dl = dim_lbl.clone();
        factor_dd.connect_selected_notify(move |dd| {
            let f = if dd.selected() == 1 { 4 } else { 2 };
            dl.set_text(&format!(
                "{cur_w} × {cur_h} px  →  {} × {} px",
                cur_w * f,
                cur_h * f
            ));
        });
    }

    let progress = ProgressBar::new();
    progress.set_visible(false);
    progress.set_show_text(true);
    content.append(&progress);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    let b_can = Button::with_label(tr(StrKey::Cancel));
    b_can.add_css_class("sadeem-pill-btn");
    let b_run = Button::with_label(tr(StrKey::Apply));
    b_run.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_can);
    btn_row.append(&b_run);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let d1 = dlg.clone();
    b_can.connect_clicked(move |_| {
        d1.close();
    });

    let d2 = dlg.clone();
    let to_c = toast_overlay.clone();
    b_run.connect_clicked(move |btn| {
        if !is_onnxruntime_available() {
            to_c.add_toast(adw::Toast::new(&format!(
                "{}: onnxruntime not installed",
                tr(StrKey::ErrorTitle)
            )));
            return;
        }
        let factor = if factor_dd.selected() == 1 { 4 } else { 2 };
        let src_buf = {
            let st = state.borrow();
            st.doc
                .active_layer_ref()
                .map(|l| l.buffer.clone())
                .unwrap_or_else(|| st.doc.composite())
        };
        btn.set_sensitive(false);
        factor_dd.set_sensitive(false);
        progress.set_visible(true);
        progress.set_text(Some(tr(StrKey::AiProcessing)));

        enum UpMsg {
            Tile(u32, u32),
            Done(Result<PixelBuffer, String>),
        }
        let (tx, rx) = mpsc::channel::<UpMsg>();
        std::thread::spawn(move || {
            let tx_p = tx.clone();
            let res = ensure_or_download_model(AiBgModel::RealEsrganX4).and_then(|p| {
                compute_realesrgan_upscale_with_progress(&src_buf, factor, &p, |done, tot| {
                    let _ = tx_p.send(UpMsg::Tile(done, tot));
                })
            });
            let _ = tx.send(UpMsg::Done(res));
        });

        let p_c = progress.clone();
        let b_c = btn.clone();
        let dd_c = factor_dd.clone();
        let st_c = state.clone();
        let cv_c = canvas.clone();
        let sy_c = on_sync.clone();
        let d_c = d2.clone();
        let to_c2 = to_c.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    UpMsg::Tile(done, tot) => {
                        let frac = (done as f64 / tot.max(1) as f64).clamp(0.02, 0.99);
                        p_c.set_fraction(frac);
                        p_c.set_text(Some(&format!(
                            "{} ({}%)",
                            tr(StrKey::AiProcessing),
                            (frac * 100.0).round() as i32
                        )));
                    }
                    UpMsg::Done(Ok(up)) => {
                        let mut st = st_c.borrow_mut();
                        st.doc.apply_ai_upscaled_image(up);
                        st.sam_cache = None;
                        st.user_panned_or_zoomed = false;
                        st.invalidate();
                        st.invalidate_selection();
                        drop(st);
                        to_c2.add_toast(adw::Toast::new(tr(StrKey::AiUpscaleDone)));
                        d_c.close();
                        cv_c.queue_draw();
                        sy_c();
                        return glib::ControlFlow::Break;
                    }
                    UpMsg::Done(Err(err)) => {
                        p_c.set_visible(false);
                        b_c.set_sensitive(true);
                        dd_c.set_sensitive(true);
                        to_c2.add_toast(adw::Toast::new(&format!(
                            "{}: {err}",
                            tr(StrKey::ErrorTitle)
                        )));
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    });

    dlg.present(Some(win));
}

/// 4. AI Portrait Lens Bokeh (Depth-Anything-V2-Small 3D Depth Map + Real-Time Interactive Preview!).
pub fn show_ai_bokeh_dialog(
    win: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
    on_busy: Rc<dyn Fn(Option<&str>)>,
) {
    if !is_onnxruntime_available() {
        toast_overlay.add_toast(adw::Toast::new(tr(StrKey::ErrorTitle)));
        return;
    }
    if state.borrow().doc.is_active_layer_locked() {
        show_original_protected_dialog(win, state, canvas, on_sync);
        return;
    }
    let orig_buf = {
        let mut st = state.borrow_mut();
        if st.ai_busy {
            return;
        }
        st.ai_busy = true;
        st.doc
            .active_layer_ref()
            .map(|l| l.buffer.clone())
            .unwrap_or_else(|| st.doc.composite())
    };
    let src_for_thread = orig_buf.clone();
    on_busy(Some(tr(StrKey::AiComputingDepth)));

    let (tx, rx) = mpsc::channel::<Result<(PixelBuffer, BokehMipmaps), String>>();
    std::thread::spawn(move || {
        let res = ensure_or_download_model(AiBgModel::DepthAnythingV2)
            .and_then(|p| compute_depth_map(&src_for_thread, &p))
            .map(|depth| {
                let mips = build_bokeh_mipmaps(&src_for_thread);
                (depth, mips)
            });
        let _ = tx.send(res);
    });

    let win_c = win.clone();
    let to_c = toast_overlay.clone();
    let busy_c = on_busy.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
        if let Ok(res) = rx.try_recv() {
            busy_c(None);
            state.borrow_mut().ai_busy = false;
            match res {
                Ok((depth_map, mips)) => {
                    present_bokeh_controls(
                        &win_c,
                        &to_c,
                        state.clone(),
                        canvas.clone(),
                        on_sync.clone(),
                        orig_buf.clone(),
                        depth_map,
                        mips,
                    );
                }
                Err(err) => {
                    to_c.add_toast(adw::Toast::new(&format!(
                        "{}: {err}",
                        tr(StrKey::ErrorTitle)
                    )));
                }
            }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

fn present_bokeh_controls(
    win: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
    orig_buf: PixelBuffer,
    depth_map: PixelBuffer,
    mips: BokehMipmaps,
) {
    let orig_rc = Rc::new(orig_buf);
    let depth_rc = Rc::new(depth_map);
    let mips_rc = Rc::new(mips);
    let latest_preview: Rc<RefCell<Option<PixelBuffer>>> = Rc::new(RefCell::new(None));

    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::AiBokehTitle))
        .content_width(390)
        .build();
    dlg.add_css_class("sadeem-dialog");
    let content = GtkBox::new(Orientation::Vertical, 10);
    content.set_margin_top(14);
    content.set_margin_bottom(14);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let desc = Label::new(Some(tr(StrKey::AiBokehDesc)));
    desc.set_wrap(true);
    desc.set_xalign(0.0);
    desc.add_css_class("dim-label");
    content.append(&desc);

    let s_focus = make_slider(0.0, 100.0, 1.0, 82.0);
    let s_range = make_slider(5.0, 60.0, 1.0, 24.0);
    let s_blur = make_slider(0.0, 100.0, 2.0, 60.0);

    for (key, sc) in [
        (StrKey::AiFocusDepth, &s_focus),
        (StrKey::AiFocusRange, &s_range),
        (StrKey::AiBlurIntensity, &s_blur),
    ] {
        let row = GtkBox::new(Orientation::Horizontal, 8);
        let lbl = Label::new(Some(tr(key)));
        lbl.set_xalign(0.0);
        lbl.set_width_chars(13);
        sc.set_hexpand(true);
        row.append(&lbl);
        row.append(sc);
        content.append(&row);
    }

    let update_preview = {
        let st_c = state.clone();
        let cv_c = canvas.clone();
        let o_c = orig_rc.clone();
        let d_c = depth_rc.clone();
        let m_c = mips_rc.clone();
        let lp_c = latest_preview.clone();
        let sf = s_focus.clone();
        let sr = s_range.clone();
        let sb = s_blur.clone();
        Rc::new(move || {
            let preview = apply_depth_bokeh_fast(
                &o_c,
                &m_c,
                &d_c,
                (sf.value() / 100.0) as f32,
                (sr.value() / 100.0) as f32,
                (sb.value() / 100.0) as f32,
            );
            {
                let mut st = st_c.borrow_mut();
                let active = st.doc.active_layer;
                if let Some(layer) = st.doc.layers.get_mut(active) {
                    layer.buffer = preview.clone();
                }
                st.invalidate();
            }
            *lp_c.borrow_mut() = Some(preview);
            cv_c.queue_draw();
        })
    };

    // Initial live preview immediately on open!
    update_preview();
    for sc in [&s_focus, &s_range, &s_blur] {
        let f = update_preview.clone();
        sc.connect_value_changed(move |_| f());
    }

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    btn_row.set_margin_top(6);
    let b_can = Button::with_label(tr(StrKey::Cancel));
    b_can.add_css_class("sadeem-pill-btn");
    let b_ok = Button::with_label(tr(StrKey::Apply));
    b_ok.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_can);
    btn_row.append(&b_ok);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let committed = Rc::new(RefCell::new(false));
    {
        let st_r = state.clone();
        let cv_r = canvas.clone();
        let o_r = orig_rc.clone();
        let com_r = committed.clone();
        dlg.connect_closed(move |_| {
            if !*com_r.borrow() {
                let mut st = st_r.borrow_mut();
                let active = st.doc.active_layer;
                if let Some(layer) = st.doc.layers.get_mut(active) {
                    layer.buffer = (*o_r).clone();
                }
                st.invalidate();
                drop(st);
                cv_r.queue_draw();
            }
        });
    }

    let d1 = dlg.clone();
    b_can.connect_clicked(move |_| {
        d1.close();
    });

    let d2 = dlg.clone();
    let to_c = toast_overlay.clone();
    b_ok.connect_clicked(move |_| {
        if let Some(final_buf) = latest_preview.borrow().clone() {
            *committed.borrow_mut() = true;
            let mut st = state.borrow_mut();
            let active = st.doc.active_layer;
            // Restore original first so Undo records pre-bokeh state cleanly!
            if let Some(layer) = st.doc.layers.get_mut(active) {
                layer.buffer = (*orig_rc).clone();
            }
            st.doc.replace_active_layer_buffer(final_buf);
            st.invalidate();
            drop(st);
            to_c.add_toast(adw::Toast::new(tr(StrKey::AiBokehDone)));
            canvas.queue_draw();
            on_sync();
        }
        d2.close();
    });

    dlg.present(Some(win));
}

/// 5. AI Smart Object Click-to-Select (MobileSAM with cached image embeddings + persistent spinner overlay!).
pub fn run_ai_smart_select_click(
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
    on_busy: Rc<dyn Fn(Option<&str>)>,
    px: f32,
    py: f32,
    is_foreground: bool,
    append_point: bool,
) {
    if !is_onnxruntime_available() {
        toast_overlay.add_toast(adw::Toast::new(tr(StrKey::ErrorTitle)));
        return;
    }

    let (comp, cached_emb, points, doc_w, doc_h, fp) = {
        let mut st = state.borrow_mut();
        if st.ai_busy {
            return;
        }
        if px < 0.0 || py < 0.0 || px >= st.doc.width as f32 || py >= st.doc.height as f32 {
            return;
        }
        st.ai_busy = true;
        if !append_point && is_foreground {
            st.sam_points.clear();
        }
        st.sam_points.push((px, py, is_foreground));
        let pts = st.sam_points.clone();
        let w = st.doc.width;
        let h = st.doc.height;
        let comp = st.ensure_composite().clone();
        let fp = buffer_fingerprint(&comp);
        let cached = st.sam_cache.as_ref().and_then(|(cw, ch, cfp, emb)| {
            if *cw == w && *ch == h && *cfp == fp {
                Some(emb.clone())
            } else {
                None
            }
        });
        (comp, cached, pts, w, h, fp)
    };

    if cached_emb.is_none() {
        on_busy(Some(tr(StrKey::AiEncodingImage)));
    }
    canvas.queue_draw();

    let (tx, rx) = mpsc::channel::<Result<(SamImageEmbeddings, SelectionMask), String>>();
    std::thread::spawn(move || {
        let res = (|| -> Result<(SamImageEmbeddings, SelectionMask), String> {
            let emb = match cached_emb {
                Some(e) => e,
                None => {
                    let enc = ensure_or_download_model(AiBgModel::MobileSamEncoder)?;
                    compute_sam_embeddings(&comp, &enc)?
                }
            };
            let dec = ensure_or_download_model(AiBgModel::MobileSamDecoder)?;
            let sel = compute_sam_point_mask(&emb, &points, &dec)?;
            Ok((emb, sel))
        })();
        let _ = tx.send(res);
    });

    let to_c = toast_overlay.clone();
    let busy_c = on_busy.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(40), move || {
        if let Ok(res) = rx.try_recv() {
            busy_c(None);
            let mut st = state.borrow_mut();
            st.ai_busy = false;
            match res {
                Ok((emb, sel)) => {
                    st.sam_cache = Some((doc_w, doc_h, fp, emb));
                    st.doc.selection = Some(sel);
                    st.invalidate_selection();
                    drop(st);
                    to_c.add_toast(adw::Toast::new(tr(StrKey::AiSmartSelectDone)));
                    canvas.queue_draw();
                    on_sync();
                }
                Err(err) => {
                    drop(st);
                    to_c.add_toast(adw::Toast::new(&format!(
                        "{}: {err}",
                        tr(StrKey::ErrorTitle)
                    )));
                }
            }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

/// Photoshop/Photopea-style Pro Export Dialog (superseded by Export Popover Card in C5).
#[allow(dead_code)]
pub fn show_export_dialog(
    win: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
    on_sync: Rc<dyn Fn()>,
) {
    let (comp_orig, orig_w, orig_h, base_stem) = {
        let mut st = state.borrow_mut();
        st.commit_active_text(tr(StrKey::TextLayerPrefix));
        st.doc.commit_overlays();
        let comp = st.doc.composite();
        let stem = st
            .doc
            .file_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("sadeem-artwork")
            .to_string();
        (comp, st.doc.width, st.doc.height, stem)
    };
    let comp_rc = Rc::new(comp_orig);

    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::ExportImage))
        .content_width(430)
        .build();
    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let formats: &[(&str, &str)] = &[
        ("PNG — Lossless + Alpha (.png)", "png"),
        ("JPEG — Photo (.jpg)", "jpg"),
        ("WebP — Modern Web (.webp)", "webp"),
        (tr(StrKey::PdfDocument), "pdf"),
        ("TIFF — Print Lossless (.tiff)", "tiff"),
        (tr(StrKey::SvgDocument), "svg"),
        ("BMP — Uncompressed (.bmp)", "bmp"),
        ("GIF (.gif)", "gif"),
        ("ICO — Icon (.ico)", "ico"),
        (tr(StrKey::EditableProjectOra), "ora"),
    ];
    let fmt_labels: Vec<&str> = formats.iter().map(|&(l, _)| l).collect();
    let fmt_exts: Rc<Vec<&'static str>> =
        Rc::new(formats.iter().map(|&(_, e)| e).collect());

    let grid = Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(12);

    let fmt_dd = DropDown::new(Some(StringList::new(&fmt_labels)), gtk4::Expression::NONE);
    fmt_dd.set_hexpand(true);

    let lbl_q = Label::new(Some(tr(StrKey::ExportQuality)));
    lbl_q.set_xalign(0.0);
    let scale_q = make_slider(10.0, 100.0, 1.0, 92.0);
    scale_q.set_hexpand(true);
    lbl_q.set_visible(false);
    scale_q.set_visible(false);

    let scale_dd = DropDown::new(
        Some(StringList::new(&["100%", "50%", "75%", "150%", "200%"])),
        gtk4::Expression::NONE,
    );
    let sp_w = SpinButton::with_range(1.0, 16384.0, 1.0);
    sp_w.set_value(orig_w as f64);
    let sp_h = SpinButton::with_range(1.0, 16384.0, 1.0);
    sp_h.set_value(orig_h as f64);
    let chk_ar = CheckButton::with_label(tr(StrKey::KeepAspect));
    chk_ar.set_active(true);

    let lbl_est = Label::new(Some(""));
    lbl_est.set_xalign(0.0);
    lbl_est.add_css_class("dim-label");

    let lbl_fmt = Label::new(Some(tr(StrKey::ExportFormat)));
    lbl_fmt.set_xalign(0.0);
    let lbl_sc = Label::new(Some(tr(StrKey::ExportScale)));
    lbl_sc.set_xalign(0.0);
    let lbl_w = Label::new(Some(tr(StrKey::WidthPx)));
    lbl_w.set_xalign(0.0);
    let lbl_h = Label::new(Some(tr(StrKey::HeightPx)));
    lbl_h.set_xalign(0.0);

    grid.attach(&lbl_fmt, 0, 0, 1, 1);
    grid.attach(&fmt_dd, 1, 0, 1, 1);
    grid.attach(&lbl_q, 0, 1, 1, 1);
    grid.attach(&scale_q, 1, 1, 1, 1);
    grid.attach(&lbl_sc, 0, 2, 1, 1);
    grid.attach(&scale_dd, 1, 2, 1, 1);
    grid.attach(&lbl_w, 0, 3, 1, 1);
    grid.attach(&sp_w, 1, 3, 1, 1);
    grid.attach(&lbl_h, 0, 4, 1, 1);
    grid.attach(&sp_h, 1, 4, 1, 1);
    grid.attach(&chk_ar, 0, 5, 2, 1);
    content.append(&grid);
    content.append(&lbl_est);

    let ar_guard = Rc::new(RefCell::new(false));
    let ratio = orig_w as f64 / orig_h.max(1) as f64;

    let refresh_est = {
        let f_dd = fmt_dd.clone();
        let exts = fmt_exts.clone();
        let sq = scale_q.clone();
        let lq = lbl_q.clone();
        let sw = sp_w.clone();
        let sh = sp_h.clone();
        let le = lbl_est.clone();
        let comp = comp_rc.clone();
        Rc::new(move || {
            let ext = exts.get(f_dd.selected() as usize).copied().unwrap_or("png");
            let show_q = ext == "jpg" || ext == "pdf";
            lq.set_visible(show_q);
            sq.set_visible(show_q);
            if ext == "ora" {
                le.set_text(tr(StrKey::EditableProjectOra));
                return;
            }
            let tw = sw.value().round() as u32;
            let th = sh.value().round() as u32;
            let sample = if tw == comp.width && th == comp.height {
                (*comp).clone()
            } else {
                comp.scale(tw.max(1), th.max(1), ResizeFilter::Bilinear)
            };
            if let Ok(bytes) = sample.encode_format(ext, sq.value().round() as u8) {
                let kb = bytes.len() as f64 / 1024.0;
                let sz_str = if kb >= 1024.0 {
                    format!("{:.2} MB", kb / 1024.0)
                } else {
                    format!("{:.1} KB", kb)
                };
                le.set_text(&format!(
                    "{}: {sz_str}  ({tw} × {th})",
                    tr(StrKey::EstimatedSize)
                ));
            }
        })
    };
    refresh_est();

    {
        let r = refresh_est.clone();
        fmt_dd.connect_selected_notify(move |_| r());
    }
    {
        let r = refresh_est.clone();
        scale_q.connect_value_changed(move |_| r());
    }
    {
        let sw = sp_w.clone();
        let sh = sp_h.clone();
        let g = ar_guard.clone();
        let r = refresh_est.clone();
        scale_dd.connect_selected_notify(move |dd| {
            let mult = match dd.selected() {
                1 => 0.5,
                2 => 0.75,
                3 => 1.5,
                4 => 2.0,
                _ => 1.0,
            };
            *g.borrow_mut() = true;
            sw.set_value((orig_w as f64 * mult).round().max(1.0));
            sh.set_value((orig_h as f64 * mult).round().max(1.0));
            *g.borrow_mut() = false;
            r();
        });
    }
    {
        let sh = sp_h.clone();
        let chk = chk_ar.clone();
        let g = ar_guard.clone();
        let r = refresh_est.clone();
        sp_w.connect_value_changed(move |w| {
            if *g.borrow() {
                return;
            }
            if chk.is_active() {
                *g.borrow_mut() = true;
                sh.set_value((w.value() / ratio).round().max(1.0));
                *g.borrow_mut() = false;
            }
            r();
        });
    }
    {
        let sw = sp_w.clone();
        let chk = chk_ar.clone();
        let g = ar_guard.clone();
        let r = refresh_est.clone();
        sp_h.connect_value_changed(move |h| {
            if *g.borrow() {
                return;
            }
            if chk.is_active() {
                *g.borrow_mut() = true;
                sw.set_value((h.value() * ratio).round().max(1.0));
                *g.borrow_mut() = false;
            }
            r();
        });
    }

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    let b_can = Button::with_label(tr(StrKey::Cancel));
    b_can.add_css_class("sadeem-pill-btn");
    let b_exp = Button::with_label(tr(StrKey::Export));
    b_exp.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_can);
    btn_row.append(&b_exp);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let d1 = dlg.clone();
    b_can.connect_clicked(move |_| {
        d1.close();
    });

    let d2 = dlg.clone();
    let win_c = win.clone();
    let to_c = toast_overlay.clone();
    let exts_c = fmt_exts.clone();
    b_exp.connect_clicked(move |_| {
        let ext = exts_c
            .get(fmt_dd.selected() as usize)
            .copied()
            .unwrap_or("png")
            .to_string();
        let q = scale_q.value().round() as u8;
        let tw = sp_w.value().round() as u32;
        let th = sp_h.value().round() as u32;
        d2.close();

        let fd = FileDialog::builder()
            .title(tr(StrKey::ExportImage))
            .initial_name(&format!("{base_stem}.{ext}"))
            .build();
        let filters = gio::ListStore::new::<FileFilter>();
        let f = FileFilter::new();
        f.set_name(Some(&format!("*.{ext}")));
        f.add_pattern(&format!("*.{ext}"));
        filters.append(&f);
        fd.set_filters(Some(&filters));

        let st_s = state.clone();
        let comp_s = comp_rc.clone();
        let to_s = to_c.clone();
        let sy_s = on_sync.clone();
        fd.save(Some(&win_c), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(mut path) = file.path() {
                    if path.extension().is_none() {
                        path.set_extension(&ext);
                    }
                    let save_res = if ext == "ora" {
                        st_s.borrow_mut().doc.save_file(&path)
                    } else {
                        let buf = if tw == comp_s.width && th == comp_s.height {
                            (*comp_s).clone()
                        } else {
                            comp_s.scale(tw.max(1), th.max(1), ResizeFilter::Bilinear)
                        };
                        buf.encode_format(&ext, q)
                            .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()))
                    };
                    match save_res {
                        Ok(()) => {
                            to_s.add_toast(adw::Toast::new(tr(StrKey::SavedOk)));
                            sy_s();
                        }
                        Err(e) => {
                            to_s.add_toast(adw::Toast::new(&format!(
                                "{}: {e}",
                                tr(StrKey::ErrorTitle)
                            )));
                        }
                    }
                }
            }
        });
    });

    dlg.present(Some(win));
}

/// Photoshop-style Transform Active Layer (`Ctrl+T`): Scale X/Y (%), Rotation (°), Flip H/V on ONLY the active layer!
pub fn show_transform_layer_dialog(
    win: &adw::ApplicationWindow,
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    on_sync: Rc<dyn Fn()>,
) {
    if state.borrow().doc.is_active_layer_locked() {
        show_original_protected_dialog(win, state, canvas, on_sync);
        return;
    }
    let dlg = adw::Dialog::builder()
        .title(tr(StrKey::TransformLayer))
        .content_width(360)
        .build();
    dlg.add_css_class("sadeem-dialog");
    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let grid = Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(12);

    let sp_sx = SpinButton::with_range(10.0, 400.0, 5.0);
    sp_sx.set_value(100.0);
    let sp_sy = SpinButton::with_range(10.0, 400.0, 5.0);
    sp_sy.set_value(100.0);
    let chk_link = CheckButton::with_label(tr(StrKey::KeepAspect));
    chk_link.set_active(true);
    let sp_rot = SpinButton::with_range(-180.0, 180.0, 1.0);
    sp_rot.set_value(0.0);
    let chk_fh = CheckButton::with_label(tr(StrKey::FlipH));
    let chk_fv = CheckButton::with_label(tr(StrKey::FlipV));

    let guard = Rc::new(RefCell::new(false));
    {
        let sy = sp_sy.clone();
        let cl = chk_link.clone();
        let g = guard.clone();
        sp_sx.connect_value_changed(move |x| {
            if *g.borrow() || !cl.is_active() {
                return;
            }
            *g.borrow_mut() = true;
            sy.set_value(x.value());
            *g.borrow_mut() = false;
        });
    }
    {
        let sx = sp_sx.clone();
        let cl = chk_link.clone();
        let g = guard.clone();
        sp_sy.connect_value_changed(move |y| {
            if *g.borrow() || !cl.is_active() {
                return;
            }
            *g.borrow_mut() = true;
            sx.set_value(y.value());
            *g.borrow_mut() = false;
        });
    }

    grid.attach(&Label::new(Some(&format!("{} X", tr(StrKey::ScalePercent)))), 0, 0, 1, 1);
    grid.attach(&sp_sx, 1, 0, 1, 1);
    grid.attach(&Label::new(Some(&format!("{} Y", tr(StrKey::ScalePercent)))), 0, 1, 1, 1);
    grid.attach(&sp_sy, 1, 1, 1, 1);
    grid.attach(&chk_link, 0, 2, 2, 1);
    grid.attach(&Label::new(Some(tr(StrKey::RotationDeg))), 0, 3, 1, 1);
    grid.attach(&sp_rot, 1, 3, 1, 1);
    grid.attach(&chk_fh, 0, 4, 1, 1);
    grid.attach(&chk_fv, 1, 4, 1, 1);
    content.append(&grid);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(Align::End);
    let b_can = Button::with_label(tr(StrKey::Cancel));
    b_can.add_css_class("sadeem-pill-btn");
    let b_ok = Button::with_label(tr(StrKey::Apply));
    b_ok.add_css_class("sadeem-primary-btn");
    btn_row.append(&b_can);
    btn_row.append(&b_ok);
    content.append(&btn_row);

    let tb_view = adw::ToolbarView::new();
    tb_view.add_top_bar(&adw::HeaderBar::new());
    tb_view.set_content(Some(&content));
    dlg.set_child(Some(&tb_view));

    let d1 = dlg.clone();
    b_can.connect_clicked(move |_| {
        d1.close();
    });
    let d2 = dlg.clone();
    b_ok.connect_clicked(move |_| {
        let mut st = state.borrow_mut();
        st.doc.transform_active_layer(
            sp_sx.value() as f32,
            sp_sy.value() as f32,
            sp_rot.value() as f32,
            chk_fh.is_active(),
            chk_fv.is_active(),
        );
        st.invalidate();
        drop(st);
        d2.close();
        canvas.queue_draw();
        on_sync();
    });
    dlg.present(Some(win));
}

/// Native Full Print Dialog (`Ctrl+P`) using `gtk4::PrintOperation`:
/// Full CUPS printer list, Print to PDF, Copies, Paper Size (A4/A3/Letter/4×6), Orientation, Margins,
/// Print Preview + a custom localized "Image Layout" tab (Fit / Fill / Original / Custom Scale % / Center)!
pub fn show_print_dialog(
    win: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    state: Rc<RefCell<AppState>>,
) {
    let comp_buf = {
        let mut st = state.borrow_mut();
        st.commit_active_text(tr(StrKey::TextLayerPrefix));
        st.doc.commit_overlays();
        st.doc.composite()
    };
    let buf_rc = Rc::new(comp_buf);

    let op = PrintOperation::new();
    op.set_n_pages(1);
    op.set_job_name(tr(StrKey::AppTitle));
    op.set_use_full_page(false);
    op.set_custom_tab_label(Some(tr(StrKey::PrintLayoutTab)));

    let scale_mode: Rc<RefCell<u32>> = Rc::new(RefCell::new(0)); // 0=Fit, 1=Fill, 2=Original, 3=Custom%
    let custom_pct: Rc<RefCell<f64>> = Rc::new(RefCell::new(100.0));
    let center_page: Rc<RefCell<bool>> = Rc::new(RefCell::new(true));

    {
        let sm = scale_mode.clone();
        let cp = custom_pct.clone();
        let ct = center_page.clone();
        op.connect_create_custom_widget(move |_| {
            let bx = GtkBox::new(Orientation::Vertical, 12);
            bx.set_margin_top(16);
            bx.set_margin_bottom(16);
            bx.set_margin_start(18);
            bx.set_margin_end(18);

            let grid = Grid::new();
            grid.set_row_spacing(10);
            grid.set_column_spacing(12);

            let dd = DropDown::new(
                Some(StringList::new(&[
                    tr(StrKey::PrintFitPage),
                    tr(StrKey::PrintFillPage),
                    tr(StrKey::PrintOriginalSize),
                    tr(StrKey::ScalePercent),
                ])),
                gtk4::Expression::NONE,
            );
            dd.set_selected(*sm.borrow());
            dd.set_hexpand(true);

            let sp_pct = SpinButton::with_range(10.0, 400.0, 5.0);
            sp_pct.set_value(*cp.borrow());
            sp_pct.set_sensitive(*sm.borrow() == 3);

            let chk_center = CheckButton::with_label(tr(StrKey::PrintCenterPage));
            chk_center.set_active(*ct.borrow());

            {
                let sm_c = sm.clone();
                let sp_c = sp_pct.clone();
                dd.connect_selected_notify(move |d| {
                    let sel = d.selected();
                    *sm_c.borrow_mut() = sel;
                    sp_c.set_sensitive(sel == 3);
                });
            }
            {
                let cp_c = cp.clone();
                sp_pct.connect_value_changed(move |s| {
                    *cp_c.borrow_mut() = s.value();
                });
            }
            {
                let ct_c = ct.clone();
                chk_center.connect_toggled(move |c| {
                    *ct_c.borrow_mut() = c.is_active();
                });
            }

            let l_mode = Label::new(Some(tr(StrKey::PrintScaleMode)));
            l_mode.set_xalign(0.0);
            let l_pct = Label::new(Some(tr(StrKey::ScalePercent)));
            l_pct.set_xalign(0.0);

            grid.attach(&l_mode, 0, 0, 1, 1);
            grid.attach(&dd, 1, 0, 1, 1);
            grid.attach(&l_pct, 0, 1, 1, 1);
            grid.attach(&sp_pct, 1, 1, 1, 1);
            grid.attach(&chk_center, 0, 2, 2, 1);
            bx.append(&grid);
            Some(bx.upcast())
        });
    }

    {
        let buf_d = buf_rc.clone();
        let sm_d = scale_mode.clone();
        let cp_d = custom_pct.clone();
        let ct_d = center_page.clone();
        op.connect_draw_page(move |_, ctx, _page_nr| {
            let cr = ctx.cairo_context();
            let pw = ctx.width();
            let ph = ctx.height();
            let iw = buf_d.width.max(1) as f64;
            let ih = buf_d.height.max(1) as f64;
            let dpi_x = ctx.dpi_x().max(72.0);

            let scale = match *sm_d.borrow() {
                1 => (pw / iw).max(ph / ih), // Fill page
                2 => dpi_x / 96.0,           // Original physical size (96px = 1 inch)
                3 => (pw / iw).min(ph / ih) * (*cp_d.borrow() / 100.0),
                _ => (pw / iw).min(ph / ih), // Fit to page
            };
            let dw = iw * scale;
            let dh = ih * scale;
            let (ox, oy) = if *ct_d.borrow() {
                ((pw - dw) * 0.5, (ph - dh) * 0.5)
            } else {
                (0.0, 0.0)
            };

            if let Some(surface) = buffer_to_cairo_surface(&buf_d) {
                let _ = cr.save();
                cr.rectangle(0.0, 0.0, pw, ph);
                cr.clip();
                cr.translate(ox, oy);
                cr.scale(scale, scale);
                let _ = cr.set_source_surface(&surface, 0.0, 0.0);
                cr.source().set_filter(cairo::Filter::Best);
                let _ = cr.paint();
                let _ = cr.restore();
            }
        });
    }

    match op.run(PrintOperationAction::PrintDialog, Some(win)) {
        Ok(PrintOperationResult::Apply) => {
            toast_overlay.add_toast(adw::Toast::new(tr(StrKey::PrintDone)));
        }
        Ok(_) => {}
        Err(e) => {
            toast_overlay.add_toast(adw::Toast::new(&format!(
                "{}: {e}",
                tr(StrKey::ErrorTitle)
            )));
        }
    }
}

fn make_slider(min: f64, max: f64, step: f64, val: f64) -> Scale {
    let sc = Scale::with_range(Orientation::Horizontal, min, max, step);
    sc.set_value(val);
    sc.set_draw_value(true);
    sc
}
