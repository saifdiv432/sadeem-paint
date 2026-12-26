//! Custom crisp 16x16 symbolic SVG tool icons designed exclusively for Sadeem Paint.
//! Rendered natively via Cairo + GdkPixbuf/GTK Image using `currentColor` so every tool
//! (Eraser, Magic Wand, Lasso, Shapes, Crop, Blur Drop, Paint Bucket, etc.) has an unmistakable,
//! crisp, unified stroke silhouette in both Light and Dark Libadwaita themes!

use gtk4::gdk;
use gtk4::glib;
use gtk4::Image;
use sadeem_paint_core::shapes::ShapeKind;

/// Build a crisp GTK4 `Image` widget from an embedded SVG snippet, tinted with current theme fg.
pub fn svg_icon(svg_body: &str, size: i32) -> Image {
    // Use high-contrast light/dark neutral tone via SVG + symbolic class (GTK4 recolors symbolic SVGs
    // loaded from MemoryTexture when using dark/light aware color, or we render cleanly with #bebebe/#2e3436).
    // Even better: GTK4 `Image::from_paintable` with `gdk::Texture` from `svg` via `gdk_pixbuf::PixbufLoader`
    // supports full SVG rendering; to adapt automatically to Dark & Light themes we write the SVG to
    // a tiny in-memory GIcon/Texture or use `gtk4::IconTheme` custom resource dir!
    let img = Image::new();
    img.set_pixel_size(size);
    if let Some(tex) = render_symbolic_svg_texture(svg_body, size) {
        img.set_paintable(Some(&tex));
    }
    img
}

/// Register all Sadeem Paint custom symbolic icons into a user/temp icon theme directory once at startup
/// so GTK4's native `IconTheme` recolors EVERY `-symbolic.svg` icon with the exact Libadwaita
/// `@window_fg_color` automatically in both Light and Dark mode!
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
        // Also write minimal index.theme so GTK IconTheme indexes it cleanly
        let index_path = dir.join("hicolor/index.theme");
        if !index_path.exists() {
            let _ = std::fs::write(
                index_path,
                "[Icon Theme]\nName=Hicolor\nDirectories=scalable/actions\n\n[scalable/actions]\nSize=16\nType=Scalable\n",
            );
        }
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
    base.join("sadeem-paint-icons-v4")
}

fn render_symbolic_svg_texture(svg_body: &str, size: i32) -> Option<gdk::Texture> {
    let full = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 16 16\">{svg_body}</svg>"
    );
    let bytes = glib::Bytes::from_owned(full.into_bytes());
    gdk::Texture::from_bytes(&bytes).ok()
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
pub const ICON_ZOOM: &str = "sadeem-zoom-symbolic";
pub const ICON_LOCK: &str = "sadeem-lock-symbolic";
pub const ICON_UNLOCK: &str = "sadeem-unlock-symbolic";
pub const ICON_MASK: &str = "sadeem-mask-symbolic";
pub const ICON_ADJUSTMENT: &str = "sadeem-adjustment-symbolic";
pub const ICON_FX: &str = "sadeem-fx-symbolic";
pub const ICON_SMART_SELECT: &str = "sadeem-smart-select-symbolic";
pub const ICON_MAGIC_ERASER: &str = "sadeem-magic-eraser-symbolic";
pub const ICON_AI_STUDIO: &str = "sadeem-ai-studio-symbolic";
pub const ICON_DESELECT: &str = "sadeem-deselect-symbolic";

const ALL_TOOL_SVGS: &[(&str, &str)] = &[
    // Move Tool (4-way directional arrows)
    (
        ICON_MOVE,
        r##"<path d="M8 1.5 L8 14.5 M1.5 8 L14.5 8 M5.6 3.9 L8 1.5 L10.4 3.9 M5.6 12.1 L8 14.5 L10.4 12.1 M3.9 5.6 L1.5 8 L3.9 10.4 M12.1 5.6 L14.5 8 L12.1 10.4" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##,
    ),
    // Dashed selection rectangle
    (
        ICON_SELECT_RECT,
        r##"<rect x="2.2" y="2.2" width="11.6" height="11.6" rx="1.2" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-dasharray="2.4 1.8"/>"##,
    ),
    // True Free-form Lasso loop with knot
    (
        ICON_SELECT_LASSO,
        r##"<path d="M4.2 11.2 C1.8 9.4, 2.0 4.6, 5.8 3.0 C9.5 1.6, 13.8 3.6, 13.5 7.2 C13.2 10.2, 9.6 11.8, 6.2 11.4" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/><circle cx="5.2" cy="11.5" r="1.4" fill="none" stroke="#bebebe" stroke-width="1.3"/><path d="M5.2 12.9 L4.0 14.8" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/>"##,
    ),
    // True Magic Wand (diagonal wand + 3 crisp sparkles)
    (
        ICON_MAGIC_WAND,
        r##"<path d="M2.2 13.8 L10.2 5.8" stroke="#bebebe" stroke-width="1.9" stroke-linecap="round"/><path d="M8.6 7.4 L10.2 5.8" stroke="#bebebe" stroke-width="2.4" stroke-linecap="round"/><path d="M12.2 1.4 L12.7 3.0 L14.3 3.5 L12.7 4.0 L12.2 5.6 L11.7 4.0 L10.1 3.5 L11.7 3.0 Z" fill="#bebebe"/><circle cx="7.4" cy="2.8" r="0.9" fill="#bebebe"/><circle cx="13.4" cy="8.4" r="0.9" fill="#bebebe"/>"##,
    ),
    // True Artist Paintbrush
    (
        ICON_BRUSH,
        r##"<path d="M13.6 2.4 C14.2 3.0, 14.2 4.0, 13.5 4.7 L8.3 9.9 L6.1 7.7 L11.3 2.5 C12.0 1.8, 13.0 1.8, 13.6 2.4 Z" fill="#bebebe"/><path d="M5.8 8.3 C4.3 8.7, 3.6 9.8, 3.4 11.3 C3.2 12.3, 2.4 12.9, 1.8 13.2 C3.4 14.1, 5.7 13.8, 6.8 12.6 C7.6 11.7, 7.8 10.6, 7.6 10.0 Z" fill="#bebebe"/>"##,
    ),
    // True Angled Eraser (NOT a delete/backspace icon!)
    (
        ICON_ERASER,
        r##"<path d="M9.6 2.4 L13.8 6.6 C14.3 7.1, 14.3 7.9, 13.8 8.4 L8.5 13.7 L4.6 13.7 L2.2 11.3 C1.7 10.8, 1.7 10.0, 2.2 9.5 L7.8 2.4 C8.3 1.9, 9.1 1.9, 9.6 2.4 Z" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/><path d="M5.5 6.4 L10.5 11.4" stroke="#bebebe" stroke-width="1.4"/><path d="M7.5 13.7 L14.0 13.7" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/>"##,
    ),
    // Tilted Paint Bucket with pouring droplet
    (
        ICON_FILL,
        r##"<path d="M3.2 7.8 L8.4 2.6 L13.2 7.4 L8.0 12.6 C7.4 13.2, 6.4 13.2, 5.8 12.6 L3.2 10.0 C2.6 9.4, 2.6 8.4, 3.2 7.8 Z" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/><path d="M5.4 2.0 L8.4 5.0" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/><path d="M13.5 9.6 C13.5 9.6, 15.0 11.6, 15.0 12.7 C15.0 13.6, 14.3 14.3, 13.5 14.3 C12.7 14.3, 12.0 13.6, 12.0 12.7 C12.0 11.6, 13.5 9.6, 13.5 9.6 Z" fill="#bebebe"/>"##,
    ),
    // Gradient square (solid -> halftone bars)
    (
        ICON_GRADIENT,
        r##"<rect x="2" y="2" width="12" height="12" rx="1.8" fill="none" stroke="#bebebe" stroke-width="1.4"/><rect x="2.6" y="2.6" width="4.2" height="10.8" fill="#bebebe"/><rect x="7.4" y="2.6" width="2.2" height="10.8" fill="#bebebe" fill-opacity="0.55"/><rect x="10.4" y="2.6" width="1.6" height="10.8" fill="#bebebe" fill-opacity="0.25"/>"##,
    ),
    // Crisp Serif/Sans Typography 'T'
    (
        ICON_TEXT,
        r##"<path d="M3.0 3.2 L13.0 3.2 M8.0 3.2 L8.0 13.4 M5.8 13.4 L10.2 13.4 M3.0 3.2 L3.0 5.0 M13.0 3.2 L13.0 5.0" fill="none" stroke="#bebebe" stroke-width="1.7" stroke-linecap="round"/>"##,
    ),
    // Geometric Shapes cluster (square + circle + triangle)
    (
        ICON_SHAPES,
        r##"<rect x="2" y="2" width="6.2" height="6.2" rx="1" fill="none" stroke="#bebebe" stroke-width="1.4"/><circle cx="11.2" cy="10.8" r="3.1" fill="none" stroke="#bebebe" stroke-width="1.4"/><path d="M4.8 14.0 L2.0 14.0 L4.8 9.6 L7.6 14.0 Z" fill="#bebebe"/>"##,
    ),
    // True Eyedropper pipette
    (
        ICON_EYEDROPPER,
        r##"<path d="M10.5 2.0 C11.4 1.1, 12.8 1.1, 13.7 2.0 C14.6 2.9, 14.6 4.3, 13.7 5.2 L12.0 6.9 L9.1 4.0 Z" fill="#bebebe"/><path d="M8.6 3.5 L12.5 7.4" stroke="#bebebe" stroke-width="1.8" stroke-linecap="round"/><path d="M9.6 6.4 L4.4 11.6 L3.0 13.8 L5.2 12.4 L10.4 7.2" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##,
    ),
    // Numbered Step Stamp ①
    (
        ICON_STEP_STAMP,
        r##"<circle cx="8" cy="8" r="6.2" fill="none" stroke="#bebebe" stroke-width="1.6"/><path d="M6.8 6.0 L8.3 4.8 L8.3 11.2 M6.8 11.2 L9.8 11.2" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##,
    ),
    // Blur Water Droplet
    (
        ICON_BLUR_DROP,
        r##"<path d="M8.0 1.8 C8.0 1.8, 13.0 7.2, 13.0 10.2 C13.0 12.9, 10.8 14.6, 8.0 14.6 C5.2 14.6, 3.0 12.9, 3.0 10.2 C3.0 7.2, 8.0 1.8, 8.0 1.8 Z" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M8.0 4.6 C9.6 7.0, 10.8 8.8, 10.8 10.2 C10.8 11.7, 9.5 12.6, 8.0 12.6 Z" fill="#bebebe" fill-opacity="0.55"/>"##,
    ),
    // True Crop Tool corners
    (
        ICON_CROP,
        r##"<path d="M4.5 1.8 L4.5 11.5 L14.2 11.5 M1.8 4.5 L11.5 4.5 L11.5 14.2" fill="none" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"##,
    ),
    // Magnifier Zoom
    (
        ICON_ZOOM,
        r##"<circle cx="6.8" cy="6.8" r="4.6" fill="none" stroke="#bebebe" stroke-width="1.6"/><path d="M10.4 10.4 L14.2 14.2" stroke="#bebebe" stroke-width="1.8" stroke-linecap="round"/><path d="M5.0 6.8 L8.6 6.8 M6.8 5.0 L6.8 8.6" stroke="#bebebe" stroke-width="1.3" stroke-linecap="round"/>"##,
    ),
    // Lock / Unlock
    (
        ICON_LOCK,
        r##"<rect x="3.5" y="7.2" width="9" height="6.8" rx="1.5" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M5.5 7.2 L5.5 5.0 C5.5 3.4, 6.6 2.2, 8.0 2.2 C9.4 2.2, 10.5 3.4, 10.5 5.0 L10.5 7.2" fill="none" stroke="#bebebe" stroke-width="1.5"/>"##,
    ),
    (
        ICON_UNLOCK,
        r##"<rect x="3.5" y="7.2" width="9" height="6.8" rx="1.5" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M5.5 7.2 L5.5 5.0 C5.5 3.4, 6.6 2.2, 8.0 2.2 C9.2 2.2, 10.1 2.9, 10.4 4.0" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/>"##,
    ),
    // Photoshop-style Layer Mask icon (rectangle with inner circle cutout)
    (
        ICON_MASK,
        r##"<rect x="2.0" y="2.6" width="12.0" height="10.8" rx="1.6" fill="none" stroke="#bebebe" stroke-width="1.5"/><circle cx="8.0" cy="8.0" r="2.8" fill="#bebebe"/>"##,
    ),
    // Adjustment / Lighting half-filled circle
    (
        ICON_ADJUSTMENT,
        r##"<circle cx="8" cy="8" r="6" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M8 2 A6 6 0 0 1 8 14 Z" fill="#bebebe"/>"##,
    ),
    // FX badge
    (
        ICON_FX,
        r##"<path d="M3.2 12 L3.2 5.2 C3.2 3.8, 4.1 3.0, 5.5 3.0 L6.4 3.0 M2.2 7.2 L5.8 7.2 M8.4 6.2 L13.4 12.0 M13.4 6.2 L8.4 12.0" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/>"##,
    ),
    // Smart Object Click-to-Select (MobileSAM crosshair + sparkle)
    (
        ICON_SMART_SELECT,
        r##"<circle cx="7.2" cy="8.4" r="4.6" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-dasharray="2.4 1.6"/><circle cx="7.2" cy="8.4" r="1.4" fill="#bebebe"/><path d="M12.6 1.4 L13.1 2.9 L14.6 3.4 L13.1 3.9 L12.6 5.4 L12.1 3.9 L10.6 3.4 L12.1 2.9 Z" fill="#bebebe"/>"##,
    ),
    // Magic Eraser (angled eraser + AI sparkle)
    (
        ICON_MAGIC_ERASER,
        r##"<path d="M8.8 3.6 L12.4 7.2 L7.6 12.0 L4.4 12.0 L2.4 10.0 L7.6 3.6 Z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/><path d="M5.2 7.0 L9.4 11.2" stroke="#bebebe" stroke-width="1.3"/><path d="M12.6 1.4 L13.1 2.9 L14.6 3.4 L13.1 3.9 L12.6 5.4 L12.1 3.9 L10.6 3.4 L12.1 2.9 Z" fill="#bebebe"/>"##,
    ),
    // AI Studio Sparkles
    (
        ICON_AI_STUDIO,
        r##"<path d="M7.0 1.6 L8.1 5.4 L11.9 6.5 L8.1 7.6 L7.0 11.4 L5.9 7.6 L2.1 6.5 L5.9 5.4 Z" fill="#bebebe"/><path d="M12.4 9.2 L13.0 11.0 L14.8 11.6 L13.0 12.2 L12.4 14.0 L11.8 12.2 L10.0 11.6 L11.8 11.0 Z" fill="#bebebe"/>"##,
    ),
    // Deselect (dashed box with cross)
    (
        ICON_DESELECT,
        r##"<rect x="2.2" y="2.2" width="11.6" height="11.6" rx="1.2" fill="none" stroke="#bebebe" stroke-width="1.3" stroke-dasharray="2.2 1.8"/><path d="M5.5 5.5 L10.5 10.5 M10.5 5.5 L5.5 10.5" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round"/>"##,
    ),
];

/// Small 16x16 SVG silhouette for each of the 22 shapes inside the Visual Shapes Popover!
pub fn shape_preview_svg(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Line => r##"<line x1="2.5" y1="13.5" x2="13.5" y2="2.5" stroke="#bebebe" stroke-width="1.8" stroke-linecap="round"/>"##,
        ShapeKind::Curve => r##"<path d="M2.2 12.5 Q8.0 1.5, 13.8 12.5" fill="none" stroke="#bebebe" stroke-width="1.8" stroke-linecap="round"/>"##,
        ShapeKind::Rectangle => r##"<rect x="2.4" y="3.4" width="11.2" height="9.2" fill="none" stroke="#bebebe" stroke-width="1.6"/>"##,
        ShapeKind::RoundedRect => r##"<rect x="2.4" y="3.4" width="11.2" height="9.2" rx="2.6" fill="none" stroke="#bebebe" stroke-width="1.6"/>"##,
        ShapeKind::Ellipse => r##"<ellipse cx="8" cy="8" rx="5.8" ry="4.8" fill="none" stroke="#bebebe" stroke-width="1.6"/>"##,
        ShapeKind::Triangle => r##"<polygon points="8,2.4 13.8,13.2 2.2,13.2" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::RightTriangle => r##"<polygon points="2.8,2.4 13.6,13.2 2.8,13.2" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::Diamond => r##"<polygon points="8,2.0 13.8,8 8,14.0 2.2,8" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::Pentagon => r##"<polygon points="8,2.2 13.6,6.4 11.5,13.2 4.5,13.2 2.4,6.4" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::Hexagon => r##"<polygon points="8,2.0 13.2,5.0 13.2,11.0 8,14.0 2.8,11.0 2.8,5.0" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowRight => r##"<polygon points="2,6 8.5,6 8.5,3 14,8 8.5,13 8.5,10 2,10" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowLeft => r##"<polygon points="14,6 7.5,6 7.5,3 2,8 7.5,13 7.5,10 14,10" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowUp => r##"<polygon points="6,14 6,7.5 3,7.5 8,2 13,7.5 10,7.5 10,14" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::ArrowDown => r##"<polygon points="6,2 6,8.5 3,8.5 8,14 13,8.5 10,8.5 10,2" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Star4 => r##"<polygon points="8,1.8 9.8,6.2 14.2,8 9.8,9.8 8,14.2 6.2,9.8 1.8,8 6.2,6.2" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Star5 => r##"<polygon points="8,2 9.8,6.2 14.2,6.5 10.8,9.4 11.8,13.8 8,11.4 4.2,13.8 5.2,9.4 1.8,6.5 6.2,6.2" fill="none" stroke="#bebebe" stroke-width="1.3" stroke-linejoin="round"/>"##,
        ShapeKind::Star6 => r##"<polygon points="8,1.8 9.6,5.2 13.4,4.9 11.2,8 13.4,11.1 9.6,10.8 8,14.2 6.4,10.8 2.6,11.1 4.8,8 2.6,4.9 6.4,5.2" fill="none" stroke="#bebebe" stroke-width="1.2" stroke-linejoin="round"/>"##,
        ShapeKind::CalloutRect => r##"<path d="M2.2 3.2 H13.8 V10.6 H7.4 L4.2 13.8 V10.6 H2.2 Z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::CalloutOval => r##"<path d="M8 2.4 C11.5 2.4 14 4.6 14 7.2 C14 9.8 11.5 11.6 8 11.6 L4.2 13.8 L5.2 11.1 C3.2 10.3 2 8.9 2 7.2 C2 4.6 4.5 2.4 8 2.4 Z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Heart => r##"<path d="M8 13.6 C3.4 10.6 2.2 7.8 2.2 5.6 C2.2 3.8 3.6 2.6 5.2 2.6 C6.5 2.6 7.4 3.4 8 4.4 C8.6 3.4 9.5 2.6 10.8 2.6 C12.4 2.6 13.8 3.8 13.8 5.6 C13.8 7.8 12.6 10.6 8 13.6 Z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Lightning => r##"<polygon points="9.2,1.8 4.2,8.6 7.8,8.6 6.6,14.2 11.8,7.2 8.2,7.2" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##,
        ShapeKind::Polygon => r##"<polygon points="3.0,4.5 9.2,2.2 13.6,6.8 11.0,13.6 4.2,12.2" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##,
    }
}
