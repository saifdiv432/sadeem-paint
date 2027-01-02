//! Main Libadwaita v2 Multi-Tab Photoshop-Lite Studio Window for Sadeem Paint.

use crate::canvas::{
    build_canvas_widget, fit_document_to_free_rect, CanvasCallbacks, FreeViewportRect,
};
use crate::dialogs::{
    run_ai_magic_erase, run_ai_smart_select_click, show_ai_bg_dialog,
    show_ai_bokeh_dialog, show_ai_upscale_dialog, show_confirm_delete_layer_dialog,
    show_original_protected_dialog, show_print_dialog,
    show_resize_skew_dialog, show_transform_layer_dialog,
};
use crate::i18n::{is_rtl, tr, StrKey};
use crate::icons::{
    self, shape_icon_widget, ICON_ADJUSTMENT, ICON_AI_STUDIO, ICON_BLUR_DROP, ICON_BRUSH,
    ICON_CROP, ICON_ERASER, ICON_EYEDROPPER, ICON_FILL, ICON_FX, ICON_GRADIENT,
    ICON_MAGIC_ERASER, ICON_MAGIC_WAND, ICON_MASK, ICON_MOVE, ICON_SELECT_LASSO,
    ICON_SELECT_RECT, ICON_SHAPES, ICON_SMART_SELECT, ICON_STEP_STAMP, ICON_TEXT,
};
use crate::state::{AppState, CropAspect, Tool};
use crate::tongue::Tongue;
use crate::value_bar::ValueBar;
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CheckButton, ColorDialog, ColorDialogButton, DrawingArea,
    DropDown, DropTarget, Entry, EventControllerKey, FileDialog, FileFilter, FlowBox, Grid, Image,
    Label, MenuButton, Orientation, Overlay, PolicyType, Popover, ProgressBar, PropagationPhase,
    ScrolledWindow, SelectionMode, SpinButton, Spinner, Stack, StackTransitionType, StringList,
    Switch, ToggleButton, Widget,
};
use libadwaita as adw;
use libadwaita::prelude::*;
use sadeem_paint_core::ai_bg::{
    compute_ai_foreground_mask_for, defringe_foreground_with_mask, download_model,
    is_onnxruntime_available, resolve_best_bg_model, resolve_installed_model, AiBgModel,
};
use sadeem_paint_core::brush::{BlurMode, BrushKind};
use sadeem_paint_core::buffer::{PixelBuffer, ResizeFilter};
use sadeem_paint_core::color::{Rgba, DEFAULT_PALETTE};
use sadeem_paint_core::fill::GradientKind;
use sadeem_paint_core::layer::{AdjustmentLayerParams, BlendMode, LayerEffects, LayerKind};
use sadeem_paint_core::shapes::{FillStyle, OutlineStyle, ShapeKind};
use sadeem_paint_core::Document;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct TabDoc {
    state: Rc<RefCell<AppState>>,
    canvas: DrawingArea,
    page: adw::TabPage,
}

fn rgba_to_gdk(c: Rgba) -> gdk::RGBA {
    gdk::RGBA::new(
        c.r as f32 / 255.0,
        c.g as f32 / 255.0,
        c.b as f32 / 255.0,
        c.a as f32 / 255.0,
    )
}

fn gdk_to_rgba(c: gdk::RGBA) -> Rgba {
    Rgba::new(
        (c.red() * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.green() * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.blue() * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.alpha() * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn make_thumbnail_texture(buf: &PixelBuffer, size: i32) -> gdk::MemoryTexture {
    let sz = size.max(1) as u32;
    let mut data = vec![0u8; (sz * sz * 4) as usize];
    let sw = buf.width.max(1) as f32;
    let sh = buf.height.max(1) as f32;
    let bw = buf.width as usize;
    let bh = buf.height as usize;
    for y in 0..sz {
        let sy = (((y as f32 + 0.5) * sh / sz as f32).floor() as usize).min(bh.saturating_sub(1));
        let srow = sy * bw * 4;
        let drow = (y * sz) as usize * 4;
        for x in 0..sz {
            let sx = (((x as f32 + 0.5) * sw / sz as f32).floor() as usize).min(bw.saturating_sub(1));
            let si = srow + sx * 4;
            let di = drow + x as usize * 4;
            if si + 3 < buf.data.len() {
                data[di] = buf.data[si];
                data[di + 1] = buf.data[si + 1];
                data[di + 2] = buf.data[si + 2];
                data[di + 3] = buf.data[si + 3];
            }
        }
    }
    let bytes = glib::Bytes::from_owned(data);
    gdk::MemoryTexture::new(
        sz as i32,
        sz as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        (sz * 4) as usize,
    )
}

fn image_from_texture(tex: &gdk::MemoryTexture, size: i32) -> Image {
    let img = Image::new();
    img.set_pixel_size(size);
    img.set_paintable(Some(tex));
    img
}

fn brush_name(k: BrushKind) -> &'static str {
    match k {
        BrushKind::Pencil => tr(StrKey::BrushPencil),
        BrushKind::Brush => tr(StrKey::BrushSoft),
        BrushKind::Calligraphy1 => tr(StrKey::BrushCalligraphy1),
        BrushKind::Calligraphy2 => tr(StrKey::BrushCalligraphy2),
        BrushKind::Airbrush => tr(StrKey::BrushAirbrush),
        BrushKind::Oil => tr(StrKey::BrushOil),
        BrushKind::Crayon => tr(StrKey::BrushCrayon),
        BrushKind::Marker => tr(StrKey::BrushMarker),
        BrushKind::Watercolor => tr(StrKey::BrushWatercolor),
        BrushKind::Highlighter => tr(StrKey::BrushHighlighter),
        BrushKind::Eraser => tr(StrKey::ToolEraser),
        BrushKind::BlurPixelate => tr(StrKey::ToolBlurBrush),
    }
}

const SELECTABLE_BRUSHES: &[BrushKind] = &[
    BrushKind::Brush,
    BrushKind::Pencil,
    BrushKind::Calligraphy1,
    BrushKind::Calligraphy2,
    BrushKind::Airbrush,
    BrushKind::Oil,
    BrushKind::Crayon,
    BrushKind::Marker,
    BrushKind::Watercolor,
    BrushKind::Highlighter,
];

fn shape_name(s: ShapeKind) -> &'static str {
    match s {
        ShapeKind::Line => tr(StrKey::ShapeLine),
        ShapeKind::Curve => tr(StrKey::ShapeCurve),
        ShapeKind::Rectangle => tr(StrKey::ShapeRect),
        ShapeKind::RoundedRect => tr(StrKey::ShapeRoundedRect),
        ShapeKind::Ellipse => tr(StrKey::ShapeEllipse),
        ShapeKind::Triangle => tr(StrKey::ShapeTriangle),
        ShapeKind::RightTriangle => tr(StrKey::ShapeRightTriangle),
        ShapeKind::Diamond => tr(StrKey::ShapeDiamond),
        ShapeKind::Pentagon => tr(StrKey::ShapePentagon),
        ShapeKind::Hexagon => tr(StrKey::ShapeHexagon),
        ShapeKind::ArrowRight => tr(StrKey::ShapeArrowRight),
        ShapeKind::ArrowLeft => tr(StrKey::ShapeArrowLeft),
        ShapeKind::ArrowUp => tr(StrKey::ShapeArrowUp),
        ShapeKind::ArrowDown => tr(StrKey::ShapeArrowDown),
        ShapeKind::Star4 => tr(StrKey::ShapeStar4),
        ShapeKind::Star5 => tr(StrKey::ShapeStar5),
        ShapeKind::Star6 => tr(StrKey::ShapeStar6),
        ShapeKind::CalloutRect => tr(StrKey::ShapeCalloutRect),
        ShapeKind::CalloutOval => tr(StrKey::ShapeCalloutOval),
        ShapeKind::Heart => tr(StrKey::ShapeHeart),
        ShapeKind::Lightning => tr(StrKey::ShapeLightning),
        ShapeKind::Polygon => tr(StrKey::ShapePolygon),
    }
}

fn blend_name(m: BlendMode) -> &'static str {
    match m {
        BlendMode::Normal => tr(StrKey::BlendNormal),
        BlendMode::Multiply => tr(StrKey::BlendMultiply),
        BlendMode::Screen => tr(StrKey::BlendScreen),
        BlendMode::Overlay => tr(StrKey::BlendOverlay),
        BlendMode::Darken => tr(StrKey::BlendDarken),
        BlendMode::Lighten => tr(StrKey::BlendLighten),
    }
}

fn collect_system_fonts() -> Vec<String> {
    let mut preferred = vec![
        "Sans".to_string(),
        "Serif".to_string(),
        "Monospace".to_string(),
        "Noto Sans Arabic".to_string(),
        "Noto Naskh Arabic".to_string(),
        "Amiri".to_string(),
        "Cairo".to_string(),
    ];
    let fm = pangocairo::FontMap::default();
    let mut others: Vec<String> = fm
        .list_families()
        .into_iter()
        .map(|f| f.name().to_string())
        .collect();
    others.sort();
    others.dedup();
    for f in others {
        if !preferred.iter().any(|p| p.eq_ignore_ascii_case(&f)) {
            preferred.push(f);
        }
        if preferred.len() >= 60 {
            break;
        }
    }
    preferred
}

pub fn build_main_window(
    app: &adw::Application,
    initial_file: Option<PathBuf>,
) -> adw::ApplicationWindow {
    if is_rtl() {
        Widget::set_default_direction(gtk4::TextDirection::Rtl);
    } else {
        Widget::set_default_direction(gtk4::TextDirection::Ltr);
    }

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(tr(StrKey::AppTitle))
        .default_width(1366)
        .default_height(768)
        .build();
    window.set_size_request(640, 480);
    crate::theme::bind_theme_classes(&window);

    let toast_overlay = adw::ToastOverlay::new();
    let root_box = GtkBox::new(Orientation::Vertical, 0);

    // ---- Single-Row Header Bar (48px, DESIGN.md §4) ----
    let header = adw::HeaderBar::new();
    header.add_css_class("sadeem-header");
    header.set_centering_policy(adw::CenteringPolicy::Loose);

    // Menus: File, Edit, Image, Layer, Select, Filters, View
    let sub_file = gio::Menu::new();
    sub_file.append(Some(tr(StrKey::NewCanvas)), Some("win.new-canvas"));
    sub_file.append(Some(tr(StrKey::NewTab)), Some("win.new-tab"));
    sub_file.append(Some(tr(StrKey::Open)), Some("win.open-file"));
    sub_file.append(Some(tr(StrKey::ImportLayer)), Some("win.import-layer"));
    let sub_file_save = gio::Menu::new();
    sub_file_save.append(Some(tr(StrKey::SaveProject)), Some("win.save-project"));
    sub_file_save.append(Some(tr(StrKey::SaveAs)), Some("win.save-as"));
    sub_file_save.append(Some(tr(StrKey::ExportImage)), Some("win.export-image"));
    sub_file_save.append(Some(tr(StrKey::Print)), Some("win.print-image"));
    sub_file.append_section(None, &sub_file_save);

    let sub_edit = gio::Menu::new();
    sub_edit.append(Some(tr(StrKey::Undo)), Some("win.undo"));
    sub_edit.append(Some(tr(StrKey::Redo)), Some("win.redo"));

    let sub_image = gio::Menu::new();
    sub_image.append(Some(tr(StrKey::ResizeAndSkew)), Some("win.resize-skew"));
    sub_image.append(Some(tr(StrKey::TransformLayer)), Some("win.transform-layer"));
    sub_image.append(Some(tr(StrKey::RotateCW)), Some("win.rotate-cw"));
    sub_image.append(Some(tr(StrKey::RotateCCW)), Some("win.rotate-ccw"));
    sub_image.append(Some(tr(StrKey::Rotate180)), Some("win.rotate-180"));
    sub_image.append(Some(tr(StrKey::FlipH)), Some("win.flip-h"));
    sub_image.append(Some(tr(StrKey::FlipV)), Some("win.flip-v"));

    let sub_layer = gio::Menu::new();
    sub_layer.append(Some(tr(StrKey::AddLayer)), Some("win.new-layer"));
    sub_layer.append(Some(tr(StrKey::DuplicateLayer)), Some("win.dup-layer"));
    sub_layer.append(Some(tr(StrKey::AddAdjustmentLayer)), Some("win.add-adj-layer"));
    sub_layer.append(Some(tr(StrKey::LayerEffects)), Some("win.layer-fx"));
    sub_layer.append(Some(tr(StrKey::TransformLayer)), Some("win.transform-layer"));
    let sub_layer_stack = gio::Menu::new();
    sub_layer_stack.append(Some(tr(StrKey::MergeDown)), Some("win.merge-down"));
    sub_layer_stack.append(Some(tr(StrKey::FlattenAll)), Some("win.flatten-all"));
    sub_layer.append_section(None, &sub_layer_stack);

    let sub_select = gio::Menu::new();
    sub_select.append(Some(tr(StrKey::SelectAll)), Some("win.select-all"));
    sub_select.append(Some(tr(StrKey::Deselect)), Some("win.deselect"));
    sub_select.append(Some(tr(StrKey::InvertSelection)), Some("win.invert-sel"));

    let sub_filters = gio::Menu::new();
    sub_filters.append(Some(tr(StrKey::GaussianBlur)), Some("win.fx-blur"));
    sub_filters.append(Some(tr(StrKey::Sharpen)), Some("win.fx-sharpen"));
    sub_filters.append(Some(tr(StrKey::InvertColors)), Some("win.fx-invert"));
    sub_filters.append(Some(tr(StrKey::Grayscale)), Some("win.fx-gray"));
    sub_filters.append(Some(tr(StrKey::Sepia)), Some("win.fx-sepia"));

    let sub_view = gio::Menu::new();
    sub_view.append(Some(tr(StrKey::ShowRulers)), Some("win.toggle-rulers"));
    sub_view.append(Some(tr(StrKey::ShowGrid)), Some("win.toggle-grid"));
    sub_view.append(Some(tr(StrKey::FitWindow)), Some("win.fit-window"));
    sub_view.append(Some(tr(StrKey::ResetZoom)), Some("win.zoom-100"));
    let sub_view_about = gio::Menu::new();
    sub_view_about.append(Some(tr(StrKey::About)), Some("win.about"));
    sub_view.append_section(None, &sub_view_about);

    let app_icon = Image::from_icon_name("org.sadeem.Paint");
    app_icon.set_pixel_size(24);
    app_icon.set_margin_start(4);
    app_icon.set_margin_end(4);
    header.pack_start(&app_icon);

    let inline_menus_box = GtkBox::new(Orientation::Horizontal, 2);
    let compact_root_menu = gio::Menu::new();
    for (label_key, model) in [
        (StrKey::MenuFile, &sub_file),
        (StrKey::MenuEdit, &sub_edit),
        (StrKey::MenuImage, &sub_image),
        (StrKey::MenuLayer, &sub_layer),
        (StrKey::MenuSelect, &sub_select),
        (StrKey::MenuFilters, &sub_filters),
        (StrKey::View, &sub_view),
    ] {
        let mb_lbl = Label::new(Some(tr(label_key)));
        let mb = MenuButton::builder()
            .child(&mb_lbl)
            .menu_model(model)
            .has_frame(false)
            .build();
        inline_menus_box.append(&mb);
        compact_root_menu.append_submenu(Some(tr(label_key)), model);
    }
    header.pack_start(&inline_menus_box);

    let compact_menu_btn = MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&compact_root_menu)
        .has_frame(false)
        .tooltip_text(tr(StrKey::AppTitle))
        .visible(false)
        .build();
    header.pack_start(&compact_menu_btn);

    // Center: Inline Document Tabs + '+' New Tab button (shrinks & scrolls cleanly)
    let tab_view = adw::TabView::new();
    tab_view.add_css_class("sadeem-canvas-viewport");
    let header_tabs_wrap = GtkBox::new(Orientation::Horizontal, 4);
    header_tabs_wrap.set_halign(Align::Center);
    header_tabs_wrap.set_valign(Align::Center);
    let tab_strip = GtkBox::new(Orientation::Horizontal, 4);
    let tab_strip_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Automatic)
        .vscrollbar_policy(PolicyType::Never)
        .propagate_natural_width(false)
        .propagate_natural_height(true)
        .min_content_width(136)
        .max_content_width(360)
        .hexpand(true)
        .child(&tab_strip)
        .build();
    let btn_header_new_tab = Button::from_icon_name("list-add-symbolic");
    btn_header_new_tab.add_css_class("sadeem-ghost-btn");
    btn_header_new_tab.set_tooltip_text(Some(tr(StrKey::NewTab)));
    header_tabs_wrap.append(&tab_strip_scroll);
    header_tabs_wrap.append(&btn_header_new_tab);
    header.set_title_widget(Some(&header_tabs_wrap));

    // End (packed in reverse for pack_end): Layers toggle, Export (primary), AI Tools, Redo, Undo
    let btn_undo = Button::from_icon_name("edit-undo-symbolic");
    btn_undo.add_css_class("sadeem-ghost-btn");
    btn_undo.set_tooltip_text(Some(&format!("{} (Ctrl+Z)", tr(StrKey::Undo))));
    let btn_redo = Button::from_icon_name("edit-redo-symbolic");
    btn_redo.add_css_class("sadeem-ghost-btn");
    btn_redo.set_tooltip_text(Some(&format!("{} (Ctrl+Y)", tr(StrKey::Redo))));

    let ai_hdr_inner = GtkBox::new(Orientation::Horizontal, 6);
    let ai_hdr_ic = Image::from_icon_name(ICON_AI_STUDIO);
    ai_hdr_ic.add_css_class("sadeem-accent-icon");
    let ai_hdr_lbl = Label::new(Some(tr(StrKey::AiStudioMenu)));
    ai_hdr_inner.append(&ai_hdr_ic);
    ai_hdr_inner.append(&ai_hdr_lbl);
    let btn_ai_header = Button::new();
    btn_ai_header.set_child(Some(&ai_hdr_inner));
    btn_ai_header.add_css_class("sadeem-secondary-btn");
    btn_ai_header.set_tooltip_text(Some(tr(StrKey::AiStudioMenu)));

    let btn_export = Button::with_label(tr(StrKey::Export));
    btn_export.set_tooltip_text(Some(&format!("{} (Ctrl+Shift+E)", tr(StrKey::ExportImage))));
    btn_export.add_css_class("sadeem-primary-btn");

    let btn_layers_toggle = ToggleButton::new();
    btn_layers_toggle.set_icon_name("sidebar-show-right-symbolic");
    btn_layers_toggle.add_css_class("sadeem-ghost-btn");
    btn_layers_toggle.set_tooltip_text(Some(tr(StrKey::Layers)));
    btn_layers_toggle.set_active(true);
    btn_layers_toggle.set_visible(false);

    // pack_end places first-packed closest to window edge
    header.pack_end(&btn_layers_toggle);
    header.pack_end(&btn_export);
    header.pack_end(&btn_ai_header);
    header.pack_end(&btn_redo);
    header.pack_end(&btn_undo);
    root_box.append(&header);

    // ---- Single Morphing Tongue (`اللسان`, DESIGN.md §5) replacing legacy options bar & bottom dock ----
    let tongue = Tongue::new();

    // Helper for building a segmented switcher pill
    let make_seg = |labels: &[&str]| -> (GtkBox, Vec<ToggleButton>) {
        let bx = GtkBox::new(Orientation::Horizontal, 2);
        bx.add_css_class("sadeem-segmented");
        bx.set_valign(Align::Center);
        let mut btns = Vec::with_capacity(labels.len());
        let mut head: Option<ToggleButton> = None;
        for (i, &lbl) in labels.iter().enumerate() {
            let tb = ToggleButton::with_label(lbl);
            tb.add_css_class("sadeem-segmented-btn");
            if let Some(ref h) = head {
                tb.set_group(Some(h));
            } else {
                head = Some(tb.clone());
            }
            if i == 0 {
                tb.set_active(true);
            }
            bx.append(&tb);
            btns.push(tb);
        }
        (bx, btns)
    };

    // 1. MOVE page: active layer dims + Transform Layer + Rotate CCW/CW + Flip H/V
    let page_move = GtkBox::new(Orientation::Horizontal, 6);
    page_move.set_valign(Align::Center);
    let lbl_move_dims = Label::new(Some("1280 × 720"));
    lbl_move_dims.add_css_class("sadeem-dim-text");
    lbl_move_dims.set_direction(gtk4::TextDirection::Ltr);
    let btn_transform_layer = Button::with_label(tr(StrKey::TransformLayer));
    btn_transform_layer.add_css_class("sadeem-secondary-btn");
    let move_sep = GtkBox::new(Orientation::Vertical, 0);
    move_sep.add_css_class("sadeem-status-sep");
    let btn_rot_ccw = Button::from_icon_name("object-rotate-left-symbolic");
    btn_rot_ccw.add_css_class("sadeem-ghost-btn");
    btn_rot_ccw.set_tooltip_text(Some(tr(StrKey::RotateCCW)));
    let btn_rot_cw = Button::from_icon_name("object-rotate-right-symbolic");
    btn_rot_cw.add_css_class("sadeem-ghost-btn");
    btn_rot_cw.set_tooltip_text(Some(tr(StrKey::RotateCW)));
    let btn_flip_h = Button::from_icon_name("object-flip-horizontal-symbolic");
    btn_flip_h.add_css_class("sadeem-ghost-btn");
    btn_flip_h.set_tooltip_text(Some(tr(StrKey::FlipH)));
    let btn_flip_v = Button::from_icon_name("object-flip-vertical-symbolic");
    btn_flip_v.add_css_class("sadeem-ghost-btn");
    btn_flip_v.set_tooltip_text(Some(tr(StrKey::FlipV)));
    page_move.append(&lbl_move_dims);
    page_move.append(&btn_transform_layer);
    page_move.append(&move_sep);
    page_move.append(&btn_rot_ccw);
    page_move.append(&btn_rot_cw);
    page_move.append(&btn_flip_h);
    page_move.append(&btn_flip_v);
    tongue.add_tool_page("move", &page_move);

    // 2. CROP page: aspect segmented (Free, 1:1, 4:3, 16:9) + Cancel + Apply Crop
    let page_crop = GtkBox::new(Orientation::Horizontal, 8);
    page_crop.set_valign(Align::Center);
    let (crop_seg_box, crop_seg_btns) =
        make_seg(&[tr(StrKey::CropFree), tr(StrKey::CropSquare), "4:3", "16:9"]);
    let btn_crop_cancel = Button::with_label(tr(StrKey::Cancel));
    btn_crop_cancel.add_css_class("sadeem-ghost-btn");
    let btn_apply_crop = Button::with_label(tr(StrKey::ApplyCrop));
    btn_apply_crop.add_css_class("sadeem-primary-btn");
    page_crop.append(&crop_seg_box);
    page_crop.append(&btn_crop_cancel);
    page_crop.append(&btn_apply_crop);
    tongue.add_tool_page("crop", &page_crop);

    // 3. SELECT page: segmented (Rect, Lasso, MagicWand, Smart) + Tolerance ValueBar + Mask + More popover
    let page_select = GtkBox::new(Orientation::Horizontal, 8);
    page_select.set_valign(Align::Center);
    let (sel_seg_box, sel_seg_btns) = make_seg(&[
        tr(StrKey::ToolSelectRect),
        tr(StrKey::ToolSelectLasso),
        tr(StrKey::ToolMagicWand),
        tr(StrKey::ToolSmartSelect),
    ]);
    let vb_wand_tol = ValueBar::new(tr(StrKey::Tolerance), 0.0, 180.0, 2.0, 28.0, 0, "");
    vb_wand_tol.set_width(140);
    let lbl_smart_hint = Label::new(Some(tr(StrKey::AiSmartSelectHint)));
    lbl_smart_hint.add_css_class("sadeem-dim-text");
    let btn_sel_mask = Button::with_label(tr(StrKey::AddMaskFromSelection));
    btn_sel_mask.add_css_class("sadeem-secondary-btn");
    let btn_deselect = Button::with_label(tr(StrKey::Deselect));
    btn_deselect.add_css_class("sadeem-ghost-btn");
    let btn_sel_invert = Button::with_label(tr(StrKey::InvertSelection));
    btn_sel_invert.add_css_class("sadeem-ghost-btn");
    let btn_sel_to_layer = Button::with_label(tr(StrKey::CopyToNewLayer));
    btn_sel_to_layer.add_css_class("sadeem-ghost-btn");
    let btn_sel_crop = Button::with_label(tr(StrKey::Crop));
    btn_sel_crop.add_css_class("sadeem-ghost-btn");
    let btn_sel_ai_erase = Button::with_label(tr(StrKey::AiMagicEraseApply));
    btn_sel_ai_erase.add_css_class("sadeem-ghost-btn");
    let chk_trans_sel = CheckButton::with_label(tr(StrKey::TransparentSelection));

    let sel_more_pop = Popover::new();
    let sel_more_box = GtkBox::new(Orientation::Vertical, 4);
    sel_more_box.append(&chk_trans_sel);
    sel_more_box.append(&btn_sel_invert);
    sel_more_box.append(&btn_deselect);
    sel_more_box.append(&btn_sel_to_layer);
    sel_more_box.append(&btn_sel_crop);
    sel_more_box.append(&btn_sel_ai_erase);
    sel_more_pop.set_child(Some(&sel_more_box));
    let btn_sel_more = MenuButton::builder()
        .label(tr(StrKey::MoreOptions))
        .popover(&sel_more_pop)
        .build();
    btn_sel_more.add_css_class("sadeem-pill-btn");

    page_select.append(&sel_seg_box);
    page_select.append(&vb_wand_tol.root);
    page_select.append(&lbl_smart_hint);
    page_select.append(&btn_sel_mask);
    page_select.append(&btn_sel_more);
    tongue.add_tool_page("select", &page_select);

    // 4. BRUSH page: 3-column Brush Kind grid popover + Size ValueBar + Opacity ValueBar
    let page_brush = GtkBox::new(Orientation::Horizontal, 8);
    page_brush.set_valign(Align::Center);
    let brush_kinds_pop = Popover::new();
    let brush_kinds_grid = Grid::new();
    brush_kinds_grid.set_row_spacing(4);
    brush_kinds_grid.set_column_spacing(4);
    let mut brush_tile_btns: Vec<(BrushKind, Button)> = Vec::new();
    for (i, &bk) in SELECTABLE_BRUSHES.iter().enumerate() {
        let b = Button::with_label(brush_name(bk));
        b.add_css_class("sadeem-format-tile");
        b.set_hexpand(true);
        brush_kinds_grid.attach(&b, (i % 3) as i32, (i / 3) as i32, 1, 1);
        brush_tile_btns.push((bk, b));
    }
    brush_kinds_pop.set_child(Some(&brush_kinds_grid));
    let brush_picker_btn = MenuButton::builder()
        .label(brush_name(BrushKind::Brush))
        .popover(&brush_kinds_pop)
        .build();
    brush_picker_btn.add_css_class("sadeem-pill-btn");
    let vb_brush_size = ValueBar::new(tr(StrKey::Size), 1.0, 200.0, 1.0, 8.0, 0, " px");
    vb_brush_size.set_width(146);
    let vb_brush_op = ValueBar::new(tr(StrKey::Opacity), 5.0, 100.0, 1.0, 100.0, 0, "%");
    vb_brush_op.set_width(136);
    page_brush.append(&brush_picker_btn);
    page_brush.append(&vb_brush_size.root);
    page_brush.append(&vb_brush_op.root);
    tongue.add_tool_page("brush", &page_brush);

    // 5. ERASER page: segmented (Eraser | Magic Eraser) + Size ValueBar + Opacity OR Smart Erase/Clear
    let page_eraser = GtkBox::new(Orientation::Horizontal, 8);
    page_eraser.set_valign(Align::Center);
    let (eraser_seg_box, eraser_seg_btns) =
        make_seg(&[tr(StrKey::ToolEraser), tr(StrKey::ToolMagicEraser)]);
    let vb_eraser_size = ValueBar::new(tr(StrKey::Size), 1.0, 200.0, 1.0, 16.0, 0, " px");
    vb_eraser_size.set_width(138);
    let vb_eraser_op = ValueBar::new(tr(StrKey::Opacity), 5.0, 100.0, 1.0, 100.0, 0, "%");
    vb_eraser_op.set_width(128);
    let btn_ai_erase_clear = Button::with_label(tr(StrKey::AiMagicEraseClear));
    btn_ai_erase_clear.add_css_class("sadeem-ghost-btn");
    let btn_ai_erase_apply = Button::with_label(tr(StrKey::AiMagicEraseApply));
    btn_ai_erase_apply.add_css_class("sadeem-primary-btn");
    page_eraser.append(&eraser_seg_box);
    page_eraser.append(&vb_eraser_size.root);
    page_eraser.append(&vb_eraser_op.root);
    page_eraser.append(&btn_ai_erase_clear);
    page_eraser.append(&btn_ai_erase_apply);
    tongue.add_tool_page("eraser", &page_eraser);

    // 6. BLUR page: segmented (Gaussian, Pixelate, Smudge) + Size ValueBar + Strength ValueBar
    let page_blur = GtkBox::new(Orientation::Horizontal, 8);
    page_blur.set_valign(Align::Center);
    let (blur_seg_box, blur_seg_btns) = make_seg(&[
        tr(StrKey::BlurGaussian),
        tr(StrKey::BlurPixelate),
        tr(StrKey::BlurSmudge),
    ]);
    let vb_blur_size = ValueBar::new(tr(StrKey::Size), 1.0, 200.0, 1.0, 24.0, 0, " px");
    vb_blur_size.set_width(132);
    let vb_blur_str = ValueBar::new(tr(StrKey::Strength), 10.0, 100.0, 5.0, 65.0, 0, "%");
    vb_blur_str.set_width(128);
    page_blur.append(&blur_seg_box);
    page_blur.append(&vb_blur_size.root);
    page_blur.append(&vb_blur_str.root);
    tongue.add_tool_page("blur", &page_blur);

    // 7. FILL page: segmented (Bucket, Gradient) + Tolerance ValueBar OR Gradient Kind segmented
    let page_fill = GtkBox::new(Orientation::Horizontal, 8);
    page_fill.set_valign(Align::Center);
    let (fill_seg_box, fill_seg_btns) =
        make_seg(&[tr(StrKey::ToolFill), tr(StrKey::ToolGradient)]);
    let vb_fill_tol = ValueBar::new(tr(StrKey::Tolerance), 0.0, 180.0, 2.0, 28.0, 0, "");
    vb_fill_tol.set_width(140);
    let (grad_seg_box, grad_seg_btns) =
        make_seg(&[tr(StrKey::GradientLinear), tr(StrKey::GradientRadial)]);
    page_fill.append(&fill_seg_box);
    page_fill.append(&vb_fill_tol.root);
    page_fill.append(&grad_seg_box);
    tongue.add_tool_page("fill", &page_fill);

    // 8. TEXT page: Entry + Font dropdown + Size ValueBar + B/I/U + More(OpaqueBg) + Commit
    let page_text = GtkBox::new(Orientation::Horizontal, 6);
    page_text.set_valign(Align::Center);
    let text_entry = Entry::new();
    text_entry.set_placeholder_text(Some(tr(StrKey::TextPlaceholder)));
    text_entry.set_width_chars(14);
    let system_fonts = Rc::new(collect_system_fonts());
    let font_refs: Vec<&str> = system_fonts.iter().map(|s| s.as_str()).collect();
    let font_dd = DropDown::new(Some(StringList::new(&font_refs)), gtk4::Expression::NONE);
    font_dd.set_size_request(120, -1);
    let vb_font_size = ValueBar::new(tr(StrKey::Size), 8.0, 240.0, 2.0, 32.0, 0, " pt");
    vb_font_size.set_width(118);
    let tgl_bold = ToggleButton::with_label("B");
    tgl_bold.add_css_class("sadeem-ghost-btn");
    tgl_bold.set_tooltip_text(Some(tr(StrKey::Bold)));
    let tgl_italic = ToggleButton::with_label("I");
    tgl_italic.add_css_class("sadeem-ghost-btn");
    tgl_italic.set_tooltip_text(Some(tr(StrKey::Italic)));
    let tgl_underline = ToggleButton::with_label("U");
    tgl_underline.add_css_class("sadeem-ghost-btn");
    tgl_underline.set_tooltip_text(Some(tr(StrKey::Underline)));
    let chk_text_bg = CheckButton::with_label(tr(StrKey::TextOpaqueBg));
    let text_more_pop = Popover::new();
    text_more_pop.set_child(Some(&chk_text_bg));
    let btn_text_more = MenuButton::builder()
        .icon_name("view-more-symbolic")
        .popover(&text_more_pop)
        .tooltip_text(tr(StrKey::MoreOptions))
        .build();
    btn_text_more.add_css_class("sadeem-ghost-btn");
    let btn_place_text = Button::with_label(tr(StrKey::TextApply));
    btn_place_text.add_css_class("sadeem-primary-btn");
    page_text.append(&text_entry);
    page_text.append(&font_dd);
    page_text.append(&vb_font_size.root);
    page_text.append(&tgl_bold);
    page_text.append(&tgl_italic);
    page_text.append(&tgl_underline);
    page_text.append(&btn_text_more);
    page_text.append(&btn_place_text);
    tongue.add_tool_page("text", &page_text);

    // 9. SHAPE page: 22-shape grid popover + fill mode segmented + Size ValueBar + More(outline style) + Cancel/Commit
    let page_shape = GtkBox::new(Orientation::Horizontal, 6);
    page_shape.set_valign(Align::Center);
    let shapes_popover = Popover::new();
    let shapes_grid = Grid::new();
    shapes_grid.set_row_spacing(4);
    shapes_grid.set_column_spacing(4);
    let mut shape_tile_btns: Vec<(ShapeKind, Button)> = Vec::new();
    for (i, &sk) in ShapeKind::ALL.iter().enumerate() {
        let b = Button::new();
        b.set_child(Some(&shape_icon_widget(sk, 18)));
        b.set_tooltip_text(Some(shape_name(sk)));
        b.add_css_class("flat");
        b.add_css_class("sadeem-shape-tile");
        shapes_grid.attach(&b, (i % 6) as i32, (i / 6) as i32, 1, 1);
        shape_tile_btns.push((sk, b));
    }
    shapes_popover.set_child(Some(&shapes_grid));
    let shape_picker_btn = MenuButton::builder()
        .label(shape_name(ShapeKind::Rectangle))
        .popover(&shapes_popover)
        .build();
    shape_picker_btn.add_css_class("sadeem-pill-btn");
    let (shape_mode_seg, shape_mode_btns) = make_seg(&[
        tr(StrKey::ShapeOutlineOnly),
        tr(StrKey::ShapeFillOnly),
        tr(StrKey::ShapeBoth),
    ]);
    let vb_shape_size = ValueBar::new(tr(StrKey::Size), 1.0, 200.0, 1.0, 4.0, 0, " px");
    vb_shape_size.set_width(120);
    let outline_style_dd = DropDown::new(
        Some(StringList::new(&[
            tr(StrKey::OutlineSolid),
            tr(StrKey::OutlineDashed),
            tr(StrKey::OutlineDotted),
        ])),
        gtk4::Expression::NONE,
    );
    let shape_more_pop = Popover::new();
    let shape_more_box = GtkBox::new(Orientation::Vertical, 6);
    shape_more_box.append(&Label::new(Some(tr(StrKey::Outline))));
    shape_more_box.append(&outline_style_dd);
    shape_more_pop.set_child(Some(&shape_more_box));
    let btn_shape_more = MenuButton::builder()
        .icon_name("view-more-symbolic")
        .popover(&shape_more_pop)
        .tooltip_text(tr(StrKey::MoreOptions))
        .build();
    btn_shape_more.add_css_class("sadeem-ghost-btn");
    let btn_shape_cancel = Button::with_label(tr(StrKey::Cancel));
    btn_shape_cancel.add_css_class("sadeem-ghost-btn");
    let btn_commit_shape = Button::with_label(tr(StrKey::CommitShape));
    btn_commit_shape.add_css_class("sadeem-primary-btn");
    page_shape.append(&shape_picker_btn);
    page_shape.append(&shape_mode_seg);
    page_shape.append(&vb_shape_size.root);
    page_shape.append(&btn_shape_more);
    page_shape.append(&btn_shape_cancel);
    page_shape.append(&btn_commit_shape);
    tongue.add_tool_page("shape", &page_shape);

    // 10. STEP STAMP page: next number badge + Size ValueBar + Reset
    let page_step = GtkBox::new(Orientation::Horizontal, 8);
    page_step.set_valign(Align::Center);
    let lbl_step_next = Label::new(Some("#1"));
    lbl_step_next.add_css_class("sadeem-secondary-btn");
    lbl_step_next.set_direction(gtk4::TextDirection::Ltr);
    let vb_step_size = ValueBar::new(tr(StrKey::Size), 8.0, 120.0, 1.0, 24.0, 0, " px");
    vb_step_size.set_width(136);
    let btn_reset_step = Button::with_label(tr(StrKey::ResetCounter));
    btn_reset_step.add_css_class("sadeem-secondary-btn");
    page_step.append(&lbl_step_next);
    page_step.append(&vb_step_size.root);
    page_step.append(&btn_reset_step);
    tongue.add_tool_page("step", &page_step);

    // 11. EYEDROPPER page: short hint + current HEX color
    let page_drop = GtkBox::new(Orientation::Horizontal, 8);
    page_drop.set_valign(Align::Center);
    let lbl_drop_hint = Label::new(Some(tr(StrKey::EyedropperHint)));
    lbl_drop_hint.add_css_class("sadeem-dim-text");
    let lbl_drop_hex = Label::new(Some("#000000"));
    lbl_drop_hex.add_css_class("sadeem-tabular");
    lbl_drop_hex.set_direction(gtk4::TextDirection::Ltr);
    page_drop.append(&lbl_drop_hint);
    page_drop.append(&lbl_drop_hex);
    tongue.add_tool_page("eyedropper", &page_drop);

    // 12. ZOOM page: short hint + 100% + Fit
    let page_zoom = GtkBox::new(Orientation::Horizontal, 8);
    page_zoom.set_valign(Align::Center);
    let lbl_zoom_hint = Label::new(Some(tr(StrKey::ZoomHint)));
    lbl_zoom_hint.add_css_class("sadeem-dim-text");
    let btn_tongue_100 = Button::with_label(tr(StrKey::ResetZoom));
    btn_tongue_100.add_css_class("sadeem-secondary-btn");
    let btn_tongue_fit = Button::with_label(tr(StrKey::FitWindow));
    btn_tongue_fit.add_css_class("sadeem-secondary-btn");
    page_zoom.append(&lbl_zoom_hint);
    page_zoom.append(&btn_tongue_100);
    page_zoom.append(&btn_tongue_fit);
    tongue.add_tool_page("zoom", &page_zoom);

    // AI progress mode inside Tongue (spinner + optional real ProgressBar & % when known; NO fake %)
    let ai_spinner = Spinner::new();
    ai_spinner.set_size_request(18, 18);
    let ai_busy_lbl = Label::new(Some(tr(StrKey::AiProcessing)));
    let ai_progress_bar = ProgressBar::new();
    ai_progress_bar.set_size_request(104, -1);
    ai_progress_bar.set_valign(Align::Center);
    ai_progress_bar.set_visible(false);
    let ai_pct_lbl = Label::new(Some(""));
    ai_pct_lbl.add_css_class("sadeem-tabular");
    ai_pct_lbl.set_direction(gtk4::TextDirection::Ltr);
    ai_pct_lbl.set_visible(false);
    let btn_ai_cancel = Button::with_label(tr(StrKey::Cancel));
    btn_ai_cancel.add_css_class("sadeem-ghost-btn");
    tongue.ai_box.append(&ai_spinner);
    tongue.ai_box.append(&ai_busy_lbl);
    tongue.ai_box.append(&ai_progress_bar);
    tongue.ai_box.append(&ai_pct_lbl);
    tongue.ai_box.append(&btn_ai_cancel);

    // Completion / Toast mode inside Tongue (checkmark + message + Undo for ~4s)
    let done_badge = GtkBox::new(Orientation::Horizontal, 0);
    done_badge.add_css_class("sadeem-tongue-done-badge");
    done_badge.set_halign(Align::Center);
    done_badge.set_valign(Align::Center);
    let done_ic = Image::from_icon_name("object-select-symbolic");
    done_ic.set_pixel_size(14);
    done_ic.set_hexpand(true);
    done_ic.set_vexpand(true);
    done_badge.append(&done_ic);
    let done_msg_lbl = Label::new(Some(""));
    let btn_done_undo = Button::with_label(tr(StrKey::Undo));
    btn_done_undo.add_css_class("sadeem-secondary-btn");
    let btn_done_close = Button::from_icon_name("window-close-symbolic");
    btn_done_close.add_css_class("sadeem-ghost-btn");
    btn_done_close.set_visible(false);
    tongue.done_box.append(&done_badge);
    tongue.done_box.append(&done_msg_lbl);
    tongue.done_box.append(&btn_done_undo);
    tongue.done_box.append(&btn_done_close);

    // ---- Main Workspace: AdwOverlaySplitView(CanvasOverlay[Canvas + Tongue + Floating Tool Rail + Status Capsule] + Inspector) ----
    let workspace = GtkBox::new(Orientation::Horizontal, 0);
    workspace.set_vexpand(true);

    // Helper returning (icon_name, label, shortcut) for any Tool
    let tool_meta = |t: Tool| -> (&'static str, &'static str, &'static str) {
        match t {
            Tool::Move => (ICON_MOVE, tr(StrKey::ToolMove), "V"),
            Tool::Crop => (ICON_CROP, tr(StrKey::ToolCrop), "C"),
            Tool::SelectRect => (ICON_SELECT_RECT, tr(StrKey::ToolSelectRect), "M"),
            Tool::SelectLasso => (ICON_SELECT_LASSO, tr(StrKey::ToolSelectLasso), "L"),
            Tool::MagicWand => (ICON_MAGIC_WAND, tr(StrKey::ToolMagicWand), "W"),
            Tool::SmartSelect => (ICON_SMART_SELECT, tr(StrKey::ToolSmartSelect), "Q"),
            Tool::Brush => (ICON_BRUSH, tr(StrKey::ToolBrush), "B"),
            Tool::Eraser => (ICON_ERASER, tr(StrKey::ToolEraser), "E"),
            Tool::MagicEraser => (ICON_MAGIC_ERASER, tr(StrKey::ToolMagicEraser), "K"),
            Tool::BlurBrush => (ICON_BLUR_DROP, tr(StrKey::ToolBlurBrush), "R"),
            Tool::Fill => (ICON_FILL, tr(StrKey::ToolFill), "G"),
            Tool::Gradient => (ICON_GRADIENT, tr(StrKey::ToolGradient), "G"),
            Tool::Text => (ICON_TEXT, tr(StrKey::ToolText), "T"),
            Tool::Shape => (ICON_SHAPES, tr(StrKey::ToolShape), "U"),
            Tool::StepStamp => (ICON_STEP_STAMP, tr(StrKey::ToolStepStamp), "N"),
            Tool::Eyedropper => (ICON_EYEDROPPER, tr(StrKey::ToolEyedropper), "I"),
            Tool::Zoom => ("zoom-in-symbolic", tr(StrKey::ToolZoom), "Z"),
        }
    };

    // Floating 11-slot Tool Rail Island (48px wide, 6px pad, 18px radius, DESIGN.md §6)
    let tool_rail = GtkBox::new(Orientation::Vertical, 2);
    tool_rail.set_hexpand(false);
    tool_rail.set_halign(Align::Start);
    tool_rail.set_valign(Align::Start);
    tool_rail.add_css_class("sadeem-tool-rail");

    struct RailSlot {
        tools: &'static [Tool],
        active_tool: Rc<std::cell::Cell<Tool>>,
        btn: ToggleButton,
        icon: Image,
        popover: Option<Popover>,
    }

    let rail_groups: &[(&[Tool], bool)] = &[
        (&[Tool::Move], false),
        (&[Tool::Crop], false),
        (&[Tool::SelectRect, Tool::SelectLasso, Tool::MagicWand, Tool::SmartSelect], true),
        (&[Tool::Brush], true),
        (&[Tool::Eraser, Tool::MagicEraser], false),
        (&[Tool::BlurBrush], false),
        (&[Tool::Fill, Tool::Gradient], true),
        (&[Tool::Text], true),
        (&[Tool::Shape], false),
        (&[Tool::StepStamp], false),
        (&[Tool::Eyedropper], true),
    ];

    let mut rail_slots: Vec<RailSlot> = Vec::with_capacity(rail_groups.len());
    let mut sibling_menu_items: Vec<(Tool, Button, Popover)> = Vec::new();
    let mut group_head: Option<ToggleButton> = None;

    for &(tools, sep_before) in rail_groups {
        if sep_before {
            let sep = GtkBox::new(Orientation::Horizontal, 0);
            sep.add_css_class("sadeem-rail-sep");
            tool_rail.append(&sep);
        }
        let primary = tools[0];
        let (ic_name, lbl, sc) = tool_meta(primary);
        let tip = format!("{lbl} ({sc})");
        let tb = ToggleButton::new();
        tb.add_css_class("sadeem-tool-btn");
        tb.set_tooltip_text(Some(&tip));
        tb.update_property(&[gtk4::accessible::Property::Label(&tip)]);
        if let Some(ref head) = group_head {
            tb.set_group(Some(head));
        } else {
            group_head = Some(tb.clone());
        }
        if primary == Tool::Move {
            tb.set_active(true);
        }

        let ic = Image::from_icon_name(ic_name);
        ic.set_pixel_size(19);
        let has_siblings = tools.len() > 1;
        if has_siblings {
            let ov = Overlay::new();
            ov.set_child(Some(&ic));
            let tri = DrawingArea::new();
            tri.set_content_width(36);
            tri.set_content_height(36);
            tri.set_can_target(false);
            tri.set_draw_func(|da, cr, w, h| {
                let col = da.color();
                cr.set_source_rgba(
                    col.red() as f64,
                    col.green() as f64,
                    col.blue() as f64,
                    (col.alpha() as f64) * 0.60,
                );
                let is_rtl = da.direction() == gtk4::TextDirection::Rtl;
                let s = 5.0;
                let m = 4.0;
                let hf = h as f64;
                let wf = w as f64;
                cr.new_path();
                if is_rtl {
                    cr.move_to(m, hf - m);
                    cr.line_to(m + s, hf - m);
                    cr.line_to(m, hf - m - s);
                } else {
                    cr.move_to(wf - m, hf - m);
                    cr.line_to(wf - m - s, hf - m);
                    cr.line_to(wf - m, hf - m - s);
                }
                cr.close_path();
                let _ = cr.fill();
            });
            ov.add_overlay(&tri);
            tb.set_child(Some(&ov));
        } else {
            tb.set_child(Some(&ic));
        }

        let popover = if has_siblings {
            let pop = Popover::new();
            pop.set_parent(&tb);
            pop.set_position(if is_rtl() {
                gtk4::PositionType::Left
            } else {
                gtk4::PositionType::Right
            });
            let pbox = GtkBox::new(Orientation::Vertical, 4);
            for &sib in tools {
                let (s_ic, s_lbl, s_sc) = tool_meta(sib);
                let sb = Button::new();
                sb.add_css_class("sadeem-ghost-btn");
                let row = GtkBox::new(Orientation::Horizontal, 8);
                let si = Image::from_icon_name(s_ic);
                si.set_pixel_size(16);
                let sl = Label::new(Some(s_lbl));
                sl.set_hexpand(true);
                sl.set_xalign(0.0);
                let sk = Label::new(Some(s_sc));
                sk.add_css_class("sadeem-muted-note");
                row.append(&si);
                row.append(&sl);
                row.append(&sk);
                sb.set_child(Some(&row));
                pbox.append(&sb);
                sibling_menu_items.push((sib, sb, pop.clone()));
            }
            pop.set_child(Some(&pbox));
            Some(pop)
        } else {
            None
        };

        tool_rail.append(&tb);
        rail_slots.push(RailSlot {
            tools,
            active_tool: Rc::new(std::cell::Cell::new(primary)),
            btn: tb,
            icon: ic,
            popover,
        });
    }
    let rail_slots_rc = Rc::new(rail_slots);

    // Bottom of Tool Rail: overlapping Foreground/Background color wells + Palette Popover + Swap
    let rail_color_sep = GtkBox::new(Orientation::Horizontal, 0);
    rail_color_sep.add_css_class("sadeem-rail-sep");
    tool_rail.append(&rail_color_sep);

    let fg_color_cell = Rc::new(std::cell::Cell::new(Rgba::BLACK));
    let bg_color_cell = Rc::new(std::cell::Cell::new(Rgba::WHITE));

    let wells_box = GtkBox::new(Orientation::Vertical, 4);
    wells_box.set_halign(Align::Center);
    wells_box.set_margin_top(2);

    let make_swatch_da = |col_cell: Rc<std::cell::Cell<Rgba>>| -> DrawingArea {
        let da = DrawingArea::new();
        da.set_content_width(20);
        da.set_content_height(20);
        da.set_draw_func(move |_, cr, w, h| {
            let c = col_cell.get();
            cr.set_source_rgba(
                c.r as f64 / 255.0,
                c.g as f64 / 255.0,
                c.b as f64 / 255.0,
                c.a as f64 / 255.0,
            );
            cr.rectangle(0.0, 0.0, w as f64, h as f64);
            let _ = cr.fill();
        });
        da
    };

    let fg_da = make_swatch_da(fg_color_cell.clone());
    let bg_da = make_swatch_da(bg_color_cell.clone());

    let btn_fg_well = Button::new();
    btn_fg_well.set_child(Some(&fg_da));
    btn_fg_well.add_css_class("sadeem-color-well");
    btn_fg_well.add_css_class("sadeem-color-well-active");
    btn_fg_well.set_tooltip_text(Some(tr(StrKey::Color1)));
    btn_fg_well.set_overflow(gtk4::Overflow::Hidden);
    btn_fg_well.set_halign(Align::Start);
    btn_fg_well.set_valign(Align::Start);
    btn_fg_well.set_size_request(24, 24);

    let btn_bg_well = Button::new();
    btn_bg_well.set_child(Some(&bg_da));
    btn_bg_well.add_css_class("sadeem-color-well");
    btn_bg_well.set_tooltip_text(Some(tr(StrKey::Color2)));
    btn_bg_well.set_overflow(gtk4::Overflow::Hidden);
    btn_bg_well.set_halign(Align::End);
    btn_bg_well.set_valign(Align::End);
    btn_bg_well.set_size_request(24, 24);

    let wells_overlap = Overlay::new();
    wells_overlap.set_size_request(36, 40);
    wells_overlap.set_halign(Align::Center);
    let wells_spacer = GtkBox::new(Orientation::Horizontal, 0);
    wells_spacer.set_size_request(36, 40);
    wells_overlap.set_child(Some(&wells_spacer));
    wells_overlap.add_overlay(&btn_bg_well);
    wells_overlap.add_overlay(&btn_fg_well);

    // Popover Color Palette emerging from the color well (5-col swatches + HEX + Full RGBA Picker)
    let palette_popover = Popover::new();
    palette_popover.set_parent(&btn_fg_well);
    palette_popover.set_position(if is_rtl() {
        gtk4::PositionType::Left
    } else {
        gtk4::PositionType::Right
    });
    let pal_pop_box = GtkBox::new(Orientation::Vertical, 8);
    pal_pop_box.set_size_request(196, -1);

    let pal_flow = FlowBox::new();
    pal_flow.set_max_children_per_line(5);
    pal_flow.set_min_children_per_line(5);
    pal_flow.set_selection_mode(SelectionMode::None);
    pal_flow.set_row_spacing(6);
    pal_flow.set_column_spacing(6);
    pal_flow.set_halign(Align::Center);

    let mut swatch_buttons: Vec<(Rgba, Button)> = Vec::new();
    for &swatch_col in DEFAULT_PALETTE {
        let sb = Button::new();
        sb.add_css_class("sadeem-swatch-btn");
        sb.set_tooltip_text(Some(&swatch_col.to_hex()));
        sb.set_overflow(gtk4::Overflow::Hidden);
        let sda = DrawingArea::new();
        sda.set_content_width(28);
        sda.set_content_height(28);
        sda.set_draw_func(move |_, cr, w, h| {
            cr.set_source_rgba(
                swatch_col.r as f64 / 255.0,
                swatch_col.g as f64 / 255.0,
                swatch_col.b as f64 / 255.0,
                swatch_col.a as f64 / 255.0,
            );
            cr.rectangle(0.0, 0.0, w as f64, h as f64);
            let _ = cr.fill();
        });
        sb.set_child(Some(&sda));
        pal_flow.append(&sb);
        swatch_buttons.push((swatch_col, sb));
    }

    let hex_row = GtkBox::new(Orientation::Horizontal, 6);
    let hex_entry = Entry::new();
    hex_entry.set_text("#000000");
    hex_entry.set_hexpand(true);
    hex_entry.set_direction(gtk4::TextDirection::Ltr);
    hex_entry.add_css_class("sadeem-tabular");
    let cd1 = ColorDialog::new();
    cd1.set_with_alpha(true);
    let color1_btn = ColorDialogButton::new(Some(cd1));
    color1_btn.set_rgba(&rgba_to_gdk(Rgba::BLACK));
    color1_btn.set_tooltip_text(Some(tr(StrKey::Color1)));
    let cd2 = ColorDialog::new();
    cd2.set_with_alpha(true);
    let color2_btn = ColorDialogButton::new(Some(cd2));
    color2_btn.set_rgba(&rgba_to_gdk(Rgba::WHITE));
    color2_btn.set_tooltip_text(Some(tr(StrKey::Color2)));

    hex_row.append(&hex_entry);
    hex_row.append(&color1_btn);
    hex_row.append(&color2_btn);

    pal_pop_box.append(&pal_flow);
    pal_pop_box.append(&hex_row);
    palette_popover.set_child(Some(&pal_pop_box));

    let swap_ic = Image::from_icon_name("object-flip-horizontal-symbolic");
    swap_ic.set_pixel_size(14);
    let btn_swap = Button::new();
    btn_swap.set_child(Some(&swap_ic));
    btn_swap.set_tooltip_text(Some(&format!("{} (X)", tr(StrKey::SwapColors))));
    btn_swap.add_css_class("sadeem-swap-btn");

    wells_box.append(&wells_overlap);
    wells_box.append(&btn_swap);
    tool_rail.append(&wells_box);

    // ---- Floating Inspector Island (288px, Layers + AI tabs, 8 inline Adjustments + Live FX, DESIGN.md §7) ----
    let inspector_outer = GtkBox::new(Orientation::Vertical, 0);
    inspector_outer.add_css_class("sadeem-inspector-outer");
    inspector_outer.set_margin_top(8);
    inspector_outer.set_margin_bottom(8);
    inspector_outer.set_margin_start(8);
    inspector_outer.set_margin_end(8);

    let layers_panel = GtkBox::new(Orientation::Vertical, 8);
    layers_panel.add_css_class("sadeem-inspector");
    layers_panel.set_vexpand(true);
    inspector_outer.append(&layers_panel);

    // Top 2-tab segmented switcher: "Layers" | "AI"
    let (insp_seg_box, insp_seg_btns) = make_seg(&[tr(StrKey::Layers), tr(StrKey::InspectorAi)]);
    insp_seg_box.set_homogeneous(true);
    for b in &insp_seg_btns {
        b.set_hexpand(true);
    }
    layers_panel.append(&insp_seg_box);

    let inspector_stack = Stack::new();
    inspector_stack.set_vexpand(true);
    inspector_stack.set_transition_type(StackTransitionType::Crossfade);
    inspector_stack.set_transition_duration(180);
    layers_panel.append(&inspector_stack);

    // === Tab 1: LAYERS ===
    let layers_tab_box = GtkBox::new(Orientation::Vertical, 8);
    layers_tab_box.set_vexpand(true);

    // Row 1: Blend mode dropdown + Layer Opacity ValueBar
    let blend_op_row = GtkBox::new(Orientation::Horizontal, 6);
    blend_op_row.set_vexpand(false);
    blend_op_row.set_valign(Align::Start);
    let blend_labels: Vec<&str> = BlendMode::ALL.iter().map(|&m| blend_name(m)).collect();
    let blend_dd = DropDown::new(Some(StringList::new(&blend_labels)), gtk4::Expression::NONE);
    blend_dd.set_size_request(92, 28);
    blend_dd.set_valign(Align::Center);
    let vb_layer_op = ValueBar::new(tr(StrKey::LayerOpacity), 0.0, 100.0, 1.0, 100.0, 0, "%");
    vb_layer_op.root.set_hexpand(true);
    vb_layer_op.root.set_vexpand(false);
    vb_layer_op.root.set_valign(Align::Center);
    blend_op_row.append(&blend_dd);
    blend_op_row.append(&vb_layer_op.root);
    layers_tab_box.append(&blend_op_row);

    // Mask hint label (visible when painting on mask)
    let lbl_mask_hint = Label::new(Some(tr(StrKey::EditingMaskHint)));
    lbl_mask_hint.add_css_class("sadeem-dim-text");
    lbl_mask_hint.set_wrap(true);
    lbl_mask_hint.set_xalign(0.0);
    lbl_mask_hint.set_visible(false);
    layers_tab_box.append(&lbl_mask_hint);

    // Scrollable Layer List (sized to content up to ~4 rows, then scrolls so controls & all 8 adjustment sliders fit)
    let layers_list_box = GtkBox::new(Orientation::Vertical, 2);
    let layers_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .propagate_natural_width(false)
        .propagate_natural_height(true)
        .max_content_height(192)
        .vexpand(false)
        .child(&layers_list_box)
        .build();
    layers_tab_box.append(&layers_scroll);

    // 6 Layer Action Buttons: Add, Adjustment, Mask, FX, Duplicate, Delete
    let layers_actions_row = GtkBox::new(Orientation::Horizontal, 2);
    layers_actions_row.set_homogeneous(true);
    let btn_add_layer = Button::from_icon_name("list-add-symbolic");
    btn_add_layer.set_tooltip_text(Some(tr(StrKey::AddLayer)));
    btn_add_layer.add_css_class("sadeem-ghost-btn");
    let btn_add_adj = Button::from_icon_name(ICON_ADJUSTMENT);
    btn_add_adj.set_tooltip_text(Some(tr(StrKey::AddAdjustmentLayer)));
    btn_add_adj.add_css_class("sadeem-ghost-btn");
    let btn_add_mask = Button::from_icon_name(ICON_MASK);
    btn_add_mask.set_tooltip_text(Some(tr(StrKey::AddMask)));
    btn_add_mask.add_css_class("sadeem-ghost-btn");
    let btn_fx = Button::from_icon_name(ICON_FX);
    btn_fx.set_tooltip_text(Some(tr(StrKey::LayerEffects)));
    btn_fx.add_css_class("sadeem-ghost-btn");
    let btn_dup_layer = Button::from_icon_name("edit-copy-symbolic");
    btn_dup_layer.set_tooltip_text(Some(tr(StrKey::DuplicateLayer)));
    btn_dup_layer.add_css_class("sadeem-ghost-btn");
    let btn_del_layer = Button::from_icon_name("user-trash-symbolic");
    btn_del_layer.set_tooltip_text(Some(tr(StrKey::DeleteLayer)));
    btn_del_layer.add_css_class("sadeem-ghost-btn");
    for b in [
        &btn_add_layer,
        &btn_add_adj,
        &btn_add_mask,
        &btn_fx,
        &btn_dup_layer,
        &btn_del_layer,
    ] {
        layers_actions_row.append(b);
    }
    layers_tab_box.append(&layers_actions_row);

    let prop_sep = GtkBox::new(Orientation::Horizontal, 0);
    prop_sep.add_css_class("sadeem-rail-sep");
    layers_tab_box.append(&prop_sep);

    // Inline Contextual Properties Stack (scrollable: 8 Adjustment ValueBars OR Live Layer FX)
    let props_stack = Stack::new();
    props_stack.set_vhomogeneous(false);
    props_stack.set_transition_type(StackTransitionType::Crossfade);
    props_stack.set_transition_duration(160);

    // --- Properties Page A: 8 Adjustment Layer ValueBars + Reset ---
    let adj_props_box = GtkBox::new(Orientation::Vertical, 4);
    let adj_hdr = GtkBox::new(Orientation::Horizontal, 6);
    let lbl_adj_title = Label::new(Some(tr(StrKey::LightingAndColor)));
    lbl_adj_title.set_xalign(0.0);
    lbl_adj_title.set_hexpand(true);
    lbl_adj_title.add_css_class("heading");
    let btn_adj_reset = Button::with_label(tr(StrKey::ResetAll));
    btn_adj_reset.add_css_class("sadeem-reset-link");
    adj_hdr.append(&lbl_adj_title);
    adj_hdr.append(&btn_adj_reset);
    adj_props_box.append(&adj_hdr);

    let vb_adj_exp = ValueBar::new(tr(StrKey::Exposure), -2.0, 2.0, 0.05, 0.0, 2, "");
    let vb_adj_bri = ValueBar::new(tr(StrKey::Brightness), -100.0, 100.0, 1.0, 0.0, 0, "");
    let vb_adj_con = ValueBar::new(tr(StrKey::Contrast), -80.0, 120.0, 1.0, 0.0, 0, "");
    let vb_adj_sat = ValueBar::new(tr(StrKey::Saturation), -100.0, 120.0, 1.0, 0.0, 0, "");
    let vb_adj_wrm = ValueBar::new(tr(StrKey::Warmth), -100.0, 100.0, 1.0, 0.0, 0, "");
    let vb_adj_sha = ValueBar::new(tr(StrKey::Shadows), -100.0, 100.0, 1.0, 0.0, 0, "");
    let vb_adj_hig = ValueBar::new(tr(StrKey::Highlights), -100.0, 100.0, 1.0, 0.0, 0, "");
    let vb_adj_vig = ValueBar::new(tr(StrKey::Vignette), 0.0, 100.0, 1.0, 0.0, 0, "");
    for vb in [
        &vb_adj_exp,
        &vb_adj_bri,
        &vb_adj_con,
        &vb_adj_sat,
        &vb_adj_wrm,
        &vb_adj_sha,
        &vb_adj_hig,
        &vb_adj_vig,
    ] {
        adj_props_box.append(&vb.root);
    }
    props_stack.add_named(&adj_props_box, Some("adj"));

    // --- Properties Page B: Live Layer FX (Drop Shadow, Outer Glow, Outer Stroke) ---
    let fx_props_box = GtkBox::new(Orientation::Vertical, 6);
    let fx_hdr = GtkBox::new(Orientation::Horizontal, 6);
    let lbl_fx_title = Label::new(Some(tr(StrKey::LayerEffects)));
    lbl_fx_title.set_xalign(0.0);
    lbl_fx_title.set_hexpand(true);
    lbl_fx_title.add_css_class("heading");
    let btn_fx_reset = Button::with_label(tr(StrKey::ResetAll));
    btn_fx_reset.add_css_class("sadeem-reset-link");
    fx_hdr.append(&lbl_fx_title);
    fx_hdr.append(&btn_fx_reset);
    fx_props_box.append(&fx_hdr);

    let make_fx_color_btn = |initial: Rgba| -> ColorDialogButton {
        let cd = ColorDialog::new();
        cd.set_with_alpha(true);
        let b = ColorDialogButton::new(Some(cd));
        b.set_rgba(&rgba_to_gdk(initial));
        b
    };

    // Row 1: Drop Shadow (blur 0..24 + color)
    let fx_sh_card = GtkBox::new(Orientation::Vertical, 6);
    fx_sh_card.add_css_class("sadeem-fx-row");
    let fx_sh_top = GtkBox::new(Orientation::Horizontal, 6);
    let lbl_fx_sh = Label::new(Some(tr(StrKey::DropShadow)));
    lbl_fx_sh.set_xalign(0.0);
    lbl_fx_sh.set_hexpand(true);
    let col_fx_sh = make_fx_color_btn(Rgba::BLACK);
    let sw_fx_sh = Switch::builder().valign(Align::Center).build();
    fx_sh_top.append(&lbl_fx_sh);
    fx_sh_top.append(&col_fx_sh);
    fx_sh_top.append(&sw_fx_sh);
    let vb_fx_sh = ValueBar::new(tr(StrKey::GaussianBlur), 0.0, 24.0, 1.0, 8.0, 0, " px");
    vb_fx_sh.root.set_visible(false);
    fx_sh_card.append(&fx_sh_top);
    fx_sh_card.append(&vb_fx_sh.root);

    // Row 2: Outer Glow (radius 1..28 + color)
    let fx_gl_card = GtkBox::new(Orientation::Vertical, 6);
    fx_gl_card.add_css_class("sadeem-fx-row");
    let fx_gl_top = GtkBox::new(Orientation::Horizontal, 6);
    let lbl_fx_gl = Label::new(Some(tr(StrKey::OuterGlow)));
    lbl_fx_gl.set_xalign(0.0);
    lbl_fx_gl.set_hexpand(true);
    let col_fx_gl = make_fx_color_btn(Rgba::rgb(255, 224, 130));
    let sw_fx_gl = Switch::builder().valign(Align::Center).build();
    fx_gl_top.append(&lbl_fx_gl);
    fx_gl_top.append(&col_fx_gl);
    fx_gl_top.append(&sw_fx_gl);
    let vb_fx_gl = ValueBar::new(tr(StrKey::Size), 1.0, 28.0, 1.0, 10.0, 0, " px");
    vb_fx_gl.root.set_visible(false);
    fx_gl_card.append(&fx_gl_top);
    fx_gl_card.append(&vb_fx_gl.root);

    // Row 3: Outer Stroke (width 1..20 + color)
    let fx_st_card = GtkBox::new(Orientation::Vertical, 6);
    fx_st_card.add_css_class("sadeem-fx-row");
    let fx_st_top = GtkBox::new(Orientation::Horizontal, 6);
    let lbl_fx_st = Label::new(Some(tr(StrKey::OuterStroke)));
    lbl_fx_st.set_xalign(0.0);
    lbl_fx_st.set_hexpand(true);
    let col_fx_st = make_fx_color_btn(Rgba::SADEEM_BURGUNDY);
    let sw_fx_st = Switch::builder().valign(Align::Center).build();
    fx_st_top.append(&lbl_fx_st);
    fx_st_top.append(&col_fx_st);
    fx_st_top.append(&sw_fx_st);
    let vb_fx_st = ValueBar::new(tr(StrKey::Size), 1.0, 20.0, 1.0, 3.0, 0, " px");
    vb_fx_st.root.set_visible(false);
    fx_st_card.append(&fx_st_top);
    fx_st_card.append(&vb_fx_st.root);

    fx_props_box.append(&fx_sh_card);
    fx_props_box.append(&fx_gl_card);
    fx_props_box.append(&fx_st_card);
    props_stack.add_named(&fx_props_box, Some("fx"));
    props_stack.set_visible_child_name("fx");

    let props_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .propagate_natural_width(false)
        .min_content_height(96)
        .vexpand(true)
        .child(&props_stack)
        .build();
    layers_tab_box.append(&props_scroll);

    inspector_stack.add_named(&layers_tab_box, Some("layers"));

    // === Tab 2: AI Studio (5 Cards with model install status, download size, local privacy note, DESIGN.md §7) ===
    let ai_tab_box = GtkBox::new(Orientation::Vertical, 8);
    ai_tab_box.set_margin_top(2);
    ai_tab_box.set_margin_bottom(4);

    let make_ai_card = |icon_name: &str, title: &str, desc: &str| -> (GtkBox, Label, Button) {
        let card = GtkBox::new(Orientation::Vertical, 6);
        card.add_css_class("sadeem-ai-card");

        let top = GtkBox::new(Orientation::Horizontal, 6);
        let ic = Image::from_icon_name(icon_name);
        ic.set_pixel_size(16);
        let lbl_t = Label::new(Some(title));
        lbl_t.set_xalign(0.0);
        lbl_t.set_hexpand(true);
        lbl_t.set_wrap(true);
        lbl_t.add_css_class("heading");
        let lbl_size = Label::new(Some(""));
        lbl_size.add_css_class("sadeem-layer-tag");
        lbl_size.set_direction(gtk4::TextDirection::Ltr);
        lbl_size.set_visible(false);
        top.append(&ic);
        top.append(&lbl_t);
        top.append(&lbl_size);

        let lbl_d = Label::new(Some(desc));
        lbl_d.set_xalign(0.0);
        lbl_d.set_wrap(true);
        lbl_d.add_css_class("sadeem-dim-text");

        let btn = Button::new();
        btn.add_css_class("sadeem-secondary-btn");
        btn.set_halign(Align::Start);

        card.append(&top);
        card.append(&lbl_d);
        card.append(&btn);
        (card, lbl_size, btn)
    };

    let (card_bg, lbl_bg_sz, btn_ai_card_bg) =
        make_ai_card(ICON_AI_STUDIO, tr(StrKey::AiBgTitle), tr(StrKey::AiBgDesc));
    let (card_erase, lbl_erase_sz, btn_ai_card_erase) = make_ai_card(
        ICON_MAGIC_ERASER,
        tr(StrKey::ToolMagicEraser),
        tr(StrKey::AiMagicEraseHint),
    );
    let (card_sam, lbl_sam_sz, btn_ai_card_sam) = make_ai_card(
        ICON_SMART_SELECT,
        tr(StrKey::ToolSmartSelect),
        tr(StrKey::AiSmartSelectHint),
    );
    let (card_up, lbl_up_sz, btn_ai_card_up) = make_ai_card(
        "view-fullscreen-symbolic",
        tr(StrKey::AiUpscaleTitle),
        tr(StrKey::AiUpscaleDesc),
    );
    let (card_bokeh, lbl_bokeh_sz, btn_ai_card_bokeh) = make_ai_card(
        ICON_BLUR_DROP,
        tr(StrKey::AiBokehTitle),
        tr(StrKey::AiBokehDesc),
    );

    ai_tab_box.append(&card_bg);
    ai_tab_box.append(&card_erase);
    ai_tab_box.append(&card_sam);
    ai_tab_box.append(&card_up);
    ai_tab_box.append(&card_bokeh);

    let lbl_ai_local = Label::new(Some(tr(StrKey::AiLocalNote)));
    lbl_ai_local.add_css_class("sadeem-muted-note");
    lbl_ai_local.set_wrap(true);
    lbl_ai_local.set_xalign(0.0);
    lbl_ai_local.set_margin_top(4);
    lbl_ai_local.set_margin_start(4);
    lbl_ai_local.set_margin_end(4);
    ai_tab_box.append(&lbl_ai_local);

    let ai_card_buttons: Rc<Vec<Button>> = Rc::new(vec![
        btn_ai_card_bg.clone(),
        btn_ai_card_erase.clone(),
        btn_ai_card_sam.clone(),
        btn_ai_card_up.clone(),
        btn_ai_card_bokeh.clone(),
    ]);

    let refresh_ai_cards: Rc<dyn Fn()> = {
        let b_bg = btn_ai_card_bg.clone();
        let s_bg = lbl_bg_sz.clone();
        let b_er = btn_ai_card_erase.clone();
        let s_er = lbl_erase_sz.clone();
        let b_sm = btn_ai_card_sam.clone();
        let s_sm = lbl_sam_sz.clone();
        let b_up = btn_ai_card_up.clone();
        let s_up = lbl_up_sz.clone();
        let b_bk = btn_ai_card_bokeh.clone();
        let s_bk = lbl_bokeh_sz.clone();
        Rc::new(move || {
            let set_card = |installed: bool, size: &str, ready_verb: &str, btn: &Button, sz_lbl: &Label| {
                if installed {
                    sz_lbl.set_visible(false);
                    btn.set_label(ready_verb);
                } else {
                    sz_lbl.set_text(size);
                    sz_lbl.set_visible(true);
                    btn.set_label(tr(StrKey::AiDownloadAndRun));
                }
            };
            set_card(resolve_best_bg_model().is_some(), "85 MB", tr(StrKey::AiRun), &b_bg, &s_bg);
            set_card(
                resolve_installed_model(AiBgModel::LamaInpaint).is_some(),
                "88 MB",
                tr(StrKey::AiStart),
                &b_er,
                &s_er,
            );
            set_card(
                resolve_installed_model(AiBgModel::MobileSamEncoder).is_some()
                    && resolve_installed_model(AiBgModel::MobileSamDecoder).is_some(),
                "43 MB",
                tr(StrKey::AiStart),
                &b_sm,
                &s_sm,
            );
            set_card(
                resolve_installed_model(AiBgModel::RealEsrganX4).is_some(),
                "4.7 MB",
                tr(StrKey::AiUpscaleVerb),
                &b_up,
                &s_up,
            );
            set_card(
                resolve_installed_model(AiBgModel::DepthAnythingV2).is_some(),
                "26 MB",
                tr(StrKey::AiAdjust),
                &b_bk,
                &s_bk,
            );
        })
    };
    refresh_ai_cards();

    let ai_tab_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .propagate_natural_width(false)
        .vexpand(true)
        .child(&ai_tab_box)
        .build();
    inspector_stack.add_named(&ai_tab_scroll, Some("ai"));
    inspector_stack.set_visible_child_name("layers");

    // Canvas overlay hosts the morphing Tongue at top-center & Status Capsule at bottom-center
    // Reserve the Tool Rail's start-edge width so both float centered on the exact image axis (RTL & LTR)
    let canvas_overlay = Overlay::new();
    canvas_overlay.set_child(Some(&tab_view));
    tongue.root.set_margin_start(56);
    canvas_overlay.add_overlay(&tongue.root);

    let done_rev = Rc::new(std::cell::Cell::new(0u64));
    let show_tongue_notice: Rc<dyn Fn(&str, bool, bool)> = {
        let tg = tongue.clone();
        let lbl = done_msg_lbl.clone();
        let b_undo_d = btn_done_undo.clone();
        let b_cls_d = btn_done_close.clone();
        let rev = done_rev.clone();
        Rc::new(move |msg: &str, show_undo: bool, persistent_error: bool| {
            let my_rev = rev.get().wrapping_add(1);
            rev.set(my_rev);
            lbl.set_text(msg);
            b_undo_d.set_visible(show_undo);
            b_cls_d.set_visible(persistent_error);
            tg.show_mode("done");
            if !persistent_error {
                let tg_t = tg.clone();
                let rev_t = rev.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(4000), move || {
                    if rev_t.get() == my_rev
                        && tg_t.mode_stack.visible_child_name().as_deref() == Some("done")
                    {
                        tg_t.show_mode("tools");
                    }
                });
            }
        })
    };

    let ai_cancel_flag: Rc<RefCell<Option<Arc<AtomicBool>>>> = Rc::new(RefCell::new(None));

    let set_ai_progress: Rc<dyn Fn(&str, Option<f64>)> = {
        let tg = tongue.clone();
        let spin = ai_spinner.clone();
        let lbl = ai_busy_lbl.clone();
        let pbar = ai_progress_bar.clone();
        let plbl = ai_pct_lbl.clone();
        let cards = ai_card_buttons.clone();
        Rc::new(move |text: &str, frac: Option<f64>| {
            for b in cards.iter() {
                b.set_sensitive(false);
            }
            lbl.set_text(text);
            if let Some(f) = frac {
                let c = f.clamp(0.0, 1.0);
                spin.stop();
                spin.set_visible(false);
                pbar.set_visible(true);
                pbar.set_fraction(c);
                plbl.set_text(&format!("{}%", (c * 100.0).round() as i32));
                plbl.set_visible(true);
            } else {
                pbar.set_visible(false);
                plbl.set_visible(false);
                spin.set_visible(true);
                spin.start();
            }
            tg.show_mode("ai");
        })
    };

    let set_ai_busy: Rc<dyn Fn(Option<&str>)> = {
        let tg = tongue.clone();
        let spin = ai_spinner.clone();
        let lbl = ai_busy_lbl.clone();
        let pbar = ai_progress_bar.clone();
        let plbl = ai_pct_lbl.clone();
        let notice = show_tongue_notice.clone();
        let cards = ai_card_buttons.clone();
        let was_busy = Rc::new(std::cell::Cell::new(false));
        Rc::new(move |msg| {
            if let Some(text) = msg {
                was_busy.set(true);
                for b in cards.iter() {
                    b.set_sensitive(false);
                }
                pbar.set_visible(false);
                plbl.set_visible(false);
                spin.set_visible(true);
                lbl.set_text(text);
                spin.start();
                tg.show_mode("ai");
            } else {
                spin.stop();
                pbar.set_visible(false);
                plbl.set_visible(false);
                for b in cards.iter() {
                    b.set_sensitive(true);
                }
                if was_busy.replace(false) {
                    notice(tr(StrKey::AiDoneMask), true, false);
                } else {
                    tg.show_mode("tools");
                }
            }
        })
    };

    let split_view = adw::OverlaySplitView::new();
    split_view.add_css_class("sadeem-split-view");
    split_view.set_hexpand(true);
    split_view.set_vexpand(true);
    split_view.set_sidebar_position(gtk4::PackType::End);
    split_view.set_min_sidebar_width(304.0);
    split_view.set_max_sidebar_width(304.0);
    split_view.set_show_sidebar(true);
    split_view.set_content(Some(&canvas_overlay));
    split_view.set_sidebar(Some(&inspector_outer));

    let tool_rail_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .propagate_natural_width(true)
        .propagate_natural_height(false)
        .halign(Align::Start)
        .valign(Align::Fill)
        .margin_start(8)
        .margin_top(8)
        .margin_bottom(8)
        .child(&tool_rail)
        .build();
    canvas_overlay.add_overlay(&tool_rail_scroll);

    workspace.append(&split_view);
    root_box.append(&workspace);

    // ---- Floating Status Capsule (height 36px, DESIGN.md §8) ----
    let status_capsule = GtkBox::new(Orientation::Horizontal, 6);
    status_capsule.add_css_class("sadeem-status-capsule");
    status_capsule.set_halign(Align::Center);
    status_capsule.set_valign(Align::End);
    status_capsule.set_margin_start(56);
    status_capsule.set_margin_bottom(12);

    let lbl_cursor = Label::new(Some("0, 0"));
    lbl_cursor.add_css_class("sadeem-status-dim");
    lbl_cursor.set_direction(gtk4::TextDirection::Ltr);

    let lbl_dims = Label::new(Some("1280 × 720"));
    lbl_dims.add_css_class("sadeem-status-dim");
    lbl_dims.set_direction(gtk4::TextDirection::Ltr);

    let lbl_sel = Label::new(Some(""));
    lbl_sel.add_css_class("sadeem-status-dim");
    lbl_sel.set_direction(gtk4::TextDirection::Ltr);
    lbl_sel.set_visible(false);

    let st_sep = GtkBox::new(Orientation::Vertical, 0);
    st_sep.add_css_class("sadeem-status-sep");
    st_sep.set_valign(Align::Center);

    let btn_zoom_out = Button::with_label("−");
    btn_zoom_out.add_css_class("sadeem-status-btn");
    btn_zoom_out.set_tooltip_text(Some("Ctrl+-"));

    let zoom_entry = Entry::new();
    zoom_entry.set_text("100%");
    zoom_entry.add_css_class("sadeem-zoom-entry");
    zoom_entry.set_width_chars(5);
    zoom_entry.set_max_width_chars(6);
    gtk4::prelude::EditableExt::set_alignment(&zoom_entry, 0.5);
    zoom_entry.set_direction(gtk4::TextDirection::Ltr);

    let btn_zoom_in = Button::with_label("+");
    btn_zoom_in.add_css_class("sadeem-status-btn");
    btn_zoom_in.set_tooltip_text(Some("Ctrl++"));

    let btn_zoom_fit = Button::with_label(tr(StrKey::FitWindow));
    btn_zoom_fit.add_css_class("sadeem-status-btn");

    status_capsule.append(&lbl_dims);
    status_capsule.append(&lbl_sel);
    status_capsule.append(&lbl_cursor);
    status_capsule.append(&st_sep);
    status_capsule.append(&btn_zoom_out);
    status_capsule.append(&zoom_entry);
    status_capsule.append(&btn_zoom_in);
    status_capsule.append(&btn_zoom_fit);
    canvas_overlay.add_overlay(&status_capsule);

    // Zero-timer native AdwBreakpoints (Libadwaita applies the LAST matching breakpoint, so widest first!)
    {
        // <= 1100px: collapse Inspector into overlay drawer
        let bp_1100 = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            1100.0,
            adw::LengthUnit::Px,
        ));
        bp_1100.add_setter(&split_view, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(bp_1100);

        // <= 900px: ALSO collapse 7 inline menus into single menu button + hide AI label + compact tab strip
        let bp_900 = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            900.0,
            adw::LengthUnit::Px,
        ));
        bp_900.add_setter(&split_view, "collapsed", Some(&true.to_value()));
        bp_900.add_setter(&inline_menus_box, "visible", Some(&false.to_value()));
        bp_900.add_setter(&compact_menu_btn, "visible", Some(&true.to_value()));
        bp_900.add_setter(&ai_hdr_lbl, "visible", Some(&false.to_value()));
        bp_900.add_setter(&app_icon, "visible", Some(&false.to_value()));
        bp_900.add_setter(&tab_strip_scroll, "min-content-width", Some(&44i32.to_value()));
        bp_900.add_setter(&lbl_cursor, "visible", Some(&false.to_value()));
        window.add_breakpoint(bp_900);
    }

    toast_overlay.set_child(Some(&root_box));
    window.set_content(Some(&toast_overlay));

    // ---- Multi-Tab Registry ----
    let tabs: Rc<RefCell<HashMap<usize, TabDoc>>> = Rc::new(RefCell::new(HashMap::new()));
    let active_tab = {
        let tv = tab_view.clone();
        let tb = tabs.clone();
        Rc::new(move || -> Option<(Rc<RefCell<AppState>>, DrawingArea, adw::TabPage)> {
            let page = tv.selected_page()?;
            let key = page.as_ptr() as usize;
            let map = tb.borrow();
            let td = map.get(&key)?;
            Some((td.state.clone(), td.canvas.clone(), td.page.clone()))
        })
    };

    let syncing_ui = Rc::new(RefCell::new(false));
    let sync_ui_slot: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let call_sync = {
        let slot = sync_ui_slot.clone();
        Rc::new(move || {
            if let Some(ref f) = *slot.borrow() {
                f();
            }
        })
    };

    // Build real sync_ui closure
    let sync_ui: Rc<dyn Fn()> = {
        let get_tab = active_tab.clone();
        let syncing = syncing_ui.clone();
        let win_c = window.clone();
        let b_undo = btn_undo.clone();
        let b_redo = btn_redo.clone();
        let c1_btn = color1_btn.clone();
        let c2_btn = color2_btn.clone();
        let fg_cell_s = fg_color_cell.clone();
        let bg_cell_s = bg_color_cell.clone();
        let fg_da_s = fg_da.clone();
        let bg_da_s = bg_da.clone();
        let hex_e_s = hex_entry.clone();
        let fg_well_s = btn_fg_well.clone();
        let bg_well_s = btn_bg_well.clone();
        let l_cur = lbl_cursor.clone();
        let l_dim = lbl_dims.clone();
        let l_sel = lbl_sel.clone();
        let z_entry = zoom_entry.clone();
        let l_box = layers_list_box.clone();
        let lop_vb = vb_layer_op.clone();
        let b_dd = blend_dd.clone();
        let b_fx_btn = btn_fx.clone();
        let p_stack = props_stack.clone();
        let l_adj_title = lbl_adj_title.clone();
        let vb_exp_s = vb_adj_exp.clone();
        let vb_bri_s = vb_adj_bri.clone();
        let vb_con_s = vb_adj_con.clone();
        let vb_sat_s = vb_adj_sat.clone();
        let vb_wrm_s = vb_adj_wrm.clone();
        let vb_sha_s = vb_adj_sha.clone();
        let vb_hig_s = vb_adj_hig.clone();
        let vb_vig_s = vb_adj_vig.clone();
        let sw_sh_s = sw_fx_sh.clone();
        let vb_sh_s = vb_fx_sh.clone();
        let col_sh_s = col_fx_sh.clone();
        let sw_gl_s = sw_fx_gl.clone();
        let vb_gl_s = vb_fx_gl.clone();
        let col_gl_s = col_fx_gl.clone();
        let sw_st_s = sw_fx_st.clone();
        let vb_st_s = vb_fx_st.clone();
        let col_st_s = col_fx_st.clone();
        let l_mask_hint = lbl_mask_hint.clone();
        let tg_sync = tongue.clone();
        let lbl_move_d = lbl_move_dims.clone();
        let crop_seg_c = crop_seg_btns.clone();
        let btn_crop_c = btn_apply_crop.clone();
        let btn_crop_can_c = btn_crop_cancel.clone();
        let sel_seg_c = sel_seg_btns.clone();
        let vb_wand_tol_c = vb_wand_tol.clone();
        let lbl_smart_h_c = lbl_smart_hint.clone();
        let chk_ts_c = chk_trans_sel.clone();
        let btn_sel_msk_c = btn_sel_mask.clone();
        let btn_desel_c = btn_deselect.clone();
        let btn_sel_inv_c = btn_sel_invert.clone();
        let btn_sel_lay_c = btn_sel_to_layer.clone();
        let btn_sel_crp_c = btn_sel_crop.clone();
        let btn_sel_ai_c = btn_sel_ai_erase.clone();
        let brush_picker_c = brush_picker_btn.clone();
        let brush_tiles_c = brush_tile_btns.clone();
        let vb_brush_sz_c = vb_brush_size.clone();
        let vb_brush_op_c = vb_brush_op.clone();
        let eraser_seg_c = eraser_seg_btns.clone();
        let vb_eraser_sz_c = vb_eraser_size.clone();
        let vb_eraser_op_c = vb_eraser_op.clone();
        let btn_me_apply_c = btn_ai_erase_apply.clone();
        let btn_me_clear_c = btn_ai_erase_clear.clone();
        let blur_seg_c = blur_seg_btns.clone();
        let vb_blur_sz_c = vb_blur_size.clone();
        let vb_blur_str_c = vb_blur_str.clone();
        let fill_seg_c = fill_seg_btns.clone();
        let vb_fill_tol_c = vb_fill_tol.clone();
        let grad_seg_box_c = grad_seg_box.clone();
        let grad_seg_c = grad_seg_btns.clone();
        let vb_font_sz_c = vb_font_size.clone();
        let shape_picker_c = shape_picker_btn.clone();
        let shape_mode_btns_c = shape_mode_btns.clone();
        let vb_shape_sz_c = vb_shape_size.clone();
        let outline_style_c = outline_style_dd.clone();
        let btn_cs_c = btn_commit_shape.clone();
        let btn_sh_can_c = btn_shape_cancel.clone();
        let lbl_step_n_c = lbl_step_next.clone();
        let vb_step_sz_c = vb_step_size.clone();
        let lbl_drop_hex_c = lbl_drop_hex.clone();
        let tv_tabs = tab_view.clone();
        let t_strip = tab_strip.clone();
        let rslots_sync = rail_slots_rc.clone();
        let call_sync_c = call_sync.clone();
        let last_tabs_sig: Rc<RefCell<Vec<(usize, String, bool, bool)>>> = Rc::new(RefCell::new(Vec::new()));
        let tb_dirty_map = tabs.clone();
        let last_layers_sig: Rc<RefCell<(usize, u64, usize, bool)>> = Rc::new(RefCell::new((0, 0, usize::MAX, false)));

        Rc::new(move || {
            if *syncing.borrow() {
                return;
            }
            let Some((st_rc, canvas, page)) = get_tab() else {
                return;
            };
            let Ok(st) = st_rc.try_borrow() else {
                return;
            };
            *syncing.borrow_mut() = true;

            let fname = st
                .doc
                .file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or(tr(StrKey::Untitled));
            let win_title = if st.doc.dirty {
                format!("{fname} • — {}", tr(StrKey::AppTitle))
            } else {
                format!("{fname} — {}", tr(StrKey::AppTitle))
            };
            win_c.set_title(Some(&win_title));
            page.set_title(fname);

            b_undo.set_sensitive(st.doc.can_undo());
            b_redo.set_sensitive(st.doc.can_redo());

            c1_btn.set_rgba(&rgba_to_gdk(st.color1));
            c2_btn.set_rgba(&rgba_to_gdk(st.color2));
            fg_cell_s.set(st.color1);
            bg_cell_s.set(st.color2);
            fg_da_s.queue_draw();
            bg_da_s.queue_draw();
            if !hex_e_s.has_focus() {
                let active_c = if st.active_color_slot == 2 { st.color2 } else { st.color1 };
                hex_e_s.set_text(&active_c.to_hex());
            }
            if st.active_color_slot == 2 {
                bg_well_s.add_css_class("sadeem-color-well-active");
                fg_well_s.remove_css_class("sadeem-color-well-active");
            } else {
                fg_well_s.add_css_class("sadeem-color-well-active");
                bg_well_s.remove_css_class("sadeem-color-well-active");
            }

            if let Some((cx, cy)) = st.cursor_doc_pos {
                l_cur.set_text(&format!("{cx}, {cy}"));
            }
            if let Some((pw, ph)) = st.resize_preview {
                l_dim.set_text(&format!("{pw} × {ph}"));
            } else {
                l_dim.set_text(&format!("{} × {}", st.doc.width, st.doc.height));
            }
            let has_sel = st.doc.selection.is_some();
            if let Some((_, _, sw, sh)) = st.doc.selection.as_ref().and_then(|s| s.bounds()) {
                l_sel.set_text(&format!("({sw} × {sh})"));
                l_sel.set_visible(true);
            } else if let Some((_, _, cw, ch)) = st.crop_rect {
                l_sel.set_text(&format!("({cw} × {ch})"));
                l_sel.set_visible(true);
            } else {
                l_sel.set_text("");
                l_sel.set_visible(false);
            }

            let zpct = (st.zoom * 100.0).round();
            if !z_entry.has_focus() {
                z_entry.set_text(&format!("{}%", zpct as i32));
            }

            // Sync floating 11-slot Tool Rail active slot & sibling icon when switching tools/tabs
            let t = st.tool;
            for slot in rslots_sync.iter() {
                if slot.tools.contains(&t) {
                    slot.active_tool.set(t);
                    let (ic_name, lbl, sc) = tool_meta(t);
                    slot.icon.set_icon_name(Some(ic_name));
                    slot.btn.set_tooltip_text(Some(&format!("{lbl} ({sc})")));
                    if !slot.btn.is_active() {
                        slot.btn.set_active(true);
                    }
                    break;
                }
            }
            let has_magic_mask = st.magic_erase_mask.as_ref().and_then(|m| m.bounds()).is_some();
            let has_crop = t == Tool::Crop && st.crop_rect.is_some();
            let has_live_shape = t == Tool::Shape && st.doc.live_shape.is_some();

            // Sync Tongue active tool page & controls
            let page_name = match t {
                Tool::Move => "move",
                Tool::Crop => "crop",
                Tool::SelectRect | Tool::SelectLasso | Tool::MagicWand | Tool::SmartSelect => "select",
                Tool::Brush => "brush",
                Tool::Eraser | Tool::MagicEraser => "eraser",
                Tool::BlurBrush => "blur",
                Tool::Fill | Tool::Gradient => "fill",
                Tool::Text => "text",
                Tool::Shape => "shape",
                Tool::StepStamp => "step",
                Tool::Eyedropper => "eyedropper",
                Tool::Zoom => "zoom",
            };
            if tg_sync.mode_stack.visible_child_name().as_deref() == Some("tools") {
                tg_sync.show_tool_page(page_name);
            }

            lbl_move_d.set_text(&format!("{} × {}", st.doc.width, st.doc.height));

            // Crop page sync
            let crop_idx = match st.crop_aspect {
                CropAspect::Free => 0,
                CropAspect::Square => 1,
                CropAspect::Ratio4x3 => 2,
                CropAspect::Ratio16x9 => 3,
            };
            if let Some(b) = crop_seg_c.get(crop_idx) {
                b.set_active(true);
            }
            btn_crop_c.set_sensitive(has_crop || has_sel);
            btn_crop_can_c.set_visible(has_crop);

            // Select page sync
            let sel_idx = match t {
                Tool::SelectLasso => 1,
                Tool::MagicWand => 2,
                Tool::SmartSelect => 3,
                _ => 0,
            };
            if let Some(b) = sel_seg_c.get(sel_idx) {
                b.set_active(true);
            }
            vb_wand_tol_c.root.set_visible(t == Tool::MagicWand);
            vb_wand_tol_c.set_value_silent(st.fill_tolerance as f64);
            lbl_smart_h_c.set_visible(t == Tool::SmartSelect);
            chk_ts_c.set_active(st.transparent_selection);
            btn_sel_msk_c.set_visible(has_sel);
            btn_desel_c.set_sensitive(has_sel);
            btn_sel_inv_c.set_sensitive(has_sel);
            btn_sel_lay_c.set_sensitive(has_sel);
            btn_sel_crp_c.set_sensitive(has_sel);
            btn_sel_ai_c.set_sensitive(has_sel);

            // Brush page sync
            brush_picker_c.set_label(brush_name(st.brush_kind));
            for &(bk, ref tile) in brush_tiles_c.iter() {
                if bk == st.brush_kind {
                    tile.add_css_class("sadeem-format-tile-active");
                } else {
                    tile.remove_css_class("sadeem-format-tile-active");
                }
            }
            vb_brush_sz_c.set_value_silent(st.brush_size as f64);
            vb_brush_op_c.set_value_silent((st.brush_opacity * 100.0).round() as f64);

            // Eraser page sync
            let er_idx = if t == Tool::MagicEraser { 1 } else { 0 };
            if let Some(b) = eraser_seg_c.get(er_idx) {
                b.set_active(true);
            }
            vb_eraser_sz_c.set_value_silent(st.brush_size as f64);
            vb_eraser_op_c.root.set_visible(t == Tool::Eraser);
            vb_eraser_op_c.set_value_silent((st.brush_opacity * 100.0).round() as f64);
            btn_me_apply_c.set_visible(t == Tool::MagicEraser);
            btn_me_apply_c.set_sensitive(has_magic_mask || has_sel);
            btn_me_clear_c.set_visible(t == Tool::MagicEraser && has_magic_mask);

            // Blur page sync
            let blur_idx = match st.blur_mode {
                BlurMode::Gaussian => 0,
                BlurMode::Pixelate => 1,
                BlurMode::Smudge => 2,
            };
            if let Some(b) = blur_seg_c.get(blur_idx) {
                b.set_active(true);
            }
            vb_blur_sz_c.set_value_silent(st.brush_size as f64);
            vb_blur_str_c.set_value_silent((st.blur_strength * 100.0).round() as f64);

            // Fill page sync
            let fill_idx = if t == Tool::Gradient { 1 } else { 0 };
            if let Some(b) = fill_seg_c.get(fill_idx) {
                b.set_active(true);
            }
            vb_fill_tol_c.root.set_visible(t == Tool::Fill);
            vb_fill_tol_c.set_value_silent(st.fill_tolerance as f64);
            grad_seg_box_c.set_visible(t == Tool::Gradient);
            let grad_idx = if st.gradient_kind == GradientKind::Radial { 1 } else { 0 };
            if let Some(b) = grad_seg_c.get(grad_idx) {
                b.set_active(true);
            }

            // Text page sync
            vb_font_sz_c.set_value_silent(st.text_spec.font_size);

            // Shape page sync
            shape_picker_c.set_label(shape_name(st.shape_kind));
            let sm_idx = match (st.outline_style, st.fill_style) {
                (OutlineStyle::None, FillStyle::Solid) => 1,
                (_, FillStyle::Solid) => 2,
                _ => 0,
            };
            if let Some(b) = shape_mode_btns_c.get(sm_idx) {
                b.set_active(true);
            }
            vb_shape_sz_c.set_value_silent(st.brush_size as f64);
            outline_style_c.set_sensitive(st.outline_style != OutlineStyle::None);
            btn_cs_c.set_visible(has_live_shape);
            btn_sh_can_c.set_visible(has_live_shape);

            // Step & Eyedropper sync
            lbl_step_n_c.set_text(&format!("#{}", st.step_counter));
            vb_step_sz_c.set_value_silent(st.brush_size as f64);
            lbl_drop_hex_c.set_text(&st.color1.to_hex());

            // Rebuild inline Header Document Tabs ONLY when tab count, titles, dirty state, or active tab changed
            let n_pages = tv_tabs.n_pages();
            let sel_page = tv_tabs.selected_page();
            let cur_page_ptr = page.as_ptr() as usize;
            let cur_dirty = st.doc.dirty;
            let mut cur_tabs_sig: Vec<(usize, String, bool, bool)> = Vec::with_capacity(n_pages as usize);
            {
                let map = tb_dirty_map.borrow();
                for pi in 0..n_pages {
                    let pg = tv_tabs.nth_page(pi);
                    let ptr = pg.as_ptr() as usize;
                    let is_active = sel_page.as_ref().map(|s| s == &pg).unwrap_or(false);
                    let is_dirty = if ptr == cur_page_ptr {
                        cur_dirty
                    } else {
                        map.get(&ptr)
                            .and_then(|td| td.state.try_borrow().ok().map(|s| s.doc.dirty))
                            .unwrap_or(false)
                    };
                    cur_tabs_sig.push((ptr, pg.title().to_string(), is_active, is_dirty));
                }
            }
            if *last_tabs_sig.borrow() != cur_tabs_sig {
                *last_tabs_sig.borrow_mut() = cur_tabs_sig.clone();
                while let Some(child) = t_strip.first_child() {
                    t_strip.remove(&child);
                }
                for (pi, &(_, ref title_str, is_active, is_dirty)) in cur_tabs_sig.iter().enumerate() {
                    let pg = tv_tabs.nth_page(pi as i32);
                    let pill = GtkBox::new(Orientation::Horizontal, 6);
                    pill.add_css_class("sadeem-header-tab");
                    if is_active {
                        pill.add_css_class("sadeem-header-tab-active");
                    }
                    if is_dirty {
                        let dot = GtkBox::new(Orientation::Horizontal, 0);
                        dot.add_css_class("sadeem-dirty-dot");
                        dot.set_valign(Align::Center);
                        dot.set_tooltip_text(Some(tr(StrKey::UnsavedTitle)));
                        pill.append(&dot);
                    }
                    let title_btn = Button::with_label(title_str);
                    title_btn.add_css_class("sadeem-header-tab-title");
                    if let Some(lbl) = title_btn.child().and_then(|w| w.downcast::<Label>().ok()) {
                        lbl.set_ellipsize(pango::EllipsizeMode::Middle);
                        lbl.set_max_width_chars(18);
                    }
                    {
                        let tv_c = tv_tabs.clone();
                        let pg_c = pg.clone();
                        title_btn.connect_clicked(move |_| {
                            tv_c.set_selected_page(&pg_c);
                        });
                    }
                    pill.append(&title_btn);
                    let close_btn = Button::from_icon_name("window-close-symbolic");
                    close_btn.add_css_class("sadeem-header-tab-close");
                    close_btn.set_valign(Align::Center);
                    close_btn.set_tooltip_text(Some(tr(StrKey::CloseTab)));
                    {
                        let tv_c = tv_tabs.clone();
                        let pg_c = pg.clone();
                        let sy_c = call_sync_c.clone();
                        close_btn.connect_clicked(move |_| {
                            tv_c.close_page(&pg_c);
                            sy_c();
                        });
                    }
                    pill.append(&close_btn);
                    t_strip.append(&pill);
                }
            }

            l_mask_hint.set_visible(st.doc.editing_mask);

            if let Some(layer) = st.doc.active_layer_ref() {
                lop_vb.set_value_silent((layer.opacity * 100.0).round() as f64);
                if let Some(pos) = BlendMode::ALL.iter().position(|&m| m == layer.blend_mode) {
                    b_dd.set_selected(pos as u32);
                }
                match layer.kind {
                    LayerKind::Adjustment(params) => {
                        b_dd.set_sensitive(false);
                        b_dd.set_tooltip_text(Some(tr(StrKey::BlendDisabledAdjHint)));
                        b_fx_btn.set_sensitive(false);
                        b_fx_btn.set_tooltip_text(Some(tr(StrKey::FxDisabledAdjHint)));
                        l_adj_title.set_text(&layer.name);
                        vb_exp_s.set_value_silent(params.exposure as f64);
                        vb_bri_s.set_value_silent((params.brightness * 100.0).round() as f64);
                        vb_con_s.set_value_silent((params.contrast * 100.0).round() as f64);
                        vb_sat_s.set_value_silent((params.saturation * 100.0).round() as f64);
                        vb_wrm_s.set_value_silent((params.warmth * 100.0).round() as f64);
                        vb_sha_s.set_value_silent((params.shadows * 100.0).round() as f64);
                        vb_hig_s.set_value_silent((params.highlights * 100.0).round() as f64);
                        vb_vig_s.set_value_silent((params.vignette * 100.0).round() as f64);
                        p_stack.set_visible_child_name("adj");
                    }
                    LayerKind::Raster => {
                        b_dd.set_sensitive(true);
                        b_dd.set_tooltip_text(Some(tr(StrKey::BlendMode)));
                        b_fx_btn.set_sensitive(true);
                        b_fx_btn.set_tooltip_text(Some(tr(StrKey::LayerEffects)));
                        let fx = layer.effects;
                        sw_sh_s.set_active(fx.drop_shadow);
                        vb_sh_s.root.set_visible(fx.drop_shadow);
                        vb_sh_s.set_value_silent(fx.shadow_blur as f64);
                        col_sh_s.set_rgba(&rgba_to_gdk(fx.shadow_color));

                        sw_gl_s.set_active(fx.outer_glow);
                        vb_gl_s.root.set_visible(fx.outer_glow);
                        vb_gl_s.set_value_silent(fx.glow_radius as f64);
                        col_gl_s.set_rgba(&rgba_to_gdk(fx.glow_color));

                        sw_st_s.set_active(fx.stroke);
                        vb_st_s.root.set_visible(fx.stroke);
                        vb_st_s.set_value_silent(fx.stroke_width as f64);
                        col_st_s.set_rgba(&rgba_to_gdk(fx.stroke_color));
                        p_stack.set_visible_child_name("fx");
                    }
                }
            }

            // Rebuild Layer Stack ONLY when layers/pixels/active-layer/mask-mode actually changed,
            // and sample 28×28 thumbnails directly without cloning full 3.7 MB buffers or encoding PNGs!
            let active_idx = st.doc.active_layer;
            let editing_mask = st.doc.editing_mask;
            let layers_sig = (page.as_ptr() as usize, st.ui_layers_rev, active_idx, editing_mask);
            if *last_layers_sig.borrow() != layers_sig {
                *last_layers_sig.borrow_mut() = layers_sig;
                let layers_meta: Vec<_> = st
                    .doc
                    .layers
                    .iter()
                    .enumerate()
                    .rev()
                    .map(|(i, l)| {
                        let is_adj = matches!(l.kind, LayerKind::Adjustment(_));
                        let thumb_tex = if is_adj {
                            None
                        } else {
                            Some(make_thumbnail_texture(&l.buffer, 28))
                        };
                        let mask_tex = l.mask.as_ref().map(|m| make_thumbnail_texture(m, 26));
                        (
                            i,
                            l.name.clone(),
                            l.visible,
                            l.locked,
                            l.opacity,
                            is_adj,
                            l.effects.any_enabled(),
                            thumb_tex,
                            mask_tex,
                        )
                    })
                    .collect();
                drop(st);

                while let Some(child) = l_box.first_child() {
                    l_box.remove(&child);
                }

                for (idx, name, vis, locked, _op, is_adj, has_fx, thumb_tex, mask_tex) in layers_meta {
                    let row = GtkBox::new(Orientation::Horizontal, 6);
                    row.add_css_class("sadeem-layer-row");
                    if idx == active_idx {
                        row.add_css_class("sadeem-layer-row-active");
                    }

                    // Visibility eye
                    let eye = ToggleButton::new();
                    eye.set_icon_name(if vis { "view-reveal-symbolic" } else { "view-conceal-symbolic" });
                    eye.set_active(vis);
                    eye.add_css_class("sadeem-ghost-btn");
                    eye.set_valign(Align::Center);
                    {
                        let st_v = st_rc.clone();
                        let cv_v = canvas.clone();
                        eye.connect_toggled(move |b| {
                            let mut s = st_v.borrow_mut();
                            s.doc.set_layer_visibility(idx, b.is_active());
                            s.invalidate();
                            b.set_icon_name(if b.is_active() {
                                "view-reveal-symbolic"
                            } else {
                                "view-conceal-symbolic"
                            });
                            drop(s);
                            cv_v.queue_draw();
                        });
                    }

                    // Layer 32px thumbnail
                    let thumb_btn = Button::new();
                    thumb_btn.add_css_class("flat");
                    thumb_btn.add_css_class("sadeem-thumb-frame");
                    thumb_btn.set_valign(Align::Center);
                    if idx == active_idx && !editing_mask {
                        thumb_btn.add_css_class("sadeem-thumb-editing");
                    }
                    if let Some(ref tex) = thumb_tex {
                        thumb_btn.set_child(Some(&image_from_texture(tex, 32)));
                    } else {
                        let ic = Image::from_icon_name(ICON_ADJUSTMENT);
                        ic.set_pixel_size(22);
                        thumb_btn.set_child(Some(&ic));
                    }
                    {
                        let st_t = st_rc.clone();
                        let cv_t = canvas.clone();
                        let sy_t = call_sync_c.clone();
                        thumb_btn.connect_clicked(move |_| {
                            let mut s = st_t.borrow_mut();
                            s.doc.commit_overlays();
                            s.doc.active_layer = idx;
                            s.doc.editing_mask = false;
                            drop(s);
                            cv_t.queue_draw();
                            sy_t();
                        });
                    }

                    row.append(&eye);
                    row.append(&thumb_btn);

                    // Optional Mask thumbnail (clicking edits mask)
                    if let Some(ref mtex) = mask_tex {
                        let mask_btn = Button::new();
                        mask_btn.add_css_class("flat");
                        mask_btn.add_css_class("sadeem-thumb-frame");
                        mask_btn.set_valign(Align::Center);
                        mask_btn.set_tooltip_text(Some(tr(StrKey::LayerMask)));
                        if idx == active_idx && editing_mask {
                            mask_btn.add_css_class("sadeem-thumb-editing");
                        }
                        mask_btn.set_child(Some(&image_from_texture(mtex, 26)));
                        let st_m = st_rc.clone();
                        let cv_m = canvas.clone();
                        let sy_m = call_sync_c.clone();
                        mask_btn.connect_clicked(move |_| {
                            let mut s = st_m.borrow_mut();
                            s.doc.commit_overlays();
                            s.doc.active_layer = idx;
                            s.doc.editing_mask = true;
                            drop(s);
                            cv_m.queue_draw();
                            sy_m();
                        });
                        row.append(&mask_btn);
                    }

                    // Layer name with inline double-click rename
                    let name_stack = Stack::new();
                    name_stack.set_hexpand(true);
                    name_stack.set_valign(Align::Center);
                    let name_lbl = Label::new(Some(&name));
                    name_lbl.set_xalign(0.0);
                    name_lbl.set_ellipsize(pango::EllipsizeMode::End);
                    let rename_entry = Entry::new();
                    rename_entry.set_text(&name);
                    name_stack.add_named(&name_lbl, Some("lbl"));
                    name_stack.add_named(&rename_entry, Some("edit"));
                    name_stack.set_visible_child_name("lbl");

                    {
                        let click = gtk4::GestureClick::new();
                        let st_s = st_rc.clone();
                        let cv_s = canvas.clone();
                        let sy_s = call_sync_c.clone();
                        let ns_c = name_stack.clone();
                        let re_c = rename_entry.clone();
                        let orig_name = name.clone();
                        click.connect_released(move |_, n_press, _, _| {
                            if n_press == 2 {
                                re_c.set_text(&orig_name);
                                ns_c.set_visible_child_name("edit");
                                re_c.grab_focus();
                                re_c.select_region(0, -1);
                            } else {
                                let mut s = st_s.borrow_mut();
                                s.doc.commit_overlays();
                                s.doc.active_layer = idx;
                                s.doc.editing_mask = false;
                                drop(s);
                                cv_s.queue_draw();
                                sy_s();
                            }
                        });
                        name_lbl.add_controller(click);
                    }
                    {
                        let st_rn = st_rc.clone();
                        let sy_rn = call_sync_c.clone();
                        let ns_c = name_stack.clone();
                        rename_entry.connect_activate(move |e| {
                            let new_n = e.text().trim().to_string();
                            if !new_n.is_empty() {
                                let mut s = st_rn.borrow_mut();
                                s.doc.rename_layer(idx, new_n);
                                s.mark_layers_dirty();
                                drop(s);
                                sy_rn();
                            }
                            ns_c.set_visible_child_name("lbl");
                        });
                    }
                    {
                        let ek = EventControllerKey::new();
                        let ns_c = name_stack.clone();
                        ek.connect_key_pressed(move |_, key, _, _| {
                            if key == gdk::Key::Escape {
                                ns_c.set_visible_child_name("lbl");
                                return glib::Propagation::Stop;
                            }
                            glib::Propagation::Proceed
                        });
                        rename_entry.add_controller(ek);
                    }
                    row.append(&name_stack);

                    // Compact status tags (Adjust / Mask / fx / Locked)
                    let mut tags: Vec<&str> = Vec::new();
                    if is_adj {
                        tags.push(tr(StrKey::LayerTagAdj));
                    }
                    if mask_tex.is_some() {
                        tags.push(tr(StrKey::LayerTagMask));
                    }
                    if has_fx {
                        tags.push("fx");
                    }
                    if locked {
                        tags.push(tr(StrKey::LayerTagLocked));
                    }
                    if !tags.is_empty() {
                        let t_lbl = Label::new(Some(&tags.join(", ")));
                        t_lbl.add_css_class("sadeem-layer-tag");
                        t_lbl.set_valign(Align::Center);
                        row.append(&t_lbl);
                    }

                    // Right-click Layer Context Menu (Rename, Up, Down, Duplicate, Mask, Merge Down, Lock, Delete)
                    let ctx_pop = Popover::new();
                    ctx_pop.set_parent(&row);
                    let ctx_box = GtkBox::new(Orientation::Vertical, 2);
                    let add_ctx = |label: &str, f: Box<dyn Fn()>| {
                        let b = Button::with_label(label);
                        b.add_css_class("sadeem-ghost-btn");
                        if let Some(l) = b.child().and_then(|w| w.downcast::<Label>().ok()) {
                            l.set_xalign(0.0);
                        }
                        let p = ctx_pop.clone();
                        b.connect_clicked(move |_| {
                            p.popdown();
                            f();
                        });
                        ctx_box.append(&b);
                    };
                    {
                        let ns_c = name_stack.clone();
                        let re_c = rename_entry.clone();
                        add_ctx(tr(StrKey::RenameLayer), Box::new(move || {
                            ns_c.set_visible_child_name("edit");
                            re_c.grab_focus();
                            re_c.select_region(0, -1);
                        }));
                    }
                    {
                        let st_u = st_rc.clone(); let cv_u = canvas.clone(); let sy_u = call_sync_c.clone();
                        add_ctx(tr(StrKey::MoveLayerUp), Box::new(move || {
                            let mut s = st_u.borrow_mut();
                            if idx + 1 < s.doc.layers.len() && s.doc.move_layer(idx, idx + 1) {
                                s.invalidate();
                            }
                            drop(s); cv_u.queue_draw(); sy_u();
                        }));
                    }
                    {
                        let st_d = st_rc.clone(); let cv_d = canvas.clone(); let sy_d = call_sync_c.clone();
                        add_ctx(tr(StrKey::MoveLayerDown), Box::new(move || {
                            let mut s = st_d.borrow_mut();
                            if idx > 0 && s.doc.move_layer(idx, idx - 1) {
                                s.invalidate();
                            }
                            drop(s); cv_d.queue_draw(); sy_d();
                        }));
                    }
                    {
                        let st_m = st_rc.clone(); let cv_m = canvas.clone(); let sy_m = call_sync_c.clone();
                        add_ctx(tr(StrKey::MergeDown), Box::new(move || {
                            let mut s = st_m.borrow_mut();
                            if s.doc.merge_layer_down(idx) { s.invalidate(); }
                            drop(s); cv_m.queue_draw(); sy_m();
                        }));
                    }
                    {
                        let st_lk = st_rc.clone(); let sy_lk = call_sync_c.clone();
                        add_ctx(if locked { tr(StrKey::UnlockOriginal) } else { tr(StrKey::LayerTagLocked) }, Box::new(move || {
                            let mut s = st_lk.borrow_mut();
                            s.doc.set_layer_locked(idx, !locked);
                            s.mark_layers_dirty();
                            drop(s); sy_lk();
                        }));
                    }
                    if mask_tex.is_some() {
                        let st_im = st_rc.clone(); let cv_im = canvas.clone(); let sy_im = call_sync_c.clone();
                        add_ctx(tr(StrKey::InvertMask), Box::new(move || {
                            let mut s = st_im.borrow_mut();
                            s.doc.active_layer = idx;
                            if s.doc.invert_active_mask() { s.invalidate(); }
                            drop(s); cv_im.queue_draw(); sy_im();
                        }));
                        let st_dm = st_rc.clone(); let cv_dm = canvas.clone(); let sy_dm = call_sync_c.clone();
                        add_ctx(tr(StrKey::DeleteMask), Box::new(move || {
                            let mut s = st_dm.borrow_mut();
                            s.doc.active_layer = idx;
                            if s.doc.remove_active_mask() { s.invalidate(); }
                            drop(s); cv_dm.queue_draw(); sy_dm();
                        }));
                    }
                    {
                        let st_del = st_rc.clone(); let cv_del = canvas.clone(); let sy_del = call_sync_c.clone(); let w_del = win_c.clone();
                        add_ctx(tr(StrKey::DeleteLayer), Box::new(move || {
                            st_del.borrow_mut().doc.active_layer = idx;
                            show_confirm_delete_layer_dialog(&w_del, st_del.clone(), cv_del.clone(), sy_del.clone());
                        }));
                    }
                    ctx_pop.set_child(Some(&ctx_box));

                    let rclick = gtk4::GestureClick::new();
                    rclick.set_button(3);
                    let pop_rc = ctx_pop.clone();
                    rclick.connect_pressed(move |_, _, _, _| {
                        pop_rc.popup();
                    });
                    row.add_controller(rclick);

                    l_box.append(&row);
                }
            } else {
                drop(st);
            }

            *syncing.borrow_mut() = false;
        })
    };
    *sync_ui_slot.borrow_mut() = Some(sync_ui.clone());

    // Lightweight O(1) cursor & zoom updaters (NEVER rebuild layer list or thumbnails!)
    let update_cursor_lbl: Rc<dyn Fn(i32, i32)> = {
        let lc = lbl_cursor.clone();
        Rc::new(move |cx, cy| {
            lc.set_text(&format!("{cx}, {cy}"));
        })
    };
    let update_zoom_ui: Rc<dyn Fn(f64)> = {
        let ze = zoom_entry.clone();
        let sync_z = syncing_ui.clone();
        Rc::new(move |z| {
            let zpct = (z * 100.0).round();
            if !*sync_z.borrow() && !ze.has_focus() {
                *sync_z.borrow_mut() = true;
                ze.set_text(&format!("{}%", zpct as i32));
                *sync_z.borrow_mut() = false;
            }
        })
    };

    // Single source of truth computing the free viewport rect from actual floating chrome bounds
    // (below Tongue, above Status Capsule, beside Tool Rail, with 16px breathing margin; works in RTL & LTR).
    let compute_free_rect: Rc<dyn Fn(&DrawingArea) -> FreeViewportRect> = {
        let tg_r = tongue.root.clone();
        let cap_r = status_capsule.clone();
        let rail_r = tool_rail_scroll.clone();
        Rc::new(move |cv: &DrawingArea| {
            let vw = (cv.width() as f64).max(120.0);
            let vh = (cv.height() as f64).max(120.0);
            const MARGIN: f64 = 16.0;

            let tongue_bottom = tg_r
                .compute_bounds(cv)
                .map(|b| (b.y() + b.height()) as f64)
                .filter(|&v| v > 1.0 && v < vh * 0.5)
                .unwrap_or(48.0);

            let capsule_top = cap_r
                .compute_bounds(cv)
                .map(|b| b.y() as f64)
                .filter(|&v| v > vh * 0.5 && v < vh)
                .unwrap_or((vh - 48.0).max(tongue_bottom + 40.0));

            let mut left = MARGIN;
            let mut right = vw - MARGIN;
            let mut rail_occupied: Option<i32> = None;
            if let Some(rb) = rail_r.compute_bounds(cv) {
                let rx = rb.x() as f64;
                let rw = rb.width() as f64;
                if rw > 8.0 && rw < vw * 0.5 {
                    let rail_center = rx + rw * 0.5;
                    if rail_center < vw * 0.5 {
                        // LTR: rail sits on left edge
                        let occ = rx + rw;
                        left = left.max(occ + MARGIN);
                        rail_occupied = Some(occ.round() as i32);
                    } else {
                        // RTL: rail sits on right edge
                        let occ = vw - rx;
                        right = right.min(rx - MARGIN);
                        rail_occupied = Some(occ.round() as i32);
                    }
                }
            } else {
                // Pre-allocation fallback respecting RTL/LTR direction
                let rtl = cv.direction() == gtk4::TextDirection::Rtl || is_rtl();
                let rail_fallback = 56.0;
                if rtl {
                    right = (vw - rail_fallback - MARGIN).max(left + 40.0);
                } else {
                    left = (rail_fallback + MARGIN).min(right - 40.0);
                }
            }

            if let Some(occ) = rail_occupied {
                if tg_r.margin_start() != occ || cap_r.margin_start() != occ {
                    let tg_u = tg_r.clone();
                    let cap_u = cap_r.clone();
                    glib::idle_add_local_once(move || {
                        if tg_u.margin_start() != occ {
                            tg_u.set_margin_start(occ);
                        }
                        if cap_u.margin_start() != occ {
                            cap_u.set_margin_start(occ);
                        }
                    });
                }
            }

            let top = tongue_bottom + MARGIN;
            let bottom = capsule_top - MARGIN;
            FreeViewportRect {
                x: left,
                y: top,
                width: (right - left).max(40.0),
                height: (bottom - top).max(40.0),
            }
        })
    };

    // ---- Tab Factory: creates a complete independent Document Tab ----
    let create_tab = {
        let tv = tab_view.clone();
        let tb = tabs.clone();
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let sy_c = call_sync.clone();
        let cur_c = update_cursor_lbl.clone();
        let zm_c = update_zoom_ui.clone();
        let busy_c = set_ai_busy.clone();
        let te_c = text_entry.clone();
        let free_c = compute_free_rect.clone();
        Rc::new(move |doc: Document| {
            let mut st_init = AppState::new(tr(StrKey::BackgroundLayer));
            st_init.doc = doc;
            st_init.invalidate();
            let st_rc = Rc::new(RefCell::new(st_init));

            // Temporary placeholder until canvas is built
            let canvas_slot: Rc<RefCell<Option<DrawingArea>>> = Rc::new(RefCell::new(None));
            let cbs = Rc::new(CanvasCallbacks {
                on_ui_sync: sy_c.clone(),
                on_cursor_moved: cur_c.clone(),
                on_zoom_changed: zm_c.clone(),
                compute_free_rect: free_c.clone(),
                on_locked_edit_attempt: {
                    let w = win_c.clone();
                    let s = st_rc.clone();
                    let cs = canvas_slot.clone();
                    let sy = sy_c.clone();
                    Rc::new(move || {
                        if let Some(cv) = cs.borrow().clone() {
                            show_original_protected_dialog(&w, s.clone(), cv, sy.clone());
                        }
                    })
                },
                on_text_focus_request: {
                    let te = te_c.clone();
                    Rc::new(move |clear_first| {
                        if clear_first {
                            te.set_text("");
                        }
                        te.grab_focus();
                    })
                },
                on_smart_select_click: {
                    let to = to_c.clone();
                    let s = st_rc.clone();
                    let cs = canvas_slot.clone();
                    let sy = sy_c.clone();
                    let bz = busy_c.clone();
                    Rc::new(move |px, py, is_fg, append| {
                        if let Some(cv) = cs.borrow().clone() {
                            run_ai_smart_select_click(
                                &to,
                                s.clone(),
                                cv,
                                sy.clone(),
                                bz.clone(),
                                px,
                                py,
                                is_fg,
                                append,
                            );
                        }
                    })
                },
            });

            let canvas = build_canvas_widget(st_rc.clone(), cbs);
            *canvas_slot.borrow_mut() = Some(canvas.clone());

            // Drag & drop image onto this tab inserts it as a NEW LAYER above current layer!
            {
                let drop_target = DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
                let st_d = st_rc.clone();
                let cv_d = canvas.clone();
                let sy_d = sy_c.clone();
                let to_d = to_c.clone();
                drop_target.connect_drop(move |_, val, _, _| {
                    if let Ok(file) = val.get::<gio::File>() {
                        if let Some(path) = file.path() {
                            if let Ok(buf) = PixelBuffer::load_file(&path) {
                                let lname = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(tr(StrKey::NewLayerName))
                                    .to_string();
                                let mut st = st_d.borrow_mut();
                                st.doc.add_image_as_layer(lname, buf);
                                st.invalidate();
                                drop(st);
                                cv_d.queue_draw();
                                sy_d();
                                return true;
                            } else {
                                to_d.add_toast(adw::Toast::new(tr(StrKey::ErrorTitle)));
                            }
                        }
                    }
                    false
                });
                canvas.add_controller(drop_target);
            }

            let title = st_rc
                .borrow()
                .doc
                .file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or(tr(StrKey::Untitled))
                .to_string();

            let page = tv.append(&canvas);
            page.set_title(&title);
            let key = page.as_ptr() as usize;
            let st_fit = st_rc.clone();
            let cv_fit = canvas.clone();
            let free_fit = free_c.clone();
            let sy_fit = sy_c.clone();
            tb.borrow_mut().insert(
                key,
                TabDoc {
                    state: st_rc,
                    canvas,
                    page: page.clone(),
                },
            );
            tv.set_selected_page(&page);
            sy_c();

            // Fit opened/new document into actual free rect once widgets are allocated
            glib::idle_add_local_once(move || {
                let vw = cv_fit.width() as f64;
                let vh = cv_fit.height() as f64;
                if vw >= 100.0 && vh >= 100.0 {
                    let mut st = st_fit.borrow_mut();
                    if !st.user_panned_or_zoomed {
                        let free = free_fit(&cv_fit);
                        fit_document_to_free_rect(&mut st, vw, vh, free);
                        drop(st);
                        cv_fit.queue_draw();
                        sy_fit();
                    }
                }
            });
        })
    };

    // Open initial tab
    if let Some(ref p) = initial_file {
        if let Ok(doc) = Document::open_file(p, tr(StrKey::BackgroundLayer)) {
            create_tab(doc);
        } else {
            create_tab(Document::new(1280, 720, Rgba::WHITE, tr(StrKey::BackgroundLayer)));
        }
    } else {
        create_tab(Document::new(1280, 720, Rgba::WHITE, tr(StrKey::BackgroundLayer)));
    }

    // Sync UI when switching tabs & cleanup closed tabs
    {
        let sy_sw = call_sync.clone();
        tab_view.connect_selected_page_notify(move |_| sy_sw());
    }
    {
        let tb_cl = tabs.clone();
        let ct_cl = create_tab.clone();
        let sy_cl = call_sync.clone();
        tab_view.connect_close_page(move |tv, page| {
            let was_last = tv.n_pages() <= 1;
            let key = page.as_ptr() as usize;
            tb_cl.borrow_mut().remove(&key);
            tv.close_page_finish(page, true);
            if was_last {
                ct_cl(Document::new(1280, 720, Rgba::WHITE, tr(StrKey::BackgroundLayer)));
                sy_cl();
            }
            glib::Propagation::Stop
        });
    }

    // ---- Unified Tool Selection Helper + Floating 11-Slot Rail & Sibling Menus ----
    let select_tool: Rc<dyn Fn(Tool)> = {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let te_c = text_entry.clone();
        Rc::new(move |tool: Tool| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut committed_text = false;
                {
                    let mut st = st_rc.borrow_mut();
                    if st.tool != tool {
                        if st.commit_active_text(tr(StrKey::TextLayerPrefix)) {
                            committed_text = true;
                        }
                        st.doc.commit_overlays();
                        st.crop_rect = None;
                        st.tool = tool;
                        if tool == Tool::MagicEraser && st.brush_size < 18.0 {
                            st.brush_size = 36.0;
                        }
                        st.invalidate();
                    }
                }
                if committed_text {
                    te_c.set_text("");
                }
                cv.queue_draw();
                sy_c();
                if tool == Tool::Text {
                    te_c.grab_focus();
                }
            }
        })
    };

    for slot in rail_slots_rc.iter() {
        let sel_fn = select_tool.clone();
        let sync_f = syncing_ui.clone();
        let active_t = slot.active_tool.clone();
        slot.btn.connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            sel_fn(active_t.get());
        });

        if let Some(ref pop) = slot.popover {
            // Right-click opens sibling menu
            let rclick = gtk4::GestureClick::new();
            rclick.set_button(3);
            let p_rc = pop.clone();
            rclick.connect_pressed(move |_, _, _, _| {
                p_rc.popup();
            });
            slot.btn.add_controller(rclick);

            // Long-press opens sibling menu
            let lpress = gtk4::GestureLongPress::new();
            let p_lp = pop.clone();
            lpress.connect_pressed(move |_, _, _| {
                p_lp.popup();
            });
            slot.btn.add_controller(lpress);

            // Clicking an already-active multi-sibling slot opens its sibling menu
            let aclick = gtk4::GestureClick::new();
            aclick.set_button(1);
            let p_ac = pop.clone();
            let b_ac = slot.btn.clone();
            aclick.connect_pressed(move |_, _, _, _| {
                if b_ac.is_active() {
                    p_ac.popup();
                }
            });
            slot.btn.add_controller(aclick);
        }
    }

    for (sib_tool, sib_btn, pop) in sibling_menu_items {
        let sel_fn = select_tool.clone();
        sib_btn.connect_clicked(move |_| {
            sel_fn(sib_tool);
            pop.popdown();
        });
    }

    // ---- Wire Visual Shapes Gallery Tiles ----
    for (sk, tile_btn) in shape_tile_btns {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let pop = shapes_popover.clone();
        tile_btn.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.shape_kind = sk;
                if let Some(ref mut sh) = st.doc.live_shape {
                    sh.kind = sk;
                    st.invalidate();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
            pop.popdown();
        });
    }

    // ---- Wire Tongue Controls (Brush Grid, ValueBars, Segmented Switchers, AI/Done) ----
    for (bk, tile_btn) in brush_tile_btns {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let pop = brush_kinds_pop.clone();
        tile_btn.connect_clicked(move |_| {
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().brush_kind = bk;
                sy_c();
            }
            pop.popdown();
        });
    }

    // Select mode segmented switcher -> switches active selection tool
    for (idx, target_tool) in [
        (0usize, Tool::SelectRect),
        (1, Tool::SelectLasso),
        (2, Tool::MagicWand),
        (3, Tool::SmartSelect),
    ] {
        let sel_fn = select_tool.clone();
        let sync_f = syncing_ui.clone();
        sel_seg_btns[idx].connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            sel_fn(target_tool);
        });
    }

    // Eraser / Magic Eraser segmented switcher
    for (idx, target_tool) in [(0usize, Tool::Eraser), (1, Tool::MagicEraser)] {
        let sel_fn = select_tool.clone();
        let sync_f = syncing_ui.clone();
        eraser_seg_btns[idx].connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            sel_fn(target_tool);
        });
    }

    // Fill / Gradient segmented switcher
    for (idx, target_tool) in [(0usize, Tool::Fill), (1, Tool::Gradient)] {
        let sel_fn = select_tool.clone();
        let sync_f = syncing_ui.clone();
        fill_seg_btns[idx].connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            sel_fn(target_tool);
        });
    }

    // Blur mode segmented switcher
    for (idx, mode) in [
        (0usize, BlurMode::Gaussian),
        (1, BlurMode::Pixelate),
        (2, BlurMode::Smudge),
    ] {
        let get_t = active_tab.clone();
        let sync_f = syncing_ui.clone();
        blur_seg_btns[idx].connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().blur_mode = mode;
            }
        });
    }

    // Gradient kind segmented switcher
    for (idx, gk) in [(0usize, GradientKind::Linear), (1, GradientKind::Radial)] {
        let get_t = active_tab.clone();
        let sync_f = syncing_ui.clone();
        grad_seg_btns[idx].connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().gradient_kind = gk;
            }
        });
    }

    // Crop aspect segmented switcher
    for (idx, asp) in [
        (0usize, CropAspect::Free),
        (1, CropAspect::Square),
        (2, CropAspect::Ratio4x3),
        (3, CropAspect::Ratio16x9),
    ] {
        let get_t = active_tab.clone();
        let sync_f = syncing_ui.clone();
        crop_seg_btns[idx].connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().crop_aspect = asp;
            }
        });
    }

    // Shape fill mode segmented switcher
    for idx in 0..3usize {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let sync_f = syncing_ui.clone();
        shape_mode_btns[idx].connect_toggled(move |b| {
            if *sync_f.borrow() || !b.is_active() {
                return;
            }
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                match idx {
                    1 => {
                        st.outline_style = OutlineStyle::None;
                        st.fill_style = FillStyle::Solid;
                    }
                    2 => {
                        if st.outline_style == OutlineStyle::None {
                            st.outline_style = OutlineStyle::Solid;
                        }
                        st.fill_style = FillStyle::Solid;
                    }
                    _ => {
                        if st.outline_style == OutlineStyle::None {
                            st.outline_style = OutlineStyle::Solid;
                        }
                        st.fill_style = FillStyle::None;
                    }
                }
                let os = st.outline_style;
                let fs = st.fill_style;
                if let Some(ref mut sh) = st.doc.live_shape {
                    sh.outline_style = os;
                    sh.fill_style = fs;
                    st.invalidate();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }

    {
        let get_t = active_tab.clone();
        outline_style_dd.connect_selected_notify(move |dd| {
            if let Some((st_rc, cv, _)) = get_t() {
                let os = match dd.selected() {
                    1 => OutlineStyle::Dashed,
                    2 => OutlineStyle::Dotted,
                    _ => OutlineStyle::Solid,
                };
                let mut st = st_rc.borrow_mut();
                st.outline_style = os;
                if let Some(ref mut sh) = st.doc.live_shape {
                    sh.outline_style = os;
                    st.invalidate();
                }
                drop(st);
                cv.queue_draw();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_commit_shape.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.commit_live_shape();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }

    // Wire all Size ValueBars
    for vb in [&vb_brush_size, &vb_eraser_size, &vb_blur_size, &vb_shape_size, &vb_step_size] {
        let get_t = active_tab.clone();
        vb.on_change(move |v| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                let sz = v as f32;
                st.brush_size = sz;
                if let Some(ref mut sh) = st.doc.live_shape {
                    sh.stroke_width = sz;
                    st.invalidate();
                    drop(st);
                    cv.queue_draw();
                }
            }
        });
    }

    // Wire Opacity ValueBars
    for vb in [&vb_brush_op, &vb_eraser_op] {
        let get_t = active_tab.clone();
        vb.on_change(move |v| {
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().brush_opacity = (v / 100.0) as f32;
            }
        });
    }

    // Wire Blur Strength ValueBar
    {
        let get_t = active_tab.clone();
        vb_blur_str.on_change(move |v| {
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().blur_strength = (v / 100.0) as f32;
            }
        });
    }

    // Wire Tolerance ValueBars (Magic Wand & Bucket Fill)
    for vb in [&vb_wand_tol, &vb_fill_tol] {
        let get_t = active_tab.clone();
        vb.on_change(move |v| {
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().fill_tolerance = v.round().clamp(0.0, 255.0) as u8;
            }
        });
    }

    {
        let get_t = active_tab.clone();
        chk_trans_sel.connect_toggled(move |c| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                let trans = c.is_active();
                st.transparent_selection = trans;
                if let Some(ref mut fl) = st.doc.floating {
                    fl.transparent_bg = trans;
                    st.invalidate();
                }
                drop(st);
                cv.queue_draw();
            }
        });
    }

    // Done pill Undo & Close buttons + AI Cancel button
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let tg_c = tongue.clone();
        btn_done_undo.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if st.doc.undo() {
                    st.invalidate();
                    st.invalidate_selection();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
            tg_c.show_mode("tools");
        });
    }
    {
        let tg_c = tongue.clone();
        btn_done_close.connect_clicked(move |_| {
            tg_c.show_mode("tools");
        });
    }
    {
        let get_t = active_tab.clone();
        let tg_c = tongue.clone();
        let cf_c = ai_cancel_flag.clone();
        let cards_c = ai_card_buttons.clone();
        let spin_c = ai_spinner.clone();
        let pbar_c = ai_progress_bar.clone();
        let plbl_c = ai_pct_lbl.clone();
        btn_ai_cancel.connect_clicked(move |_| {
            if let Some(flag) = cf_c.borrow_mut().take() {
                flag.store(true, Ordering::Relaxed);
            }
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().ai_busy = false;
            }
            spin_c.stop();
            pbar_c.set_visible(false);
            plbl_c.set_visible(false);
            for b in cards_c.iter() {
                b.set_sensitive(true);
            }
            tg_c.show_mode("tools");
        });
    }

    // Zoom tool Tongue buttons
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_tongue_100.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.user_panned_or_zoomed = true;
                st.zoom = 1.0;
                st.pan_x = 0.0;
                st.pan_y = 0.0;
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }

    let do_apply_crop = {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        Rc::new(move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if let Some((x, y, w, h)) = st.crop_rect.take() {
                    st.doc.crop_to_rect(x, y, w, h);
                    st.user_panned_or_zoomed = false;
                    st.invalidate();
                    st.invalidate_selection();
                } else if st.doc.crop_to_selection() {
                    st.user_panned_or_zoomed = false;
                    st.invalidate();
                    st.invalidate_selection();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        })
    };
    {
        let f = do_apply_crop.clone();
        btn_apply_crop.connect_clicked(move |_| f());
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_reset_step.connect_clicked(move |_| {
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().step_counter = 1;
                sy_c();
            }
        });
    }

    // ---- Wire Selection Banner Buttons ----
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_deselect.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.clear_selection();
                st.invalidate();
                st.invalidate_selection();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_sel_invert.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.invert_selection();
                st.invalidate_selection();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_sel_mask.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if st.doc.add_mask_from_selection() {
                    st.invalidate();
                    st.invalidate_selection();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_sel_to_layer.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                let n = st.doc.layers.len() + 1;
                if st.doc.copy_selection_to_new_layer(format!("{} {n}", tr(StrKey::NewLayerName))) {
                    st.invalidate();
                    st.invalidate_selection();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let f = do_apply_crop.clone();
        btn_sel_crop.connect_clicked(move |_| f());
    }

    // ---- Wire Live Text Tool ----
    {
        let update_text = {
            let get_t = active_tab.clone();
            let te = text_entry.clone();
            let fd = font_dd.clone();
            let fonts = system_fonts.clone();
            let fs = vb_font_size.clone();
            let tb = tgl_bold.clone();
            let ti = tgl_italic.clone();
            let tu = tgl_underline.clone();
            let cb = chk_text_bg.clone();
            Rc::new(move || {
                if let Some((st_rc, cv, _)) = get_t() {
                    let Ok(mut st) = st_rc.try_borrow_mut() else {
                        return;
                    };
                    st.text_spec.text = te.text().to_string();
                    st.text_spec.font_family = fonts
                        .get(fd.selected() as usize)
                        .cloned()
                        .unwrap_or_else(|| "Sans".to_string());
                    st.text_spec.font_size = fs.value();
                    st.text_spec.bold = tb.is_active();
                    st.text_spec.italic = ti.is_active();
                    st.text_spec.underline = tu.is_active();
                    st.text_spec.opaque_bg = cb.is_active();
                    st.text_spec.color = st.color1;
                    st.text_spec.bg_color = st.color2;
                    let spec_clone = st.text_spec.clone();
                    if let Some(ref mut ov) = st.active_text {
                        ov.spec = spec_clone;
                    } else if !spec_clone.text.is_empty() && st.tool == Tool::Text {
                        let cx = st.doc.width as f32 * 0.25;
                        let cy = st.doc.height as f32 * 0.35;
                        st.active_text = Some(crate::state::ActiveTextOverlay {
                            x: cx,
                            y: cy,
                            spec: spec_clone,
                        });
                    }
                    drop(st);
                    cv.queue_draw();
                }
            })
        };
        let u1 = update_text.clone();
        text_entry.connect_changed(move |_| u1());
        let u2 = update_text.clone();
        font_dd.connect_selected_notify(move |_| u2());
        let u3 = update_text.clone();
        vb_font_size.on_change(move |_| u3());
        let u4 = update_text.clone();
        tgl_bold.connect_toggled(move |_| u4());
        let u5 = update_text.clone();
        tgl_italic.connect_toggled(move |_| u5());
        let u6 = update_text.clone();
        tgl_underline.connect_toggled(move |_| u6());
        let u7 = update_text.clone();
        chk_text_bg.connect_toggled(move |_| u7());

        let commit_text = {
            let get_t = active_tab.clone();
            let sy_p = call_sync.clone();
            let te_p = text_entry.clone();
            Rc::new(move || {
                if let Some((st_rc, cv, _)) = get_t() {
                    let mut st = st_rc.borrow_mut();
                    if st.active_text.is_none() && !te_p.text().trim().is_empty() {
                        let mut spec = st.text_spec.clone();
                        spec.text = te_p.text().to_string();
                        spec.color = st.color1;
                        spec.bg_color = st.color2;
                        let cx = st.doc.width as f32 * 0.25;
                        let cy = st.doc.height as f32 * 0.35;
                        st.active_text = Some(crate::state::ActiveTextOverlay { x: cx, y: cy, spec });
                    }
                    st.commit_active_text(tr(StrKey::TextLayerPrefix));
                    drop(st);
                    te_p.set_text("");
                    cv.queue_draw();
                    sy_p();
                }
            })
        };
        let ct1 = commit_text.clone();
        btn_place_text.connect_clicked(move |_| ct1());
        let ct2 = commit_text.clone();
        text_entry.connect_activate(move |_| ct2());
    }

    // ---- Wire Colors, Popover Palette, HEX Input & Swatches ----
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let pop = palette_popover.clone();
        btn_fg_well.connect_clicked(move |_| {
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().active_color_slot = 1;
            }
            sy_c();
            pop.popup();
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let pop = palette_popover.clone();
        btn_bg_well.connect_clicked(move |_| {
            if let Some((st_rc, _, _)) = get_t() {
                st_rc.borrow_mut().active_color_slot = 2;
            }
            sy_c();
            pop.popup();
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        hex_entry.connect_activate(move |e| {
            let raw = e.text();
            let s = raw.trim().trim_start_matches('#');
            let parsed = if s.len() == 6 {
                u32::from_str_radix(s, 16).ok().map(|v| {
                    Rgba::rgb(((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8)
                })
            } else if s.len() == 8 {
                u32::from_str_radix(s, 16).ok().map(|v| {
                    Rgba::new(
                        ((v >> 24) & 0xFF) as u8,
                        ((v >> 16) & 0xFF) as u8,
                        ((v >> 8) & 0xFF) as u8,
                        (v & 0xFF) as u8,
                    )
                })
            } else {
                None
            };
            if let Some(col) = parsed {
                if let Some((st_rc, cv, _)) = get_t() {
                    st_rc.borrow_mut().set_active_color(col);
                    cv.queue_draw();
                    sy_c();
                }
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sync_f = syncing_ui.clone();
        let sy_c = call_sync.clone();
        color1_btn.connect_rgba_notify(move |btn| {
            if *sync_f.borrow() {
                return;
            }
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.active_color_slot = 1;
                st.set_active_color(gdk_to_rgba(btn.rgba()));
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sync_f = syncing_ui.clone();
        let sy_c = call_sync.clone();
        color2_btn.connect_rgba_notify(move |btn| {
            if *sync_f.borrow() {
                return;
            }
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.active_color_slot = 2;
                st.set_active_color(gdk_to_rgba(btn.rgba()));
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_swap.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                st_rc.borrow_mut().swap_colors();
                cv.queue_draw();
                sy_c();
            }
        });
    }
    for (col, sb) in swatch_buttons {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        sb.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                st_rc.borrow_mut().set_active_color(col);
                cv.queue_draw();
                sy_c();
            }
        });
        let rc = gtk4::GestureClick::new();
        rc.set_button(3);
        let get_r = active_tab.clone();
        let sy_r = call_sync.clone();
        rc.connect_pressed(move |_, _, _, _| {
            if let Some((st_rc, cv, _)) = get_r() {
                let mut st = st_rc.borrow_mut();
                st.color2 = col;
                if let Some(ref mut s) = st.doc.live_shape {
                    s.fill_color = col;
                    st.invalidate();
                }
                drop(st);
                cv.queue_draw();
                sy_r();
            }
        });
        sb.add_controller(rc);
    }

    // ---- Wire Inspector Tabs (Layers | AI), Layer Opacity, 8 Inline Adjustments, and Live FX ----
    for (idx, tab_name) in [(0usize, "layers"), (1, "ai")] {
        let is_c = inspector_stack.clone();
        insp_seg_btns[idx].connect_toggled(move |b| {
            if b.is_active() {
                is_c.set_visible_child_name(tab_name);
            }
        });
    }
    let sync_layers_toggle_btn: Rc<dyn Fn()> = {
        let btn = btn_layers_toggle.clone();
        let sv = split_view.clone();
        let syncing_btn = Rc::new(std::cell::Cell::new(false));
        let sb_c = syncing_btn.clone();
        let sv_t = sv.clone();
        btn.connect_toggled(move |b| {
            if sb_c.get() {
                return;
            }
            sv_t.set_show_sidebar(b.is_active());
        });
        Rc::new(move || {
            let collapsed_or_hidden = sv.is_collapsed() || !sv.shows_sidebar();
            btn.set_visible(collapsed_or_hidden);
            syncing_btn.set(true);
            btn.set_active(sv.shows_sidebar());
            syncing_btn.set(false);
        })
    };
    sync_layers_toggle_btn();
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_add_layer.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                let n = st.doc.layers.len() + 1;
                st.doc
                    .add_layer(format!("{} {n}", tr(StrKey::NewLayerName)), Rgba::TRANSPARENT);
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_add_adj.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.add_adjustment_layer(
                    tr(StrKey::LightingAndColor),
                    AdjustmentLayerParams::default(),
                );
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_add_mask.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if st.doc.selection.is_some() {
                    st.doc.add_mask_from_selection();
                    st.invalidate_selection();
                } else if st.doc.active_layer_ref().and_then(|l| l.mask.as_ref()).is_some() {
                    st.doc.invert_active_mask();
                } else {
                    st.doc.add_mask_to_active(true);
                }
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let ps_c = props_stack.clone();
        let sw_c = sw_fx_sh.clone();
        btn_fx.connect_clicked(move |_| {
            ps_c.set_visible_child_name("fx");
            sw_c.grab_focus();
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_dup_layer.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.duplicate_active_layer();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let sy_c = call_sync.clone();
        btn_del_layer.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                show_confirm_delete_layer_dialog(&win_c, st_rc, cv, sy_c.clone());
            }
        });
    }

    // Layer Opacity ValueBar (1 drag = 1 Undo step)
    {
        let get_t_s = active_tab.clone();
        let get_t_e = active_tab.clone();
        let sy_e = call_sync.clone();
        vb_layer_op.on_drag_hooks(
            move || {
                if let Some((st_rc, _, _)) = get_t_s() {
                    st_rc.borrow_mut().doc.begin_history_group();
                }
            },
            move || {
                if let Some((st_rc, _, _)) = get_t_e() {
                    st_rc.borrow_mut().doc.end_history_group();
                }
                sy_e();
            },
        );
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        vb_layer_op.on_change(move |v| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                let i = st.doc.active_layer;
                st.doc.set_layer_opacity(i, (v / 100.0) as f32);
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sync_f = syncing_ui.clone();
        blend_dd.connect_selected_notify(move |dd| {
            if *sync_f.borrow() {
                return;
            }
            if let (Some(&mode), Some((st_rc, cv, _))) = (BlendMode::ALL.get(dd.selected() as usize), get_t()) {
                let mut st = st_rc.borrow_mut();
                let i = st.doc.active_layer;
                st.doc.set_layer_blend_mode(i, mode);
                st.invalidate();
                drop(st);
                cv.queue_draw();
            }
        });
    }

    // Wire 8 Inline Adjustment ValueBars + Reset (1 drag = 1 Undo step, Reset = 1 Undo step)
    {
        let apply_adj = {
            let get_t = active_tab.clone();
            let e = vb_adj_exp.clone();
            let b = vb_adj_bri.clone();
            let c = vb_adj_con.clone();
            let s = vb_adj_sat.clone();
            let w = vb_adj_wrm.clone();
            let sh = vb_adj_sha.clone();
            let hi = vb_adj_hig.clone();
            let vg = vb_adj_vig.clone();
            Rc::new(move || {
                if let Some((st_rc, cv, _)) = get_t() {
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
                    let mut st = st_rc.borrow_mut();
                    st.doc.update_active_adjustment(params);
                    if st.adj_preview_dragging {
                        st.mark_adjustment_preview_dirty();
                    } else {
                        st.invalidate();
                    }
                    drop(st);
                    cv.queue_draw();
                }
            })
        };
        for vb in [
            &vb_adj_exp,
            &vb_adj_bri,
            &vb_adj_con,
            &vb_adj_sat,
            &vb_adj_wrm,
            &vb_adj_sha,
            &vb_adj_hig,
            &vb_adj_vig,
        ] {
            let get_s = active_tab.clone();
            let get_e = active_tab.clone();
            let sy_e = call_sync.clone();
            vb.on_drag_hooks(
                move || {
                    if let Some((st_rc, _, _)) = get_s() {
                        let mut st = st_rc.borrow_mut();
                        st.doc.begin_history_group();
                        st.begin_adjustment_preview();
                    }
                },
                move || {
                    if let Some((st_rc, cv, _)) = get_e() {
                        let mut st = st_rc.borrow_mut();
                        st.doc.end_history_group();
                        st.end_adjustment_preview();
                        drop(st);
                        cv.queue_draw();
                    }
                    sy_e();
                },
            );
            let f = apply_adj.clone();
            vb.on_change(move |_| f());
        }
        let get_r = active_tab.clone();
        let sy_r = call_sync.clone();
        btn_adj_reset.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_r() {
                let mut st = st_rc.borrow_mut();
                st.doc.seal_history_coalescing();
                st.doc.update_active_adjustment(AdjustmentLayerParams::default());
                st.doc.seal_history_coalescing();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_r();
            }
        });
    }

    // Wire 3 Inline Live Layer FX Controls + Reset (1 drag = 1 Undo step)
    {
        let apply_fx = {
            let get_t = active_tab.clone();
            let sync_f = syncing_ui.clone();
            let sw_sh = sw_fx_sh.clone();
            let vb_sh = vb_fx_sh.clone();
            let col_sh = col_fx_sh.clone();
            let sw_gl = sw_fx_gl.clone();
            let vb_gl = vb_fx_gl.clone();
            let col_gl = col_fx_gl.clone();
            let sw_st = sw_fx_st.clone();
            let vb_st = vb_fx_st.clone();
            let col_st = col_fx_st.clone();
            Rc::new(move || {
                if *sync_f.borrow() {
                    return;
                }
                if let Some((st_rc, cv, _)) = get_t() {
                    let cur = st_rc
                        .borrow()
                        .doc
                        .active_layer_ref()
                        .map(|l| l.effects)
                        .unwrap_or_default();
                    let fx = LayerEffects {
                        drop_shadow: sw_sh.is_active(),
                        shadow_blur: vb_sh.value().round() as u32,
                        shadow_color: gdk_to_rgba(col_sh.rgba()),
                        outer_glow: sw_gl.is_active(),
                        glow_radius: vb_gl.value().round() as u32,
                        glow_color: gdk_to_rgba(col_gl.rgba()),
                        stroke: sw_st.is_active(),
                        stroke_width: vb_st.value().round() as u32,
                        stroke_color: gdk_to_rgba(col_st.rgba()),
                        ..cur
                    };
                    let mut st = st_rc.borrow_mut();
                    st.doc.update_active_effects(fx);
                    st.invalidate();
                    drop(st);
                    cv.queue_draw();
                }
            })
        };

        for (sw, vb, col) in [
            (&sw_fx_sh, &vb_fx_sh, &col_fx_sh),
            (&sw_fx_gl, &vb_fx_gl, &col_fx_gl),
            (&sw_fx_st, &vb_fx_st, &col_fx_st),
        ] {
            let f1 = apply_fx.clone();
            let vb_vis = vb.root.clone();
            let sy_sw = call_sync.clone();
            let sync_f = syncing_ui.clone();
            sw.connect_active_notify(move |s| {
                vb_vis.set_visible(s.is_active());
                if *sync_f.borrow() {
                    return;
                }
                f1();
                sy_sw();
            });
            let f2 = apply_fx.clone();
            let sy_c = call_sync.clone();
            col.connect_rgba_notify(move |_| {
                f2();
                sy_c();
            });
            let get_s = active_tab.clone();
            let get_e = active_tab.clone();
            let sy_e = call_sync.clone();
            vb.on_drag_hooks(
                move || {
                    if let Some((st_rc, _, _)) = get_s() {
                        st_rc.borrow_mut().doc.begin_history_group();
                    }
                },
                move || {
                    if let Some((st_rc, _, _)) = get_e() {
                        st_rc.borrow_mut().doc.end_history_group();
                    }
                    sy_e();
                },
            );
            let f3 = apply_fx.clone();
            vb.on_change(move |_| f3());
        }

        let get_r = active_tab.clone();
        let sy_r = call_sync.clone();
        btn_fx_reset.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_r() {
                let mut st = st_rc.borrow_mut();
                st.doc.seal_history_coalescing();
                st.doc.update_active_effects(LayerEffects::default());
                st.doc.seal_history_coalescing();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_r();
            }
        });
    }

    // ---- Wire Undo/Redo, Transforms, AI BG Removal, Zoom ----
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_undo.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if st.doc.undo() {
                    st.invalidate();
                    st.invalidate_selection();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_redo.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if st.doc.redo() {
                    st.invalidate();
                    st.invalidate_selection();
                }
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_rot_cw.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.rotate_90_cw();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_rot_ccw.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.rotate_90_ccw();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_flip_h.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.flip_horizontal();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_flip_v.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.flip_vertical();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    let open_ai_bg = {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let sy_c = call_sync.clone();
        let bz_c = set_ai_busy.clone();
        Rc::new(move || {
            if let Some((st_rc, cv, _)) = get_t() {
                show_ai_bg_dialog(&win_c, &to_c, st_rc, cv, sy_c.clone(), bz_c.clone());
            }
        })
    };
    let open_transform_layer = {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let sy_c = call_sync.clone();
        Rc::new(move || {
            if let Some((st_rc, cv, _)) = get_t() {
                show_transform_layer_dialog(&win_c, st_rc, cv, sy_c.clone());
            }
        })
    };
    {
        let f = open_transform_layer.clone();
        btn_transform_layer.connect_clicked(move |_| f());
    }
    let do_ai_magic_erase = {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let sy_c = call_sync.clone();
        let bz_c = set_ai_busy.clone();
        Rc::new(move || {
            if let Some((st_rc, cv, _)) = get_t() {
                run_ai_magic_erase(&win_c, &to_c, st_rc, cv, sy_c.clone(), bz_c.clone());
            }
        })
    };
    {
        let f = do_ai_magic_erase.clone();
        btn_ai_erase_apply.connect_clicked(move |_| f());
    }
    {
        let f = do_ai_magic_erase.clone();
        btn_sel_ai_erase.connect_clicked(move |_| f());
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_ai_erase_clear.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                st_rc.borrow_mut().magic_erase_mask = None;
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_crop_cancel.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                st_rc.borrow_mut().crop_rect = None;
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_shape_cancel.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.live_shape = None;
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    let do_print = {
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let get_t = active_tab.clone();
        Rc::new(move || {
            if let Some((st_rc, _, _)) = get_t() {
                show_print_dialog(&win_c, &to_c, st_rc);
            }
        })
    };

    // Header AI button opens Inspector and switches to the AI tab
    {
        let sv_c = split_view.clone();
        let is_c = inspector_stack.clone();
        let b_ai_tab = insp_seg_btns[1].clone();
        let ref_c = refresh_ai_cards.clone();
        btn_ai_header.connect_clicked(move |_| {
            sv_c.set_show_sidebar(true);
            b_ai_tab.set_active(true);
            is_c.set_visible_child_name("ai");
            ref_c();
        });
    }

    // ---- Wire 5 AI Studio Cards (with real model download progress, real cancel, and disabling other cards while running) ----
    let download_models_then: Rc<dyn Fn(Vec<AiBgModel>, Box<dyn Fn()>)> = {
        let cf_c = ai_cancel_flag.clone();
        let prog_c = set_ai_progress.clone();
        let notice_c = show_tongue_notice.clone();
        let cards_c = ai_card_buttons.clone();
        let ref_c = refresh_ai_cards.clone();
        let tg_c = tongue.clone();
        let spin_c = ai_spinner.clone();
        let pbar_c = ai_progress_bar.clone();
        let plbl_c = ai_pct_lbl.clone();
        Rc::new(move |models: Vec<AiBgModel>, on_ready: Box<dyn Fn()>| {
            let missing: Vec<AiBgModel> = models
                .into_iter()
                .filter(|&m| resolve_installed_model(m).is_none())
                .collect();
            if missing.is_empty() {
                on_ready();
                return;
            }
            let cancel = Arc::new(AtomicBool::new(false));
            *cf_c.borrow_mut() = Some(cancel.clone());
            prog_c(tr(StrKey::AiDownloading), Some(0.0));

            enum DlMsg {
                Prog(f64),
                Done(Result<(), String>),
            }
            let (tx, rx) = std::sync::mpsc::channel::<DlMsg>();
            let cancel_bg = cancel.clone();
            std::thread::spawn(move || {
                let total_models = missing.len().max(1) as f64;
                for (mi, model) in missing.into_iter().enumerate() {
                    if cancel_bg.load(Ordering::Relaxed) {
                        let _ = tx.send(DlMsg::Done(Err("cancelled".into())));
                        return;
                    }
                    let tx_p = tx.clone();
                    let res = download_model(model, |dl, tot| {
                        let sub = if tot > 0 {
                            (dl as f64 / tot as f64).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let overall = (mi as f64 + sub) / total_models;
                        let _ = tx_p.send(DlMsg::Prog(overall));
                    });
                    if let Err(e) = res {
                        let _ = tx.send(DlMsg::Done(Err(e)));
                        return;
                    }
                }
                let _ = tx.send(DlMsg::Done(Ok(())));
            });

            let prog_t = prog_c.clone();
            let notice_t = notice_c.clone();
            let cards_t = cards_c.clone();
            let ref_t = ref_c.clone();
            let cf_t = cf_c.clone();
            let tg_t = tg_c.clone();
            let spin_t = spin_c.clone();
            let pbar_t = pbar_c.clone();
            let plbl_t = plbl_c.clone();
            let cancel_ui = cancel.clone();
            let cb_slot = RefCell::new(Some(on_ready));
            glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
                if cancel_ui.load(Ordering::Relaxed) {
                    return glib::ControlFlow::Break;
                }
                while let Ok(msg) = rx.try_recv() {
                    match msg {
                        DlMsg::Prog(f) => {
                            prog_t(tr(StrKey::AiDownloading), Some(f));
                        }
                        DlMsg::Done(res) => {
                            *cf_t.borrow_mut() = None;
                            spin_t.stop();
                            pbar_t.set_visible(false);
                            plbl_t.set_visible(false);
                            for b in cards_t.iter() {
                                b.set_sensitive(true);
                            }
                            ref_t();
                            match res {
                                Ok(()) => {
                                    tg_t.show_mode("tools");
                                    if let Some(f) = cb_slot.borrow_mut().take() {
                                        f();
                                    }
                                }
                                Err(e) => {
                                    notice_t(&format!("{}: {e}", tr(StrKey::ErrorTitle)), false, true);
                                }
                            }
                            return glib::ControlFlow::Break;
                        }
                    }
                }
                glib::ControlFlow::Continue
            });
        })
    };

    // Card 1: Remove Background (runs directly in background thread with Tongue progress + real Cancel + Done/Undo!)
    let run_ai_bg_direct: Rc<dyn Fn()> = {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let sy_c = call_sync.clone();
        let cf_c = ai_cancel_flag.clone();
        let prog_c = set_ai_progress.clone();
        let notice_c = show_tongue_notice.clone();
        let cards_c = ai_card_buttons.clone();
        let spin_c = ai_spinner.clone();
        let pbar_c = ai_progress_bar.clone();
        let plbl_c = ai_pct_lbl.clone();
        let fallback_dlg = open_ai_bg.clone();
        Rc::new(move || {
            let Some((st_rc, cv, _)) = get_t() else {
                return;
            };
            if !is_onnxruntime_available() {
                fallback_dlg();
                return;
            }
            let Some((model, model_path)) = resolve_best_bg_model() else {
                fallback_dlg();
                return;
            };
            if st_rc.borrow().doc.is_active_layer_locked() {
                show_original_protected_dialog(&win_c, st_rc, cv, sy_c.clone());
                return;
            }
            let src_buf = {
                let mut st = st_rc.borrow_mut();
                if st.ai_busy {
                    return;
                }
                st.ai_busy = true;
                st.doc
                    .active_layer_ref()
                    .map(|l| l.buffer.clone())
                    .unwrap_or_else(|| st.doc.composite())
            };
            let cancel = Arc::new(AtomicBool::new(false));
            *cf_c.borrow_mut() = Some(cancel.clone());
            prog_c(tr(StrKey::AiBgTitle), None);

            let (tx, rx) = std::sync::mpsc::channel::<Result<(PixelBuffer, PixelBuffer), String>>();
            let cancel_bg = cancel.clone();
            std::thread::spawn(move || {
                if cancel_bg.load(Ordering::Relaxed) {
                    return;
                }
                let res = compute_ai_foreground_mask_for(&src_buf, model, &model_path).map(|mask| {
                    let fg = defringe_foreground_with_mask(&src_buf, &mask);
                    (fg, mask)
                });
                if !cancel_bg.load(Ordering::Relaxed) {
                    let _ = tx.send(res);
                }
            });

            let notice_t = notice_c.clone();
            let cards_t = cards_c.clone();
            let cf_t = cf_c.clone();
            let spin_t = spin_c.clone();
            let pbar_t = pbar_c.clone();
            let plbl_t = plbl_c.clone();
            let sy_t = sy_c.clone();
            let cancel_ui = cancel.clone();
            glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                if cancel_ui.load(Ordering::Relaxed) {
                    return glib::ControlFlow::Break;
                }
                if let Ok(res) = rx.try_recv() {
                    *cf_t.borrow_mut() = None;
                    spin_t.stop();
                    pbar_t.set_visible(false);
                    plbl_t.set_visible(false);
                    for b in cards_t.iter() {
                        b.set_sensitive(true);
                    }
                    let mut st = st_rc.borrow_mut();
                    st.ai_busy = false;
                    match res {
                        Ok((fg, mask)) => {
                            st.doc.set_active_layer_bg_removed(fg, mask);
                            st.invalidate();
                            drop(st);
                            cv.queue_draw();
                            sy_t();
                            notice_t(tr(StrKey::AiDoneMask), true, false);
                        }
                        Err(e) => {
                            drop(st);
                            notice_t(&format!("{}: {e}", tr(StrKey::ErrorTitle)), false, true);
                        }
                    }
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            });
        })
    };

    {
        let dl = download_models_then.clone();
        let run_bg = run_ai_bg_direct.clone();
        btn_ai_card_bg.connect_clicked(move |_| {
            if resolve_best_bg_model().is_some() {
                run_bg();
            } else {
                let run_bg2 = run_bg.clone();
                dl(vec![AiBgModel::Ormbg1024], Box::new(move || run_bg2()));
            }
        });
    }
    // Card 2: Magic Eraser
    {
        let dl = download_models_then.clone();
        let get_t = active_tab.clone();
        let f_erase = do_ai_magic_erase.clone();
        let sel_fn = select_tool.clone();
        btn_ai_card_erase.connect_clicked(move |_| {
            let get_t2 = get_t.clone();
            let f_erase2 = f_erase.clone();
            let sel_fn2 = sel_fn.clone();
            dl(
                vec![AiBgModel::LamaInpaint],
                Box::new(move || {
                    if let Some((st_rc, _, _)) = get_t2() {
                        let has_target = st_rc
                            .borrow()
                            .magic_erase_mask
                            .as_ref()
                            .and_then(|m| m.bounds())
                            .is_some()
                            || st_rc.borrow().doc.selection.is_some();
                        if has_target {
                            f_erase2();
                            return;
                        }
                    }
                    sel_fn2(Tool::MagicEraser);
                }),
            );
        });
    }
    // Card 3: Smart Select
    {
        let dl = download_models_then.clone();
        let sel_fn = select_tool.clone();
        btn_ai_card_sam.connect_clicked(move |_| {
            let sel_fn2 = sel_fn.clone();
            dl(
                vec![AiBgModel::MobileSamEncoder, AiBgModel::MobileSamDecoder],
                Box::new(move || sel_fn2(Tool::SmartSelect)),
            );
        });
    }
    // Card 4: Super-Resolution Upscale
    {
        let dl = download_models_then.clone();
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let sy_c = call_sync.clone();
        btn_ai_card_up.connect_clicked(move |_| {
            let get_t2 = get_t.clone();
            let win_c2 = win_c.clone();
            let to_c2 = to_c.clone();
            let sy_c2 = sy_c.clone();
            dl(
                vec![AiBgModel::RealEsrganX4],
                Box::new(move || {
                    if let Some((st_rc, cv, _)) = get_t2() {
                        show_ai_upscale_dialog(&win_c2, &to_c2, st_rc, cv, sy_c2.clone());
                    }
                }),
            );
        });
    }
    // Card 5: Depth Bokeh
    {
        let dl = download_models_then.clone();
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let sy_c = call_sync.clone();
        let bz_c = set_ai_busy.clone();
        btn_ai_card_bokeh.connect_clicked(move |_| {
            let get_t2 = get_t.clone();
            let win_c2 = win_c.clone();
            let to_c2 = to_c.clone();
            let sy_c2 = sy_c.clone();
            let bz_c2 = bz_c.clone();
            dl(
                vec![AiBgModel::DepthAnythingV2],
                Box::new(move || {
                    if let Some((st_rc, cv, _)) = get_t2() {
                        show_ai_bokeh_dialog(&win_c2, &to_c2, st_rc, cv, sy_c2.clone(), bz_c2.clone());
                    }
                }),
            );
        });
    }

    // Header '+' new tab button
    {
        let mk = create_tab.clone();
        btn_header_new_tab.connect_clicked(move |_| {
            mk(Document::new(1280, 720, Rgba::WHITE, tr(StrKey::BackgroundLayer)));
        });
    }

    // Status Capsule Zoom controls (−, editable %, +, Fit)
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_zoom_out.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.user_panned_or_zoomed = true;
                st.zoom = (st.zoom / 1.25).clamp(0.1, 32.0);
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        btn_zoom_in.connect_clicked(move |_| {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.user_panned_or_zoomed = true;
                st.zoom = (st.zoom * 1.25).clamp(0.1, 32.0);
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        zoom_entry.connect_activate(move |entry| {
            let txt = entry.text();
            let cleaned = txt.trim().trim_end_matches('%').trim();
            if let Ok(pct) = cleaned.parse::<f64>() {
                if let Some((st_rc, cv, _)) = get_t() {
                    let mut st = st_rc.borrow_mut();
                    st.user_panned_or_zoomed = true;
                    st.zoom = (pct / 100.0).clamp(0.1, 32.0);
                    drop(st);
                    cv.queue_draw();
                    sy_c();
                }
            }
            if let Some(root) = entry.root().and_then(|r| r.downcast::<gtk4::Window>().ok()) {
                gtk4::prelude::GtkWindowExt::set_focus(&root, gtk4::Widget::NONE);
            }
        });
    }
    let do_fit_window = {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let free_c = compute_free_rect.clone();
        Rc::new(move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let vw = (cv.width() as f64).max(120.0);
                let vh = (cv.height() as f64).max(120.0);
                let free = free_c(&cv);
                let mut st = st_rc.borrow_mut();
                fit_document_to_free_rect(&mut st, vw, vh, free);
                st.user_panned_or_zoomed = false;
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        })
    };
    {
        let get_t = active_tab.clone();
        let free_c = compute_free_rect.clone();
        let sy_c = call_sync.clone();
        let refit_if_auto = Rc::new(move || {
            let get_t2 = get_t.clone();
            let free_c2 = free_c.clone();
            let sy_c2 = sy_c.clone();
            glib::idle_add_local_once(move || {
                if let Some((st_rc, cv, _)) = get_t2() {
                    let vw = cv.width() as f64;
                    let vh = cv.height() as f64;
                    if vw >= 100.0 && vh >= 100.0 {
                        let mut st = st_rc.borrow_mut();
                        if !st.user_panned_or_zoomed {
                            let free = free_c2(&cv);
                            fit_document_to_free_rect(&mut st, vw, vh, free);
                            drop(st);
                            cv.queue_draw();
                            sy_c2();
                        }
                    }
                }
            });
        });
        let r1 = refit_if_auto.clone();
        let sl1 = sync_layers_toggle_btn.clone();
        split_view.connect_show_sidebar_notify(move |_| {
            sl1();
            r1();
        });
        let r2 = refit_if_auto.clone();
        let sl2 = sync_layers_toggle_btn.clone();
        split_view.connect_collapsed_notify(move |_| {
            sl2();
            r2();
        });
    }
    {
        let f = do_fit_window.clone();
        btn_zoom_fit.connect_clicked(move |_| f());
    }
    {
        let f = do_fit_window.clone();
        btn_tongue_fit.connect_clicked(move |_| f());
    }

    // ---- File Dialogs: Save Editable Project (.ora via Ctrl+S) & Export Popover Card (Ctrl+Shift+E, DESIGN.md §9) ----
    let show_save_as = {
        let win_c = window.clone();
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let notice_c = show_tongue_notice.clone();
        Rc::new(move || {
            let Some((st_rc, cv, _)) = get_t() else {
                return;
            };
            let stem = st_rc
                .borrow()
                .doc
                .file_path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or("sadeem-project")
                .to_string();
            let dlg = FileDialog::builder()
                .title(tr(StrKey::SaveProject))
                .initial_name(&format!("{stem}.ora"))
                .build();
            let filters = gio::ListStore::new::<FileFilter>();
            for (name, pat) in [
                (tr(StrKey::EditableProjectOra), "*.ora"),
                ("PNG (*.png)", "*.png"),
                ("JPEG (*.jpg)", "*.jpg"),
                ("WebP (*.webp)", "*.webp"),
                ("TIFF (*.tiff)", "*.tiff"),
            ] {
                let f = FileFilter::new();
                f.set_name(Some(name));
                f.add_pattern(pat);
                filters.append(&f);
            }
            dlg.set_filters(Some(&filters));

            let sy_cb = sy_c.clone();
            let notice_cb = notice_c.clone();
            dlg.save(Some(&win_c), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(mut path) = file.path() {
                        if path.extension().is_none() {
                            path.set_extension("ora");
                        }
                        let mut st = st_rc.borrow_mut();
                        st.commit_active_text(tr(StrKey::TextLayerPrefix));
                        match st.doc.save_file(&path) {
                            Ok(()) => {
                                st.invalidate();
                                drop(st);
                                notice_cb(tr(StrKey::SavedOk), false, false);
                                cv.queue_draw();
                                sy_cb();
                            }
                            Err(e) => {
                                drop(st);
                                notice_cb(&format!("{}: {e}", tr(StrKey::ErrorTitle)), false, true);
                            }
                        }
                    }
                }
            });
        })
    };

    // Export Popover Card dropping from Export button (DESIGN.md §9 & 11-export.png)
    let export_popover = Popover::new();
    export_popover.set_parent(&btn_export);
    let exp_box = GtkBox::new(Orientation::Vertical, 10);
    exp_box.add_css_class("sadeem-export-card");

    let lbl_exp_hdr = Label::new(Some(tr(StrKey::ExportImage)));
    lbl_exp_hdr.set_xalign(0.0);
    lbl_exp_hdr.add_css_class("heading");
    exp_box.append(&lbl_exp_hdr);

    const EXP_FORMATS: &[(&str, &str)] = &[
        ("PNG", "png"),
        ("JPG", "jpg"),
        ("WebP", "webp"),
        ("ORA", "ora"),
        ("SVG", "svg"),
        ("PDF", "pdf"),
        ("TIFF", "tiff"),
        ("BMP", "bmp"),
        ("GIF", "gif"),
        ("ICO", "ico"),
    ];
    let exp_selected_idx = Rc::new(std::cell::Cell::new(0usize));
    let exp_orig_dims = Rc::new(std::cell::Cell::new((1280u32, 720u32)));
    let exp_ar_guard = Rc::new(std::cell::Cell::new(false));

    // Primary 3×2 format grid (PNG, JPG, WebP, ORA, SVG, PDF)
    let fmt_grid = Grid::new();
    fmt_grid.set_row_spacing(6);
    fmt_grid.set_column_spacing(6);
    fmt_grid.set_column_homogeneous(true);
    let mut fmt_tile_btns: Vec<Button> = Vec::with_capacity(EXP_FORMATS.len());
    for (idx, &(label, _)) in EXP_FORMATS.iter().take(6).enumerate() {
        let b = Button::with_label(label);
        b.add_css_class("sadeem-format-tile");
        if idx == 0 {
            b.add_css_class("sadeem-format-tile-active");
        }
        fmt_grid.attach(&b, (idx % 3) as i32, (idx / 3) as i32, 1, 1);
        fmt_tile_btns.push(b);
    }
    exp_box.append(&fmt_grid);

    // Compact secondary formats row (TIFF, BMP, GIF, ICO) so zero legacy export formats are lost
    let fmt_extra_row = GtkBox::new(Orientation::Horizontal, 4);
    fmt_extra_row.set_homogeneous(true);
    for &(label, _) in EXP_FORMATS.iter().skip(6) {
        let b = Button::with_label(label);
        b.add_css_class("sadeem-format-tile");
        fmt_extra_row.append(&b);
        fmt_tile_btns.push(b);
    }
    exp_box.append(&fmt_extra_row);

    let lbl_exp_note = Label::new(Some(tr(StrKey::FormatNotePng)));
    lbl_exp_note.set_xalign(0.0);
    lbl_exp_note.set_wrap(true);
    lbl_exp_note.add_css_class("sadeem-dim-text");
    exp_box.append(&lbl_exp_note);

    // Quality ValueBar (shown for JPG, WebP, PDF)
    let vb_exp_quality = ValueBar::new(tr(StrKey::ExportQuality), 10.0, 100.0, 1.0, 92.0, 0, "%");
    vb_exp_quality.root.set_visible(false);
    exp_box.append(&vb_exp_quality.root);

    // Scale preset segmented buttons + custom W × H with Keep Aspect
    let (exp_scale_box, exp_scale_btns) = make_seg(&["50%", "75%", "100%", "150%", "200%"]);
    exp_scale_box.set_homogeneous(true);
    exp_scale_btns[2].set_active(true);
    for b in &exp_scale_btns {
        b.set_hexpand(true);
    }
    exp_box.append(&exp_scale_box);

    let dims_edit_row = GtkBox::new(Orientation::Horizontal, 6);
    let sp_exp_w = SpinButton::with_range(1.0, 16384.0, 1.0);
    sp_exp_w.set_value(1280.0);
    sp_exp_w.set_hexpand(true);
    let lbl_x = Label::new(Some("×"));
    lbl_x.add_css_class("sadeem-dim-text");
    let sp_exp_h = SpinButton::with_range(1.0, 16384.0, 1.0);
    sp_exp_h.set_value(720.0);
    sp_exp_h.set_hexpand(true);
    dims_edit_row.append(&sp_exp_w);
    dims_edit_row.append(&lbl_x);
    dims_edit_row.append(&sp_exp_h);
    exp_box.append(&dims_edit_row);

    let exp_meta_row = GtkBox::new(Orientation::Horizontal, 8);
    let chk_exp_ar = CheckButton::with_label(tr(StrKey::KeepAspect));
    chk_exp_ar.set_active(true);
    chk_exp_ar.set_hexpand(true);
    let lbl_exp_dims = Label::new(Some("1280 × 720 px"));
    lbl_exp_dims.add_css_class("sadeem-dim-text");
    lbl_exp_dims.add_css_class("sadeem-tabular");
    lbl_exp_dims.set_direction(gtk4::TextDirection::Ltr);
    exp_meta_row.append(&chk_exp_ar);
    exp_meta_row.append(&lbl_exp_dims);
    exp_box.append(&exp_meta_row);

    let btn_do_export = Button::with_label(&format!("{} PNG", tr(StrKey::Export)));
    btn_do_export.add_css_class("sadeem-primary-btn");
    btn_do_export.set_hexpand(true);
    exp_box.append(&btn_do_export);

    export_popover.set_child(Some(&exp_box));

    let fmt_btns_rc = Rc::new(fmt_tile_btns);
    let refresh_export_ui: Rc<dyn Fn()> = {
        let sel_i = exp_selected_idx.clone();
        let btns = fmt_btns_rc.clone();
        let note_l = lbl_exp_note.clone();
        let vb_q = vb_exp_quality.root.clone();
        let cta = btn_do_export.clone();
        let sp_w = sp_exp_w.clone();
        let sp_h = sp_exp_h.clone();
        let l_dims = lbl_exp_dims.clone();
        let sc_box = exp_scale_box.clone();
        let d_row = dims_edit_row.clone();
        let chk_ar = chk_exp_ar.clone();
        Rc::new(move || {
            let idx = sel_i.get().min(EXP_FORMATS.len() - 1);
            for (i, b) in btns.iter().enumerate() {
                if i == idx {
                    b.add_css_class("sadeem-format-tile-active");
                } else {
                    b.remove_css_class("sadeem-format-tile-active");
                }
            }
            let (label, ext) = EXP_FORMATS[idx];
            let note = match ext {
                "png" => tr(StrKey::FormatNotePng),
                "jpg" => tr(StrKey::FormatNoteJpg),
                "webp" => tr(StrKey::FormatNoteWebp),
                "ora" => tr(StrKey::FormatNoteOra),
                "svg" => tr(StrKey::FormatNoteSvg),
                "pdf" => tr(StrKey::FormatNotePdf),
                "tiff" => "TIFF — Lossless print format",
                "bmp" => "BMP — Uncompressed bitmap",
                "gif" => "GIF — Indexed 256-color graphic",
                _ => "ICO — Application / favicon icon",
            };
            note_l.set_text(note);
            vb_q.set_visible(matches!(ext, "jpg" | "webp" | "pdf"));
            let is_ora = ext == "ora";
            sc_box.set_visible(!is_ora);
            d_row.set_visible(!is_ora);
            chk_ar.set_visible(!is_ora);
            l_dims.set_text(&format!(
                "{} × {} px",
                sp_w.value().round() as u32,
                sp_h.value().round() as u32
            ));
            cta.set_label(&format!("{} {label}", tr(StrKey::Export)));
        })
    };

    for (idx, b) in fmt_btns_rc.iter().enumerate() {
        let sel_i = exp_selected_idx.clone();
        let ref_e = refresh_export_ui.clone();
        b.connect_clicked(move |_| {
            sel_i.set(idx);
            ref_e();
        });
    }

    for (si, mult) in [0.5_f64, 0.75, 1.0, 1.5, 2.0].iter().copied().enumerate() {
        let dims_c = exp_orig_dims.clone();
        let guard_c = exp_ar_guard.clone();
        let sw = sp_exp_w.clone();
        let sh = sp_exp_h.clone();
        let ref_e = refresh_export_ui.clone();
        exp_scale_btns[si].connect_toggled(move |b| {
            if !b.is_active() {
                return;
            }
            let (ow, oh) = dims_c.get();
            guard_c.set(true);
            sw.set_value((ow as f64 * mult).round().max(1.0));
            sh.set_value((oh as f64 * mult).round().max(1.0));
            guard_c.set(false);
            ref_e();
        });
    }
    {
        let dims_c = exp_orig_dims.clone();
        let guard_c = exp_ar_guard.clone();
        let sh = sp_exp_h.clone();
        let chk = chk_exp_ar.clone();
        let ref_e = refresh_export_ui.clone();
        sp_exp_w.connect_value_changed(move |w| {
            if guard_c.get() {
                return;
            }
            if chk.is_active() {
                let (ow, oh) = dims_c.get();
                let ratio = ow as f64 / oh.max(1) as f64;
                guard_c.set(true);
                sh.set_value((w.value() / ratio).round().max(1.0));
                guard_c.set(false);
            }
            ref_e();
        });
    }
    {
        let dims_c = exp_orig_dims.clone();
        let guard_c = exp_ar_guard.clone();
        let sw = sp_exp_w.clone();
        let chk = chk_exp_ar.clone();
        let ref_e = refresh_export_ui.clone();
        sp_exp_h.connect_value_changed(move |h| {
            if guard_c.get() {
                return;
            }
            if chk.is_active() {
                let (ow, oh) = dims_c.get();
                let ratio = ow as f64 / oh.max(1) as f64;
                guard_c.set(true);
                sw.set_value((h.value() * ratio).round().max(1.0));
                guard_c.set(false);
            }
            ref_e();
        });
    }

    let open_export_dialog = {
        let get_t = active_tab.clone();
        let pop = export_popover.clone();
        let dims_c = exp_orig_dims.clone();
        let guard_c = exp_ar_guard.clone();
        let sw = sp_exp_w.clone();
        let sh = sp_exp_h.clone();
        let b100 = exp_scale_btns[2].clone();
        let ref_e = refresh_export_ui.clone();
        Rc::new(move || {
            if let Some((st_rc, _, _)) = get_t() {
                let (ow, oh) = {
                    let st = st_rc.borrow();
                    (st.doc.width, st.doc.height)
                };
                dims_c.set((ow, oh));
                guard_c.set(true);
                sw.set_value(ow as f64);
                sh.set_value(oh as f64);
                b100.set_active(true);
                guard_c.set(false);
                ref_e();
                pop.popup();
            }
        })
    };
    {
        let f = open_export_dialog.clone();
        btn_export.connect_clicked(move |_| f());
    }
    {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let pop = export_popover.clone();
        let sel_i = exp_selected_idx.clone();
        let vb_q = vb_exp_quality.clone();
        let sw = sp_exp_w.clone();
        let sh = sp_exp_h.clone();
        let notice_c = show_tongue_notice.clone();
        let sy_c = call_sync.clone();
        btn_do_export.connect_clicked(move |_| {
            let Some((st_rc, _, _)) = get_t() else {
                return;
            };
            pop.popdown();
            let (_, ext) = EXP_FORMATS[sel_i.get().min(EXP_FORMATS.len() - 1)];
            let ext_s = ext.to_string();
            let q = vb_q.value().round().clamp(10.0, 100.0) as u8;
            let tw = sw.value().round().max(1.0) as u32;
            let th = sh.value().round().max(1.0) as u32;

            let (comp, base_stem) = {
                let mut st = st_rc.borrow_mut();
                st.commit_active_text(tr(StrKey::TextLayerPrefix));
                st.doc.commit_overlays();
                let c = st.doc.composite();
                let stem = st
                    .doc
                    .file_path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .and_then(|s| s.to_str())
                    .unwrap_or("sadeem-artwork")
                    .to_string();
                (c, stem)
            };

            let fd = FileDialog::builder()
                .title(tr(StrKey::ExportImage))
                .initial_name(&format!("{base_stem}.{ext_s}"))
                .build();
            let filters = gio::ListStore::new::<FileFilter>();
            let f = FileFilter::new();
            f.set_name(Some(&format!("*.{ext_s}")));
            f.add_pattern(&format!("*.{ext_s}"));
            filters.append(&f);
            fd.set_filters(Some(&filters));

            let notice_s = notice_c.clone();
            let sy_s = sy_c.clone();
            fd.save(Some(&win_c), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(mut path) = file.path() {
                        if path.extension().is_none() {
                            path.set_extension(&ext_s);
                        }
                        let save_res = if ext_s == "ora" {
                            st_rc.borrow_mut().doc.save_file(&path)
                        } else {
                            let buf = if tw == comp.width && th == comp.height {
                                comp.clone()
                            } else {
                                comp.scale(tw, th, ResizeFilter::Bilinear)
                            };
                            buf.encode_format(&ext_s, q)
                                .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()))
                        };
                        match save_res {
                            Ok(()) => {
                                notice_s(tr(StrKey::SavedOk), false, false);
                                sy_s();
                            }
                            Err(e) => {
                                notice_s(&format!("{}: {e}", tr(StrKey::ErrorTitle)), false, true);
                            }
                        }
                    }
                }
            });
        });
    }

    let do_save = {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let notice_c = show_tongue_notice.clone();
        let save_as = show_save_as.clone();
        Rc::new(move || {
            let Some((st_rc, cv, _)) = get_t() else {
                return;
            };
            let (existing, needs_confirm) = {
                let st = st_rc.borrow();
                (st.doc.file_path.clone(), st.doc.needs_save_as_confirm)
            };
            if let Some(path) = existing {
                if needs_confirm {
                    // Protect original photo: first Save prompts Save As instead of silently overwriting
                    save_as();
                    return;
                }
                let mut st = st_rc.borrow_mut();
                st.commit_active_text(tr(StrKey::TextLayerPrefix));
                match st.doc.save_file(&path) {
                    Ok(()) => {
                        st.invalidate();
                        drop(st);
                        notice_c(tr(StrKey::SavedOk), false, false);
                        cv.queue_draw();
                        sy_c();
                    }
                    Err(e) => {
                        drop(st);
                        notice_c(&format!("{}: {e}", tr(StrKey::ErrorTitle)), false, true);
                    }
                }
            } else {
                save_as();
            }
        })
    };

    let do_open = {
        let win_c = window.clone();
        let get_t = active_tab.clone();
        let mk_tab = create_tab.clone();
        let sy_c = call_sync.clone();
        let to_c = toast_overlay.clone();
        Rc::new(move |as_layer: bool| {
            let dlg = FileDialog::builder()
                .title(if as_layer { tr(StrKey::ImportLayer) } else { tr(StrKey::Open) })
                .build();
            let f = FileFilter::new();
            f.set_name(Some("Images & Projects (*.png, *.jpg, *.webp, *.bmp, *.ora)"));
            for pat in ["*.png", "*.jpg", "*.jpeg", "*.webp", "*.bmp", "*.gif", "*.tif", "*.tiff", "*.ico", "*.ora"] {
                f.add_pattern(pat);
            }
            let filters = gio::ListStore::new::<FileFilter>();
            filters.append(&f);
            dlg.set_filters(Some(&filters));

            let get_cb = get_t.clone();
            let mk_cb = mk_tab.clone();
            let sy_cb = sy_c.clone();
            let to_cb = to_c.clone();
            dlg.open(Some(&win_c), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        if as_layer {
                            if let Some((st_rc, cv, _)) = get_cb() {
                                match PixelBuffer::load_file(&path) {
                                    Ok(buf) => {
                                        let lname = path
                                            .file_stem()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or(tr(StrKey::NewLayerName))
                                            .to_string();
                                        let mut st = st_rc.borrow_mut();
                                        st.doc.add_image_as_layer(lname, buf);
                                        st.invalidate();
                                        drop(st);
                                        cv.queue_draw();
                                        sy_cb();
                                    }
                                    Err(e) => to_cb.add_toast(adw::Toast::new(&e)),
                                }
                            }
                        } else {
                            // Opens in a NEW TAB without destroying existing work!
                            match Document::open_file(&path, tr(StrKey::BackgroundLayer)) {
                                Ok(doc) => mk_cb(doc),
                                Err(e) => to_cb.add_toast(adw::Toast::new(&e)),
                            }
                        }
                    }
                }
            });
        })
    };
    let open_new_canvas_dialog = {
        let win_c = window.clone();
        let mk_tab = create_tab.clone();
        Rc::new(move || {
            let dlg = adw::Dialog::builder()
                .title(tr(StrKey::NewCanvas))
                .content_width(340)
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
            let sp_w = SpinButton::with_range(16.0, 8192.0, 16.0);
            sp_w.set_value(1280.0);
            let sp_h = SpinButton::with_range(16.0, 8192.0, 16.0);
            sp_h.set_value(720.0);
            let bg_dd = DropDown::new(
                Some(StringList::new(&[tr(StrKey::WhiteBg), tr(StrKey::TransparentBg)])),
                gtk4::Expression::NONE,
            );
            grid.attach(&Label::new(Some(tr(StrKey::WidthPx))), 0, 0, 1, 1);
            grid.attach(&sp_w, 1, 0, 1, 1);
            grid.attach(&Label::new(Some(tr(StrKey::HeightPx))), 0, 1, 1, 1);
            grid.attach(&sp_h, 1, 1, 1, 1);
            grid.attach(&Label::new(Some(tr(StrKey::BackgroundLayer))), 0, 2, 1, 1);
            grid.attach(&bg_dd, 1, 2, 1, 1);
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
            let mk_ok = mk_tab.clone();
            b_ok.connect_clicked(move |_| {
                let nw = sp_w.value().round() as u32;
                let nh = sp_h.value().round() as u32;
                let bg = if bg_dd.selected() == 1 {
                    Rgba::TRANSPARENT
                } else {
                    Rgba::WHITE
                };
                d2.close();
                mk_ok(Document::new(nw, nh, bg, tr(StrKey::BackgroundLayer)));
            });
            dlg.present(Some(&win_c));
        })
    };

    // ---- Menu Actions ----
    add_window_action(&window, "new-canvas", {
        let f = open_new_canvas_dialog.clone();
        move || f()
    });
    add_window_action(&window, "new-tab", {
        let mk = create_tab.clone();
        move || mk(Document::new(1280, 720, Rgba::WHITE, tr(StrKey::BackgroundLayer)))
    });
    add_window_action(&window, "rotate-cw", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.rotate_90_cw();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "rotate-ccw", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.rotate_90_ccw();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "flip-h", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.flip_horizontal();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "flip-v", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.flip_vertical();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "flatten-all", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.flatten_layers(tr(StrKey::BackgroundLayer));
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "zoom-100", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.user_panned_or_zoomed = true;
                st.zoom = 1.0;
                st.pan_x = 0.0;
                st.pan_y = 0.0;
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "open-file", {
        let f = do_open.clone();
        move || f(false)
    });
    add_window_action(&window, "save-project", {
        let f = do_save.clone();
        move || f()
    });
    add_window_action(&window, "save-as", {
        let f = show_save_as.clone();
        move || f()
    });
    add_window_action(&window, "export-image", {
        let f = open_export_dialog.clone();
        move || f()
    });
    add_window_action(&window, "print-image", {
        let f = do_print.clone();
        move || f()
    });
    add_window_action(&window, "undo", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if st.doc.undo() { st.invalidate(); st.invalidate_selection(); }
                drop(st); cv.queue_draw(); sy_c();
            }
        }
    });
    add_window_action(&window, "redo", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                if st.doc.redo() { st.invalidate(); st.invalidate_selection(); }
                drop(st); cv.queue_draw(); sy_c();
            }
        }
    });
    add_window_action(&window, "new-layer", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                let n = st.doc.layers.len() + 1;
                st.doc.add_layer(format!("{} {n}", tr(StrKey::NewLayerName)), Rgba::TRANSPARENT);
                st.invalidate();
                drop(st); cv.queue_draw(); sy_c();
            }
        }
    });
    add_window_action(&window, "dup-layer", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.duplicate_active_layer();
                st.invalidate();
                drop(st); cv.queue_draw(); sy_c();
            }
        }
    });
    add_window_action(&window, "merge-down", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                let i = st.doc.active_layer;
                if st.doc.merge_layer_down(i) { st.invalidate(); }
                drop(st); cv.queue_draw(); sy_c();
            }
        }
    });
    add_window_action(&window, "transform-layer", {
        let f = open_transform_layer.clone();
        move || f()
    });
    add_window_action(&window, "import-layer", {
        let f = do_open.clone();
        move || f(true)
    });
    add_window_action(&window, "select-all", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.select_all();
                st.invalidate_selection();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "deselect", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.clear_selection();
                st.invalidate();
                st.invalidate_selection();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "invert-sel", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.invert_selection();
                st.invalidate_selection();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "resize-skew", {
        let win_c = window.clone();
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                show_resize_skew_dialog(&win_c, st_rc, cv, sy_c.clone());
            }
        }
    });
    add_window_action(&window, "rotate-180", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.rotate_180();
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "add-adj-layer", {
        let get_t = active_tab.clone();
        let sy_c = call_sync.clone();
        let sv_c = split_view.clone();
        let is_c = inspector_stack.clone();
        let b_lay = insp_seg_btns[0].clone();
        move || {
            sv_c.set_show_sidebar(true);
            b_lay.set_active(true);
            is_c.set_visible_child_name("layers");
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.doc.add_adjustment_layer(
                    tr(StrKey::LightingAndColor),
                    AdjustmentLayerParams::default(),
                );
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        }
    });
    add_window_action(&window, "layer-fx", {
        let sv_c = split_view.clone();
        let is_c = inspector_stack.clone();
        let ps_c = props_stack.clone();
        let b_lay = insp_seg_btns[0].clone();
        let sw_c = sw_fx_sh.clone();
        move || {
            sv_c.set_show_sidebar(true);
            b_lay.set_active(true);
            is_c.set_visible_child_name("layers");
            ps_c.set_visible_child_name("fx");
            sw_c.grab_focus();
        }
    });
    add_window_action(&window, "remove-bg", {
        let f = open_ai_bg.clone();
        move || f()
    });
    add_window_action(&window, "ai-magic-erase", {
        let get_t = active_tab.clone();
        let f_erase = do_ai_magic_erase.clone();
        let sel_fn = select_tool.clone();
        move || {
            if let Some((st_rc, _, _)) = get_t() {
                let has_target = st_rc
                    .borrow()
                    .magic_erase_mask
                    .as_ref()
                    .and_then(|m| m.bounds())
                    .is_some()
                    || st_rc.borrow().doc.selection.is_some();
                if has_target {
                    f_erase();
                    return;
                }
            }
            sel_fn(Tool::MagicEraser);
        }
    });
    add_window_action(&window, "ai-upscale", {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let sy_c = call_sync.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                show_ai_upscale_dialog(&win_c, &to_c, st_rc, cv, sy_c.clone());
            }
        }
    });
    add_window_action(&window, "ai-bokeh", {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let to_c = toast_overlay.clone();
        let sy_c = call_sync.clone();
        let bz_c = set_ai_busy.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                show_ai_bokeh_dialog(&win_c, &to_c, st_rc, cv, sy_c.clone(), bz_c.clone());
            }
        }
    });
    add_window_action(&window, "ai-smart-select", {
        let sel_fn = select_tool.clone();
        move || {
            sel_fn(Tool::SmartSelect);
        }
    });
    for (act_name, fx_kind) in [
        ("fx-blur", 0u8),
        ("fx-sharpen", 1),
        ("fx-invert", 2),
        ("fx-gray", 3),
        ("fx-sepia", 4),
    ] {
        let get_t = active_tab.clone();
        let win_c = window.clone();
        let sy_c = call_sync.clone();
        add_window_action(&window, act_name, move || {
            if let Some((st_rc, cv, _)) = get_t() {
                if st_rc.borrow().doc.is_active_layer_locked() {
                    show_original_protected_dialog(&win_c, st_rc, cv, sy_c.clone());
                    return;
                }
                let mut st = st_rc.borrow_mut();
                match fx_kind {
                    0 => st.doc.apply_blur(3),
                    1 => st.doc.apply_sharpen(0.8),
                    2 => st.doc.apply_invert(),
                    3 => st.doc.apply_grayscale(),
                    _ => st.doc.apply_sepia(),
                }
                st.invalidate();
                drop(st);
                cv.queue_draw();
                sy_c();
            }
        });
    }
    add_window_action(&window, "toggle-rulers", {
        let get_t = active_tab.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.show_rulers = !st.show_rulers;
                drop(st);
                cv.queue_draw();
            }
        }
    });
    add_window_action(&window, "toggle-grid", {
        let get_t = active_tab.clone();
        move || {
            if let Some((st_rc, cv, _)) = get_t() {
                let mut st = st_rc.borrow_mut();
                st.show_grid = !st.show_grid;
                drop(st);
                cv.queue_draw();
            }
        }
    });
    add_window_action(&window, "fit-window", {
        let f = do_fit_window.clone();
        move || f()
    });
    add_window_action(&window, "about", {
        let win_c = window.clone();
        move || {
            let about = adw::AboutDialog::builder()
                .application_name(tr(StrKey::AppTitle))
                .application_icon("org.sadeem.Paint")
                .version(env!("CARGO_PKG_VERSION"))
                .developer_name("Sadeem OS")
                .comments(tr(StrKey::AboutSummary))
                .website("https://github.com/saifdiv432/sadeem-paint")
                .license_type(gtk4::License::Gpl30)
                .build();
            about.present(Some(&win_c));
        }
    });

    // ---- Layout-Independent Global Keyboard Shortcuts (Capture Phase + XKB Keycodes for Arabic/RTL/All Layouts!) ----
    {
        let key_ctrl = EventControllerKey::new();
        key_ctrl.set_propagation_phase(PropagationPhase::Capture);
        let get_t = active_tab.clone();
        let sy_k = call_sync.clone();
        let save_k = do_save.clone();
        let export_k = open_export_dialog.clone();
        let print_k = do_print.clone();
        let open_k = do_open.clone();
        let mk_tab_k = create_tab.clone();
        let tr_layer_k = open_transform_layer.clone();
        let crop_k = do_apply_crop.clone();
        let magic_erase_k = do_ai_magic_erase.clone();
        let win_k = window.clone();
        let sel_k = select_tool.clone();

        key_ctrl.connect_key_pressed(move |_, key, keycode, mods| {
            let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);

            if matches!(key, gdk::Key::Shift_L | gdk::Key::Shift_R) {
                if let Some((st_rc, _, _)) = get_t() {
                    st_rc.borrow_mut().shift_held = true;
                }
            }

            // CRITICAL GTK4 FIX: Entry/SpinButton delegate focus to their inner `gtk4::Text` widget!
            // Always check `gtk4::Text` and ancestors so typing in ANY text field NEVER triggers shortcuts!
            let in_text_widget = is_editable_focus(&win_k);
            if !ctrl && in_text_widget {
                return glib::Propagation::Proceed;
            }

            let Some((st_rc, cv, _)) = get_t() else {
                return glib::Propagation::Proceed;
            };

            if key == gdk::Key::space && !ctrl {
                st_rc.borrow_mut().space_panning = true;
                return glib::Propagation::Stop;
            }

            // Resolve physical Latin letter regardless of active keyboard layout (Arabic / Russian / Persian / etc.)!
            let ch = physical_latin_key(key, keycode);
            let activate_tool = |target: Tool| {
                sel_k(target);
            };

            if ctrl {
                match ch {
                    Some('z') if shift => {
                        if in_text_widget {
                            return glib::Propagation::Proceed;
                        }
                        let mut st = st_rc.borrow_mut();
                        if st.doc.redo() { st.sam_cache = None; st.invalidate(); st.invalidate_selection(); }
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('z') => {
                        if in_text_widget {
                            return glib::Propagation::Proceed;
                        }
                        let mut st = st_rc.borrow_mut();
                        if st.doc.undo() { st.sam_cache = None; st.invalidate(); st.invalidate_selection(); }
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('y') => {
                        if in_text_widget {
                            return glib::Propagation::Proceed;
                        }
                        let mut st = st_rc.borrow_mut();
                        if st.doc.redo() { st.sam_cache = None; st.invalidate(); st.invalidate_selection(); }
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('s') if shift => { export_k(); return glib::Propagation::Stop; }
                    Some('e') if shift => { export_k(); return glib::Propagation::Stop; }
                    Some('s') => { save_k(); return glib::Propagation::Stop; }
                    Some('p') => { print_k(); return glib::Propagation::Stop; }
                    Some('o') => { open_k(false); return glib::Propagation::Stop; }
                    Some('n') if shift => {
                        let mut st = st_rc.borrow_mut();
                        let n = st.doc.layers.len() + 1;
                        st.doc.add_layer(format!("{} {n}", tr(StrKey::NewLayerName)), Rgba::TRANSPARENT);
                        st.invalidate();
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('n') => {
                        mk_tab_k(Document::new(1280, 720, Rgba::WHITE, tr(StrKey::BackgroundLayer)));
                        return glib::Propagation::Stop;
                    }
                    Some('j') => {
                        let mut st = st_rc.borrow_mut();
                        st.doc.duplicate_active_layer();
                        st.invalidate();
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('e') => {
                        let mut st = st_rc.borrow_mut();
                        let i = st.doc.active_layer;
                        if st.doc.merge_layer_down(i) { st.invalidate(); }
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('t') => {
                        tr_layer_k();
                        return glib::Propagation::Stop;
                    }
                    Some('i') if shift => {
                        let mut st = st_rc.borrow_mut();
                        st.doc.invert_selection();
                        st.invalidate_selection();
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('a') => {
                        if in_text_widget {
                            return glib::Propagation::Proceed;
                        }
                        let mut st = st_rc.borrow_mut();
                        st.doc.select_all();
                        st.invalidate_selection();
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('d') => {
                        let mut st = st_rc.borrow_mut();
                        st.doc.clear_selection();
                        st.sam_points.clear();
                        st.invalidate();
                        st.invalidate_selection();
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('c') => {
                        if in_text_widget {
                            return glib::Propagation::Proceed;
                        }
                        if let Some(buf) = st_rc.borrow().doc.copy_selection() {
                            if let Ok(png) = buf.to_png_bytes() {
                                if let Some(disp) = gdk::Display::default() {
                                    let bytes = glib::Bytes::from_owned(png);
                                    if let Ok(tex) = gdk::Texture::from_bytes(&bytes) {
                                        disp.clipboard().set_texture(&tex);
                                    }
                                }
                            }
                        }
                        return glib::Propagation::Stop;
                    }
                    Some('x') => {
                        if in_text_widget {
                            return glib::Propagation::Proceed;
                        }
                        if st_rc.borrow().doc.is_active_layer_locked() {
                            show_original_protected_dialog(&win_k, st_rc, cv, sy_k.clone());
                            return glib::Propagation::Stop;
                        }
                        let mut st = st_rc.borrow_mut();
                        if let Some(buf) = st.doc.copy_selection() {
                            if let Ok(png) = buf.to_png_bytes() {
                                if let Some(disp) = gdk::Display::default() {
                                    let bytes = glib::Bytes::from_owned(png);
                                    if let Ok(tex) = gdk::Texture::from_bytes(&bytes) {
                                        disp.clipboard().set_texture(&tex);
                                    }
                                }
                            }
                            let bg = st.color2;
                            st.doc.delete_selection_pixels(bg);
                            st.invalidate();
                        }
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    Some('v') => {
                        if in_text_widget {
                            return glib::Propagation::Proceed;
                        }
                        if let Some(disp) = gdk::Display::default() {
                            let st_p = st_rc.clone();
                            let cv_p = cv.clone();
                            let sy_p = sy_k.clone();
                            disp.clipboard().read_texture_async(gio::Cancellable::NONE, move |res| {
                                if let Ok(Some(tex)) = res {
                                    let png = tex.save_to_png_bytes();
                                    if let Ok(buf) = PixelBuffer::from_image_bytes(png.as_ref()) {
                                        let mut st = st_p.borrow_mut();
                                        let n = st.doc.layers.len() + 1;
                                        st.doc.add_image_as_layer(format!("{} {n}", tr(StrKey::Paste)), buf);
                                        st.invalidate();
                                        drop(st);
                                        cv_p.queue_draw();
                                        sy_p();
                                    }
                                }
                            });
                        }
                        return glib::Propagation::Stop;
                    }
                    _ => match key {
                        gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => {
                            let mut st = st_rc.borrow_mut();
                            st.user_panned_or_zoomed = true;
                            st.zoom = (st.zoom * 1.25).clamp(0.1, 32.0);
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        gdk::Key::minus | gdk::Key::KP_Subtract => {
                            let mut st = st_rc.borrow_mut();
                            st.user_panned_or_zoomed = true;
                            st.zoom = (st.zoom / 1.25).clamp(0.1, 32.0);
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        gdk::Key::_0 | gdk::Key::KP_0 => {
                            let mut st = st_rc.borrow_mut();
                            st.user_panned_or_zoomed = true;
                            st.zoom = 1.0; st.pan_x = 0.0; st.pan_y = 0.0;
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        _ => {}
                    },
                }
            } else {
                // Single-key Photoshop / Photopea tool & brush shortcuts (layout-independent!)
                if let Some(c) = ch {
                    match c {
                        'v' => { activate_tool(Tool::Move); return glib::Propagation::Stop; }
                        'q' => { activate_tool(Tool::SmartSelect); return glib::Propagation::Stop; }
                        'm' => { activate_tool(Tool::SelectRect); return glib::Propagation::Stop; }
                        'l' => { activate_tool(Tool::SelectLasso); return glib::Propagation::Stop; }
                        'w' => { activate_tool(Tool::MagicWand); return glib::Propagation::Stop; }
                        'b' => { activate_tool(Tool::Brush); return glib::Propagation::Stop; }
                        'e' => { activate_tool(Tool::Eraser); return glib::Propagation::Stop; }
                        'k' => { activate_tool(Tool::MagicEraser); return glib::Propagation::Stop; }
                        'g' => { activate_tool(Tool::Fill); return glib::Propagation::Stop; }
                        't' => { activate_tool(Tool::Text); return glib::Propagation::Stop; }
                        'u' => { activate_tool(Tool::Shape); return glib::Propagation::Stop; }
                        'i' => { activate_tool(Tool::Eyedropper); return glib::Propagation::Stop; }
                        'n' => { activate_tool(Tool::StepStamp); return glib::Propagation::Stop; }
                        'r' => { activate_tool(Tool::BlurBrush); return glib::Propagation::Stop; }
                        'c' => { activate_tool(Tool::Crop); return glib::Propagation::Stop; }
                        'z' => { activate_tool(Tool::Zoom); return glib::Propagation::Stop; }
                        'x' => {
                            st_rc.borrow_mut().swap_colors();
                            cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        'd' => {
                            let mut st = st_rc.borrow_mut();
                            st.color1 = Rgba::BLACK;
                            st.color2 = Rgba::WHITE;
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        '[' => {
                            let mut st = st_rc.borrow_mut();
                            st.brush_size = (st.brush_size - 2.0).max(1.0);
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        ']' => {
                            let mut st = st_rc.borrow_mut();
                            st.brush_size = (st.brush_size + 2.0).min(200.0);
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        _ => {}
                    }
                }
                match key {
                    gdk::Key::Up | gdk::Key::Down | gdk::Key::Left | gdk::Key::Right => {
                        let is_move = st_rc.borrow().tool == Tool::Move;
                        if is_move {
                            let step = if shift { 10 } else { 1 };
                            let (ndx, ndy) = match key {
                                gdk::Key::Up => (0, -step),
                                gdk::Key::Down => (0, step),
                                gdk::Key::Left => (-step, 0),
                                _ => (step, 0),
                            };
                            let mut st = st_rc.borrow_mut();
                            if let Some(ref mut ov) = st.active_text {
                                ov.x += ndx as f32;
                                ov.y += ndy as f32;
                                drop(st); cv.queue_draw(); sy_k();
                                return glib::Propagation::Stop;
                            } else if let Some(ref mut sh) = st.doc.live_shape {
                                sh.translate(ndx as f32, ndy as f32);
                                st.invalidate();
                                drop(st); cv.queue_draw(); sy_k();
                                return glib::Propagation::Stop;
                            } else if let Some(ref mut fl) = st.doc.floating {
                                fl.x += ndx;
                                fl.y += ndy;
                                st.invalidate();
                                drop(st); cv.queue_draw(); sy_k();
                                return glib::Propagation::Stop;
                            } else if st.doc.is_active_layer_locked() {
                                drop(st);
                                show_original_protected_dialog(&win_k, st_rc, cv, sy_k.clone());
                                return glib::Propagation::Stop;
                            } else if st.doc.translate_active_layer(ndx, ndy) {
                                st.invalidate();
                                drop(st); cv.queue_draw(); sy_k();
                                return glib::Propagation::Stop;
                            }
                        }
                    }
                    gdk::Key::x | gdk::Key::X => {
                        st_rc.borrow_mut().swap_colors();
                        cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::bracketleft => {
                        let mut st = st_rc.borrow_mut();
                        st.brush_size = (st.brush_size - 2.0).max(1.0);
                        drop(st); sy_k();
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::bracketright => {
                        let mut st = st_rc.borrow_mut();
                        st.brush_size = (st.brush_size + 2.0).min(200.0);
                        drop(st); sy_k();
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::Delete | gdk::Key::BackSpace => {
                        let has_sel = st_rc.borrow().doc.selection.is_some();
                        let has_overlay = {
                            let st = st_rc.borrow();
                            st.doc.live_shape.is_some() || st.active_text.is_some()
                        };
                        if has_overlay {
                            let mut st = st_rc.borrow_mut();
                            st.doc.live_shape = None;
                            st.active_text = None;
                            st.text_spec.text.clear();
                            st.invalidate();
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                        if has_sel {
                            if st_rc.borrow().doc.is_active_layer_locked() {
                                show_original_protected_dialog(&win_k, st_rc, cv, sy_k.clone());
                                return glib::Propagation::Stop;
                            }
                            let mut st = st_rc.borrow_mut();
                            let bg = st.color2;
                            if st.doc.delete_selection_pixels(bg) {
                                st.sam_cache = None;
                                st.invalidate();
                                drop(st); cv.queue_draw(); sy_k();
                                return glib::Propagation::Stop;
                            }
                        } else {
                            // No selection active: confirm safely before deleting the active layer!
                            show_confirm_delete_layer_dialog(&win_k, st_rc, cv, sy_k.clone());
                            return glib::Propagation::Stop;
                        }
                    }
                    gdk::Key::Return | gdk::Key::KP_Enter => {
                        let has_magic = st_rc
                            .borrow()
                            .magic_erase_mask
                            .as_ref()
                            .and_then(|m| m.bounds())
                            .is_some();
                        if has_magic {
                            magic_erase_k();
                            return glib::Propagation::Stop;
                        }
                        let has_crop = st_rc.borrow().crop_rect.is_some();
                        if has_crop {
                            crop_k();
                            return glib::Propagation::Stop;
                        }
                        let mut st = st_rc.borrow_mut();
                        if st.doc.live_shape.is_some() || st.doc.floating.is_some() {
                            st.doc.commit_overlays();
                            st.invalidate();
                            drop(st); cv.queue_draw(); sy_k();
                            return glib::Propagation::Stop;
                        }
                    }
                    gdk::Key::Escape => {
                        let mut st = st_rc.borrow_mut();
                        st.doc.live_shape = None;
                        st.doc.clear_selection();
                        st.crop_rect = None;
                        st.active_text = None;
                        st.magic_erase_mask = None;
                        st.sam_points.clear();
                        st.invalidate();
                        st.invalidate_selection();
                        drop(st); cv.queue_draw(); sy_k();
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
            }
            glib::Propagation::Proceed
        });

        let get_kr = active_tab.clone();
        key_ctrl.connect_key_released(move |_, key, _, _| {
            if let Some((st_rc, _, _)) = get_kr() {
                if key == gdk::Key::space {
                    st_rc.borrow_mut().space_panning = false;
                }
                if matches!(key, gdk::Key::Shift_L | gdk::Key::Shift_R) {
                    st_rc.borrow_mut().shift_held = false;
                }
            }
        });
        window.add_controller(key_ctrl);
    }

    // ---- Unsaved Changes Confirmation Guard across all open tabs ----
    {
        let tb_cl = tabs.clone();
        let save_cl = do_save.clone();
        let allow_close = Rc::new(RefCell::new(false));
        window.connect_close_request(move |win| {
            let any_dirty = tb_cl.borrow().values().any(|td| td.state.borrow().doc.dirty);
            if *allow_close.borrow() || !any_dirty {
                return glib::Propagation::Proceed;
            }
            let dlg = adw::AlertDialog::new(Some(tr(StrKey::UnsavedTitle)), Some(tr(StrKey::UnsavedBody)));
            dlg.add_response("cancel", tr(StrKey::Cancel));
            dlg.add_response("discard", tr(StrKey::Discard));
            dlg.add_response("save", tr(StrKey::Save));
            dlg.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
            dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);
            dlg.set_default_response(Some("save"));
            dlg.set_close_response("cancel");

            let win_c = win.clone();
            let allow_c = allow_close.clone();
            let save_c = save_cl.clone();
            dlg.connect_response(None, move |_, resp| match resp {
                "discard" => {
                    *allow_c.borrow_mut() = true;
                    win_c.close();
                }
                "save" => {
                    save_c();
                }
                _ => {}
            });
            dlg.present(Some(win));
            glib::Propagation::Stop
        });
    }

    let _ = icons::ICON_BRUSH; // ensure module linked cleanly
    window
}

fn add_window_action<F: Fn() + 'static>(win: &adw::ApplicationWindow, name: &str, f: F) {
    let act = gio::SimpleAction::new(name, None);
    act.connect_activate(move |_, _| f());
    win.add_action(&act);
}

fn is_editable_focus(win: &adw::ApplicationWindow) -> bool {
    let Some(w) = gtk4::prelude::GtkWindowExt::focus(win) else {
        return false;
    };
    w.is::<gtk4::Text>()
        || w.is::<Entry>()
        || w.is::<SpinButton>()
        || w.ancestor(Entry::static_type()).is_some()
        || w.ancestor(SpinButton::static_type()).is_some()
}

/// Resolve physical QWERTY Latin key regardless of active keyboard layout (Arabic / Persian / Russian / etc.)
/// using standard Linux XKB/evdev hardware keycodes so Ctrl+Z, Ctrl+S, V, B, E, etc. ALWAYS work!
fn physical_latin_key(key: gdk::Key, keycode: u32) -> Option<char> {
    if let Some(u) = key.to_unicode() {
        let low = u.to_ascii_lowercase();
        if low.is_ascii_lowercase() || low == '[' || low == ']' {
            return Some(low);
        }
    }
    match keycode {
        24 => Some('q'),
        25 => Some('w'),
        26 => Some('e'),
        27 => Some('r'),
        28 => Some('t'),
        29 => Some('y'),
        30 => Some('u'),
        31 => Some('i'),
        32 => Some('o'),
        33 => Some('p'),
        34 => Some('['),
        35 => Some(']'),
        38 => Some('a'),
        39 => Some('s'),
        40 => Some('d'),
        41 => Some('f'),
        42 => Some('g'),
        43 => Some('h'),
        44 => Some('j'),
        45 => Some('k'),
        46 => Some('l'),
        52 => Some('z'),
        53 => Some('x'),
        54 => Some('c'),
        55 => Some('v'),
        56 => Some('b'),
        57 => Some('n'),
        58 => Some('m'),
        _ => None,
    }
}
