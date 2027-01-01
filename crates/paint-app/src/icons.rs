//! Custom crisp 16x16 symbolic SVG tool & shape icons designed for Sadeem Paint.
//! Uses `currentColor` with zero literal hex/rgb colors so GTK4's symbolic IconTheme
//! automatically recolors every icon with `--sadeem-tx` in Dark & Light themes and white when active.

use gtk4::gdk;
use gtk4::Image;
use sadeem_paint_core::shapes::ShapeKind;

/// Build a GTK4 symbolic Image for a given ShapeKind (auto-colored via CSS `color`).
pub fn shape_icon_widget(kind: ShapeKind, size: i32) -> Image {
    let img = Image::from_icon_name(shape_icon_name(kind));
    img.set_pixel_size(size);
    img
}

/// Register all Sadeem Paint custom symbolic tool & shape icons into cache dir once at startup
/// so GTK4's native IconTheme recolors EVERY `-symbolic.svg` icon with the widget's CSS text color.
pub fn register_custom_icon_theme() {
    let dir = icon_theme_dir();
    let apps_dir = dir.join("hicolor/scalable/actions");
    if std::fs::create_dir_all(&apps_dir).is_ok() {
        for &(name, body) in ALL_TOOL_SVGS {
            let path = apps_dir.join(format!("{name}.svg"));
            let full = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\" viewBox=\"0 0 16 16\">{body}</svg>"
            );
            let _ = std::fs::write(path, full);
        }
        for &kind in ShapeKind::ALL {
            let name = shape_icon_name(kind);
            let body = shape_preview_svg(kind);
            let path = apps_dir.join(format!("{name}.svg"));
            let full = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\" viewBox=\"0 0 16 16\">{body}</svg>"
            );
            let _ = std::fs::write(path, full);
        }
        let index_path = dir.join("hicolor/index.theme");
        let _ = std::fs::write(
            index_path,
            "[Icon Theme]\nName=Hicolor\nDirectories=scalable/actions\n\n[scalable/actions]\nSize=16\nType=Scalable\n",
        );
        if let Some(disp) = gdk::Display::default() {
            let theme = gtk4::IconTheme::for_display(&disp);
            theme.add_search_path(&dir);
        }
    }
}

fn icon_theme_dir() -> std::path::PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            let h = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            std::path::PathBuf::from(h).join(".cache")
        });
    base.join("sadeem-paint-icons-v6")
}

pub fn shape_icon_name(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Line => "sadeem-shape-line-symbolic",
        ShapeKind::Curve => "sadeem-shape-curve-symbolic",
        ShapeKind::Rectangle => "sadeem-shape-rect-symbolic",
        ShapeKind::RoundedRect => "sadeem-shape-rrect-symbolic",
        ShapeKind::Ellipse => "sadeem-shape-ellipse-symbolic",
        ShapeKind::Triangle => "sadeem-shape-tri-symbolic",
        ShapeKind::RightTriangle => "sadeem-shape-rtri-symbolic",
        ShapeKind::Diamond => "sadeem-shape-diamond-symbolic",
        ShapeKind::Pentagon => "sadeem-shape-pentagon-symbolic",
        ShapeKind::Hexagon => "sadeem-shape-hexagon-symbolic",
        ShapeKind::ArrowRight => "sadeem-shape-arrow-r-symbolic",
        ShapeKind::ArrowLeft => "sadeem-shape-arrow-l-symbolic",
        ShapeKind::ArrowUp => "sadeem-shape-arrow-u-symbolic",
        ShapeKind::ArrowDown => "sadeem-shape-arrow-d-symbolic",
        ShapeKind::Star4 => "sadeem-shape-star4-symbolic",
        ShapeKind::Star5 => "sadeem-shape-star5-symbolic",
        ShapeKind::Star6 => "sadeem-shape-star6-symbolic",
        ShapeKind::CalloutRect => "sadeem-shape-callout-r-symbolic",
        ShapeKind::CalloutOval => "sadeem-shape-callout-o-symbolic",
        ShapeKind::Heart => "sadeem-shape-heart-symbolic",
        ShapeKind::Lightning => "sadeem-shape-lightning-symbolic",
        ShapeKind::Polygon => "sadeem-shape-polygon-symbolic",
    }
}

pub const ICON_MOVE: &str = "sadeem-move-symbolic";
pub const ICON_SELECT_RECT: &str = "sadeem-select-rect-symbolic";
pub const ICON_SELECT_LASSO: &str = "sadeem-select-lasso-symbolic";
pub const ICON_MAGIC_WAND: &str = "sadeem-magic-wand-symbolic";
pub const ICON_BRUSH: &str = "sadeem-brush-symbolic";
pub const ICON_ERASER: &str = "sadeem-eraser-symbolic";
pub const ICON_FILL: &str = "sadeem-fill-symbolic";
pub const ICON_GRADIENT: &str = "sadeem-gradient-symbolic";
pub const ICON_TEXT: &str = "sadeem-text-symbolic";
pub const ICON_SHAPES: &str = "sadeem-shapes-symbolic";
pub const ICON_EYEDROPPER: &str = "sadeem-eyedropper-symbolic";
pub const ICON_STEP_STAMP: &str = "sadeem-step-stamp-symbolic";
pub const ICON_BLUR_DROP: &str = "sadeem-blur-drop-symbolic";
pub const ICON_CROP: &str = "sadeem-crop-symbolic";
#[allow(dead_code)]
pub const ICON_ZOOM: &str = "sadeem-zoom-symbolic";
#[allow(dead_code)]
pub const ICON_LOCK: &str = "sadeem-lock-symbolic";
#[allow(dead_code)]
pub const ICON_UNLOCK: &str = "sadeem-unlock-symbolic";
pub const ICON_MASK: &str = "sadeem-mask-symbolic";
pub const ICON_ADJUSTMENT: &str = "sadeem-adjustment-symbolic";
pub const ICON_FX: &str = "sadeem-fx-symbolic";
pub const ICON_SMART_SELECT: &str = "sadeem-smart-select-symbolic";
pub const ICON_MAGIC_ERASER: &str = "sadeem-magic-eraser-symbolic";
pub const ICON_AI_STUDIO: &str = "sadeem-ai-studio-symbolic";
#[allow(dead_code)]
pub const ICON_DESELECT: &str = "sadeem-deselect-symbolic";

const ALL_TOOL_SVGS: &[(&str, &str)] = &[
    (
        ICON_MOVE,
        r##"<path fill="currentColor" d="M8 1 L10.6 4 H8.8 V7.2 H12 V5.4 L15 8 L12 10.6 V8.8 H8.8 V12 H10.6 L8 15 L5.4 12 H7.2 V8.8 H4 V10.6 L1 8 L4 5.4 V7.2 H7.2 V4 H5.4 Z"/>"##,
    ),
    (
        ICON_SELECT_RECT,
        r##"<path fill="currentColor" d="M2 2 H5 V3.6 H3.6 V5 H2 Z M6.5 2 H9.5 V3.6 H6.5 Z M11 2 H14 V5 H12.4 V3.6 H11 Z M12.4 6.5 H14 V9.5 H12.4 Z M12.4 11 H14 V14 H11 V12.4 H12.4 Z M6.5 12.4 H9.5 V14 H6.5 Z M2 11 H3.6 V12.4 H5 V14 H2 Z M2 6.5 H3.6 V9.5 H2 Z"/>"##,
    ),
    (
        ICON_SELECT_LASSO,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M8 2 C4.2 2 1.5 4.4 1.5 7.4 C1.5 9.6 3.0 11.3 5.2 12.0 L4.1 14.5 L5.6 15.1 L6.7 12.4 C7.1 12.5 7.6 12.6 8 12.6 C11.8 12.6 14.5 10.2 14.5 7.3 C14.5 4.4 11.8 2 8 2 Z M8 3.6 C10.8 3.6 12.9 5.3 12.9 7.3 C12.9 9.4 10.8 11.0 8 11.0 C5.2 11.0 3.1 9.4 3.1 7.4 C3.1 5.3 5.2 3.6 8 3.6 Z"/>"##,
    ),
    (
        ICON_MAGIC_WAND,
        r##"<path fill="currentColor" d="M1.6 13.0 L9.4 5.2 L10.8 6.6 L3.0 14.4 Z M12.2 1.2 L12.8 3.0 L14.6 3.6 L12.8 4.2 L12.2 6.0 L11.6 4.2 L9.8 3.6 L11.6 3.0 Z M7.0 2.0 A1.0 1.0 0 1 0 7.0 4.0 A1.0 1.0 0 1 0 7.0 2.0 Z M13.4 8.0 A1.0 1.0 0 1 0 13.4 10.0 A1.0 1.0 0 1 0 13.4 8.0 Z"/>"##,
    ),
    (
        ICON_BRUSH,
        r##"<path fill="currentColor" d="M13.6 2.4 C14.2 3.0 14.2 4.0 13.5 4.7 L8.3 9.9 L6.1 7.7 L11.3 2.5 C12.0 1.8 13.0 1.8 13.6 2.4 Z M5.8 8.3 C4.3 8.7 3.6 9.8 3.4 11.3 C3.2 12.3 2.4 12.9 1.8 13.2 C3.4 14.1 5.7 13.8 6.8 12.6 C7.6 11.7 7.8 10.6 7.6 10.0 Z"/>"##,
    ),
    (
        ICON_ERASER,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M9.6 2.1 L14.2 6.7 C14.7 7.2 14.7 8.1 14.2 8.6 L9.0 13.8 H4.4 L1.8 11.2 C1.3 10.7 1.3 9.8 1.8 9.3 L7.7 2.1 C8.2 1.6 9.1 1.6 9.6 2.1 Z M6.1 6.7 L3.2 10.2 L5.1 12.2 H8.3 L10.0 10.5 Z M7.6 13.0 H14.5 V14.6 H7.6 Z"/>"##,
    ),
    (
        ICON_FILL,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M8.4 2.0 L13.4 7.0 L8.2 12.2 C7.5 12.9 6.3 12.9 5.6 12.2 L2.8 9.4 C2.1 8.7 2.1 7.5 2.8 6.8 L6.2 3.4 L5.0 2.2 L6.1 1.1 L7.3 2.3 Z M8.4 4.2 L4.2 8.4 L6.9 11.1 L11.1 6.9 Z M13.6 9.2 C13.6 9.2 15.2 11.4 15.2 12.6 C15.2 13.6 14.5 14.4 13.6 14.4 C12.7 14.4 12.0 13.6 12.0 12.6 C12.0 11.4 13.6 9.2 13.6 9.2 Z"/>"##,
    ),
    (
        ICON_GRADIENT,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M1.5 2.0 H14.5 V14.0 H1.5 Z M3.0 3.5 V12.5 H13.0 V3.5 Z"/><rect x="3.2" y="3.7" width="3.4" height="8.6" fill="currentColor"/><rect x="6.8" y="3.7" width="2.8" height="8.6" fill="currentColor" fill-opacity="0.55"/><rect x="9.8" y="3.7" width="2.2" height="8.6" fill="currentColor" fill-opacity="0.25"/>"##,
    ),
    (
        ICON_TEXT,
        r##"<path fill="currentColor" d="M2.2 2.4 H13.8 V5.0 H12.1 V4.0 H8.9 V12.2 H10.6 V13.8 H5.4 V12.2 H7.1 V4.0 H3.9 V5.0 H2.2 Z"/>"##,
    ),
    (
        ICON_SHAPES,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M1.8 1.8 H8.4 V8.4 H1.8 Z M3.3 3.3 V6.9 H6.9 V3.3 Z M11.2 7.4 A3.4 3.4 0 1 0 11.2 14.2 A3.4 3.4 0 1 0 11.2 7.4 Z M11.2 8.9 A1.9 1.9 0 1 1 11.2 12.7 A1.9 1.9 0 1 1 11.2 8.9 Z M4.9 9.4 L1.8 14.2 H8.0 Z"/>"##,
    ),
    (
        ICON_EYEDROPPER,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M10.4 1.9 C11.3 1.0 12.8 1.0 13.7 1.9 C14.6 2.8 14.6 4.3 13.7 5.2 L12.3 6.6 L13.1 7.4 L12.0 8.5 L11.1 7.6 L5.6 13.1 L2.0 14.0 L2.9 10.4 L8.4 4.9 L7.5 4.0 L8.6 2.9 L9.4 3.7 Z M9.4 6.0 L4.3 11.1 L3.9 12.1 L4.9 11.7 L10.0 6.6 Z"/>"##,
    ),
    (
        ICON_STEP_STAMP,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M8 1.4 A6.6 6.6 0 1 0 8 14.6 A6.6 6.6 0 1 0 8 1.4 Z M8 3.0 A5.0 5.0 0 1 1 8 13.0 A5.0 5.0 0 1 1 8 3.0 Z M7.5 4.8 H8.9 V10.2 H10.2 V11.5 H6.0 V10.2 H7.3 V6.6 L6.1 7.2 V5.8 Z"/>"##,
    ),
    (
        ICON_BLUR_DROP,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M8.0 1.4 C8.0 1.4 13.2 7.0 13.2 10.2 C13.2 13.0 10.9 14.8 8.0 14.8 C5.1 14.8 2.8 13.0 2.8 10.2 C2.8 7.0 8.0 1.4 8.0 1.4 Z M8.0 3.8 C6.4 5.8 4.4 8.4 4.4 10.2 C4.4 12.0 6.0 13.2 8.0 13.2 V3.8 Z"/>"##,
    ),
    (
        ICON_CROP,
        r##"<path fill="currentColor" d="M4.0 1.5 H5.6 V10.4 H14.5 V12.0 H12.0 V14.5 H10.4 V12.0 H4.0 V5.6 H1.5 V4.0 H4.0 Z M7.0 4.0 H12.0 V9.0 H10.4 V5.6 H7.0 Z"/>"##,
    ),
    (
        ICON_ZOOM,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M6.8 1.8 A5.0 5.0 0 1 0 6.8 11.8 A5.0 5.0 0 1 0 6.8 1.8 Z M6.8 3.4 A3.4 3.4 0 1 1 6.8 10.2 A3.4 3.4 0 1 1 6.8 3.4 Z M10.1 11.3 L11.3 10.1 L14.6 13.4 L13.4 14.6 Z M6.1 4.8 H7.5 V6.1 H8.8 V7.5 H7.5 V8.8 H6.1 V7.5 H4.8 V6.1 H6.1 Z"/>"##,
    ),
    (
        ICON_LOCK,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M8 2.0 C6.2 2.0 4.8 3.4 4.8 5.2 V7.0 H3.5 C2.8 7.0 2.4 7.5 2.4 8.2 V13.2 C2.4 13.9 2.8 14.4 3.5 14.4 H12.5 C13.2 14.4 13.6 13.9 13.6 13.2 V8.2 C13.6 7.5 13.2 7.0 12.5 7.0 H11.2 V5.2 C11.2 3.4 9.8 2.0 8 2.0 Z M6.3 5.2 C6.3 4.2 7.0 3.5 8 3.5 C9.0 3.5 9.7 4.2 9.7 5.2 V7.0 H6.3 Z"/>"##,
    ),
    (
        ICON_UNLOCK,
        r##"<path fill="currentColor" d="M8 2.0 C6.2 2.0 4.8 3.4 4.8 5.2 V7.0 H3.5 C2.8 7.0 2.4 7.5 2.4 8.2 V13.2 C2.4 13.9 2.8 14.4 3.5 14.4 H12.5 C13.2 14.4 13.6 13.9 13.6 13.2 V8.2 C13.6 7.5 13.2 7.0 12.5 7.0 H6.3 V5.2 C6.3 4.2 7.0 3.5 8 3.5 C8.8 3.5 9.5 4.0 9.7 4.8 L11.2 4.4 C10.8 3.0 9.5 2.0 8 2.0 Z"/>"##,
    ),
    (
        ICON_MASK,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M1.8 2.4 H14.2 V13.6 H1.8 Z M8 5.0 A3.0 3.0 0 1 0 8 11.0 A3.0 3.0 0 1 0 8 5.0 Z"/>"##,
    ),
    (
        ICON_ADJUSTMENT,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M8 1.8 A6.2 6.2 0 1 0 8 14.2 A6.2 6.2 0 1 0 8 1.8 Z M8 3.4 V12.6 A4.6 4.6 0 0 1 8 3.4 Z"/>"##,
    ),
    (
        ICON_FX,
        r##"<path fill="currentColor" d="M5.6 2.8 C4.0 2.8 3.2 3.7 3.2 5.2 V6.4 H1.9 V7.9 H3.2 V13.0 H4.9 V7.9 H6.6 V6.4 H4.9 V5.3 C4.9 4.6 5.2 4.3 5.8 4.3 H6.8 V2.8 Z M7.9 6.2 L10.2 9.4 L7.7 13.0 H9.6 L11.1 10.6 L12.6 13.0 H14.5 L12.0 9.4 L14.3 6.2 H12.4 L11.1 8.3 L9.8 6.2 Z"/>"##,
    ),
    (
        ICON_SMART_SELECT,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M6.8 3.6 A4.8 4.8 0 1 0 6.8 13.2 A4.8 4.8 0 1 0 6.8 3.6 Z M6.8 5.1 A3.3 3.3 0 1 1 6.8 11.7 A3.3 3.3 0 1 1 6.8 5.1 Z M6.8 6.9 A1.5 1.5 0 1 0 6.8 9.9 A1.5 1.5 0 1 0 6.8 6.9 Z M12.6 1.2 L13.2 2.9 L14.9 3.5 L13.2 4.1 L12.6 5.8 L12.0 4.1 L10.3 3.5 L12.0 2.9 Z"/>"##,
    ),
    (
        ICON_MAGIC_ERASER,
        r##"<path fill="currentColor" fill-rule="evenodd" d="M8.6 3.5 L12.8 7.7 L8.0 12.5 H4.1 L1.8 10.2 L7.1 3.5 Z M5.4 7.5 L3.4 9.9 L4.8 11.2 H7.4 L8.6 10.0 Z M12.6 1.2 L13.2 2.9 L14.9 3.5 L13.2 4.1 L12.6 5.8 L12.0 4.1 L10.3 3.5 L12.0 2.9 Z M7.6 13.2 H14.2 V14.6 H7.6 Z"/>"##,
    ),
    (
        ICON_AI_STUDIO,
        r##"<path fill="currentColor" d="M6.8 1.4 L8.0 5.4 L12.0 6.6 L8.0 7.8 L6.8 11.8 L5.6 7.8 L1.6 6.6 L5.6 5.4 Z M12.4 9.0 L13.0 11.0 L15.0 11.6 L13.0 12.2 L12.4 14.2 L11.8 12.2 L9.8 11.6 L11.8 11.0 Z"/>"##,
    ),
    (
        ICON_DESELECT,
        r##"<path fill="currentColor" d="M2 2 H5 V3.5 H3.5 V5 H2 Z M11 2 H14 V5 H12.5 V3.5 H11 Z M12.5 11 H14 V14 H11 V12.5 H12.5 Z M2 11 H3.5 V12.5 H5 V14 H2 Z M5.3 6.3 L6.3 5.3 L8.0 7.0 L9.7 5.3 L10.7 6.3 L9.0 8.0 L10.7 9.7 L9.7 10.7 L8.0 9.0 L6.3 10.7 L5.3 9.7 L7.0 8.0 Z"/>"##,
    ),
];

/// Small 16x16 SVG silhouette for each of the 22 shapes inside the Visual Shapes Popover!
pub fn shape_preview_svg(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Line => r##"<line x1="2.5" y1="13.5" x2="13.5" y2="2.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"##,
        ShapeKind::Curve => r##"<path d="M2.2 12.5 Q8.0 1.5, 13.8 12.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"##,
        ShapeKind::Rectangle => r##"<rect x="2.4" y="3.4" width="11.2" height="9.2" fill="none" stroke="currentColor" stroke-width="1.6"/>"##,
        ShapeKind::RoundedRect => r##"<rect x="2.4" y="3.4" width="11.2" height="9.2" rx="2.6" fill="none" stroke="currentColor" stroke-width="1.6"/>"##,
        ShapeKind::Ellipse => r##"<ellipse cx="8" cy="8" rx="5.8" ry="4.8" fill="none" stroke="currentColor" stroke-width="1.6"/>"##,
        ShapeKind::Triangle => r##"<polygon points="8,2.4 13.8,13.2 2.2,13.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::RightTriangle => r##"<polygon points="2.8,2.4 13.6,13.2 2.8,13.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::Diamond => r##"<polygon points="8,2.0 13.8,8 8,14.0 2.2,8" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::Pentagon => r##"<polygon points="8,2.2 13.6,6.4 11.5,13.2 4.5,13.2 2.4,6.4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::Hexagon => r##"<polygon points="8,2.0 13.2,5.0 13.2,11.0 8,14.0 2.8,11.0 2.8,5.0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowRight => r##"<polygon points="2,6 8.5,6 8.5,3 14,8 8.5,13 8.5,10 2,10" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowLeft => r##"<polygon points="14,6 7.5,6 7.5,3 2,8 7.5,13 7.5,10 14,10" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowUp => r##"<polygon points="6,14 6,7.5 3,7.5 8,2 13,7.5 10,7.5 10,14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowDown => r##"<polygon points="6,2 6,8.5 3,8.5 8,14 13,8.5 10,8.5 10,2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Star4 => r##"<polygon points="8,1.8 9.8,6.2 14.2,8 9.8,9.8 8,14.2 6.2,9.8 1.8,8 6.2,6.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Star5 => r##"<polygon points="8,2 9.8,6.2 14.2,6.5 10.8,9.4 11.8,13.8 8,11.4 4.2,13.8 5.2,9.4 1.8,6.5 6.2,6.2" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>"##,
        ShapeKind::Star6 => r##"<polygon points="8,1.8 9.6,5.2 13.4,4.9 11.2,8 13.4,11.1 9.6,10.8 8,14.2 6.4,10.8 2.6,11.1 4.8,8 2.6,4.9 6.4,5.2" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>"##,
        ShapeKind::CalloutRect => r##"<path d="M2.2 3.2 H13.8 V10.6 H7.4 L4.2 13.8 V10.6 H2.2 Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::CalloutOval => r##"<ellipse cx="8" cy="7.0" rx="5.8" ry="4.2" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M6.0 10.8 L3.6 14.0 L8.2 11.2" fill="none" stroke="currentColor" stroke-width="1.3"/>"##,
        ShapeKind::Heart => r##"<path d="M8 13.6 C3.4 10.4, 2.0 7.6, 2.0 5.4 C2.0 3.4, 3.6 2.2, 5.4 2.2 C6.7 2.2, 7.6 3.0, 8.0 4.0 C8.4 3.0, 9.3 2.2, 10.6 2.2 C12.4 2.2, 14.0 3.4, 14.0 5.4 C14.0 7.6, 12.6 10.4, 8 13.6 Z" fill="none" stroke="currentColor" stroke-width="1.4"/>"##,
        ShapeKind::Lightning => r##"<polygon points="9.2,1.6 3.6,8.4 7.6,8.4 6.6,14.4 12.4,7.4 8.4,7.4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Polygon => r##"<polygon points="3,4 11,2.4 13.6,8.8 9.2,13.6 2.4,11.0" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"##,
    }
}
