//! Custom crisp 24x24 stroke-1.6 symbolic SVG tool & shape icons matching `design/reference/Main.dc.html`.
//! Converts stroke-1.6 SVG paths into mathematically exact pure-fill (`fill="currentColor"`, `fill-rule="nonzero"`)
//! outlines with round caps & round joins at registration time so GTK4's symbolic IconTheme renders
//! razor-sharp line-art icons in Dark, Light, and Active-White states with zero literal UI colors.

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
        for &(name, d) in ALL_TOOL_PATHS {
            let path = apps_dir.join(format!("{name}.svg"));
            let filled = stroke_path_to_filled_svg(d, 1.6);
            let full = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\"><path fill=\"currentColor\" fill-rule=\"nonzero\" d=\"{filled}\"/></svg>"
            );
            let _ = std::fs::write(path, full);
        }
        for &kind in ShapeKind::ALL {
            let name = shape_icon_name(kind);
            let d = shape_preview_path(kind);
            let filled = stroke_path_to_filled_svg(d, 1.5);
            let path = apps_dir.join(format!("{name}.svg"));
            let full = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\" viewBox=\"0 0 16 16\"><path fill=\"currentColor\" fill-rule=\"nonzero\" d=\"{filled}\"/></svg>"
            );
            let _ = std::fs::write(path, full);
        }
        let index_path = dir.join("hicolor/index.theme");
        let _ = std::fs::write(
            index_path,
            "[Icon Theme]\nName=Hicolor\nDirectories=scalable/actions\n\n[scalable/actions]\nSize=24\nType=Scalable\n",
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
    base.join("sadeem-paint-icons-v8")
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

/// Exact `viewBox="0 0 24 24"` stroke-1.6 paths from `design/reference/Main.dc.html`.
const ALL_TOOL_PATHS: &[(&str, &str)] = &[
    (
        ICON_MOVE,
        "M12 3v18M3 12h18M9.5 5.5L12 3l2.5 2.5M9.5 18.5L12 21l2.5-2.5M5.5 9.5L3 12l2.5 2.5M18.5 9.5L21 12l-2.5 2.5",
    ),
    (
        ICON_CROP,
        "M7 3v14h14M3 7h14v14",
    ),
    (
        ICON_SELECT_RECT,
        "M4 7V4h3M10 4h4M17 4h3v3M20 10v4M20 17v3h-3M14 20h-4M7 20H4v-3M4 14v-4",
    ),
    (
        ICON_SELECT_LASSO,
        "M12 4c4.4 0 8 2.5 8 5.5S16.4 15 12 15s-8-2.5-8-5.5S7.6 4 12 4zM7.5 14c-2 1.5-1 3 .5 3.5 2 .7 1 2.5-1 3.5",
    ),
    (
        ICON_MAGIC_WAND,
        "M4 20L14 10M16 3v3M21 9h-3M19.5 4.5l-2 2M10.5 4.5l1.5 1.5M19.5 13.5L18 12",
    ),
    (
        ICON_SMART_SELECT,
        "M10 4l1.7 4.3L16 10l-4.3 1.7L10 16l-1.7-4.3L4 10l4.3-1.7zM18 15l.8 2.2L21 18l-2.2.8L18 21l-.8-2.2L15 18l2.2-.8z",
    ),
    (
        ICON_BRUSH,
        "M18 3.5a1.8 1.8 0 012.6 2.6L12 15l-3-3zM9 14c-2.5 0-3.5 1.5-3.5 3.2 0 1.2-.8 2.2-2 2.8 3.8 1 7.5-.2 7.5-3.5z",
    ),
    (
        ICON_ERASER,
        "M8 20h12M5.5 16.5l9-9a2 2 0 012.8 0l1.7 1.7a2 2 0 010 2.8L11 20H9zM10 12l4.5 4.5",
    ),
    (
        ICON_MAGIC_ERASER,
        "M8 20h12M5.5 16.5l8-8 5 5L12 20H9zM18 3v4M20 5h-4M6 6v2M7 7H5",
    ),
    (
        ICON_BLUR_DROP,
        "M12 3.5c3.5 4.2 6 7.3 6 10.5a6 6 0 01-12 0c0-3.2 2.5-6.3 6-10.5zM9 14.5a3 3 0 002.5 3",
    ),
    (
        ICON_FILL,
        "M4 11l7-7 7 7-7 7zM4 11h14M20 15s1.5 2.2 1.5 3.2a1.5 1.5 0 01-3 0c0-1 1.5-3.2 1.5-3.2z",
    ),
    (
        ICON_GRADIENT,
        "M4 4h16v16H4zM9 4v16M13 4v16M16 4v16",
    ),
    (
        ICON_TEXT,
        "M5 7V4h14v3M12 4v16M9 20h6",
    ),
    (
        ICON_SHAPES,
        "M4 4h9v9H4zM15.5 20a4.5 4.5 0 100-9 4.5 4.5 0 000 9z",
    ),
    (
        ICON_STEP_STAMP,
        "M12 21a9 9 0 100-18 9 9 0 000 18zM10.5 9.5L12.5 8v8",
    ),
    (
        ICON_EYEDROPPER,
        "M14 7l3 3M15.5 5.5a2.1 2.1 0 013 3L17 10l-3-3zM14 7l-8.5 8.5V19H9l8.5-8.5",
    ),
    (
        ICON_ZOOM,
        "M10.5 17.5a7 7 0 100-14 7 7 0 000 14zM15.5 15.5L20.5 20.5M10.5 7.5v6M7.5 10.5h6",
    ),
    (
        ICON_LOCK,
        "M7 11V8a5 5 0 0110 0v3M5 11h14v9H5z",
    ),
    (
        ICON_UNLOCK,
        "M7 11V8a5 5 0 019.6-2M5 11h14v9H5z",
    ),
    (
        ICON_MASK,
        "M4 5h16v14H4zM12 9a3 3 0 100 6 3 3 0 000-6z",
    ),
    (
        ICON_ADJUSTMENT,
        "M12 3a9 9 0 100 18 9 9 0 000-18zM12 3v18M12 8h6.5M12 12h9M12 16h6.5",
    ),
    (
        ICON_FX,
        "M5 20c3 0 3-16 8-16M7 10h6M14 13l6 7M20 13l-6 7",
    ),
    (
        ICON_AI_STUDIO,
        "M11 4l1.8 5.2L18 11l-5.2 1.8L11 18l-1.8-5.2L4 11l5.2-1.8zM18.5 15l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z",
    ),
    (
        ICON_DESELECT,
        "M4 7V4h3M17 4h3v3M20 17v3h-3M7 20H4v-3M9 9l6 6M15 9l-6 6",
    ),
];

/// Small 16x16 stroke paths for each of the 22 shapes inside the Visual Shapes Popover.
fn shape_preview_path(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Line => "M2.5 13.5L13.5 2.5",
        ShapeKind::Curve => "M2.2 12.5Q8.0 1.5 13.8 12.5",
        ShapeKind::Rectangle => "M2.4 3.4h11.2v9.2H2.4z",
        ShapeKind::RoundedRect => "M5 3.4h6a2.6 2.6 0 012.6 2.6v4a2.6 2.6 0 01-2.6 2.6H5A2.6 2.6 0 012.4 10V6A2.6 2.6 0 015 3.4z",
        ShapeKind::Ellipse => "M8 3.2a5.8 4.8 0 100 9.6a5.8 4.8 0 100-9.6z",
        ShapeKind::Triangle => "M8 2.4L13.8 13.2L2.2 13.2z",
        ShapeKind::RightTriangle => "M2.8 2.4L13.6 13.2L2.8 13.2z",
        ShapeKind::Diamond => "M8 2L13.8 8L8 14L2.2 8z",
        ShapeKind::Pentagon => "M8 2.2L13.6 6.4L11.5 13.2L4.5 13.2L2.4 6.4z",
        ShapeKind::Hexagon => "M8 2L13.2 5V11L8 14L2.8 11V5z",
        ShapeKind::ArrowRight => "M2 6h6.5V3L14 8l-5.5 5v-3H2z",
        ShapeKind::ArrowLeft => "M14 6H7.5V3L2 8l5.5 5v-3H14z",
        ShapeKind::ArrowUp => "M6 14V7.5H3L8 2l5 5.5h-3V14z",
        ShapeKind::ArrowDown => "M6 2v6.5H3L8 14l5-5.5h-3V2z",
        ShapeKind::Star4 => "M8 1.8L9.8 6.2L14.2 8L9.8 9.8L8 14.2L6.2 9.8L1.8 8L6.2 6.2z",
        ShapeKind::Star5 => "M8 2L9.8 6.2L14.2 6.5L10.8 9.4L11.8 13.8L8 11.4L4.2 13.8L5.2 9.4L1.8 6.5L6.2 6.2z",
        ShapeKind::Star6 => "M8 1.8L9.6 5.2L13.4 4.9L11.2 8L13.4 11.1L9.6 10.8L8 14.2L6.4 10.8L2.6 11.1L4.8 8L2.6 4.9L6.4 5.2z",
        ShapeKind::CalloutRect => "M2.2 3.2H13.8V10.6H7.4L4.2 13.8V10.6H2.2z",
        ShapeKind::CalloutOval => "M8 2.8a5.8 4.2 0 100 8.4a5.8 4.2 0 100-8.4zM6 10.8L3.6 14L8.2 11.2",
        ShapeKind::Heart => "M8 13.6C3.4 10.4 2 7.6 2 5.4C2 3.4 3.6 2.2 5.4 2.2C6.7 2.2 7.6 3 8 4C8.4 3 9.3 2.2 10.6 2.2C12.4 2.2 14 3.4 14 5.4C14 7.6 12.6 10.4 8 13.6z",
        ShapeKind::Lightning => "M9.2 1.6L3.6 8.4h4L6.6 14.4L12.4 7.4h-4z",
        ShapeKind::Polygon => "M3 4L11 2.4L13.6 8.8L9.2 13.6L2.4 11z",
    }
}

/// Convert an SVG path string into an exact pure-fill (`fill-rule="nonzero"`) outline with
/// round caps and round joins by emitting consistently oriented semicircular capsules per segment.
fn stroke_path_to_filled_svg(d: &str, stroke_w: f64) -> String {
    let segs = parse_svg_path_segments(d);
    let r = stroke_w * 0.5;
    let mut out = String::with_capacity(segs.len() * 64);
    for ((x1, y1), (x2, y2)) in segs {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-5 {
            continue;
        }
        let nx = -dy / len * r;
        let ny = dx / len * r;
        let (ax, ay) = (x1 + nx, y1 + ny);
        let (bx, by) = (x2 + nx, y2 + ny);
        let (cx, cy) = (x2 - nx, y2 - ny);
        let (dxp, dyp) = (x1 - nx, y1 - ny);
        use std::fmt::Write;
        let _ = write!(
            out,
            "M{ax:.2} {ay:.2}L{bx:.2} {by:.2}A{r:.2} {r:.2} 0 0 0 {cx:.2} {cy:.2}L{dxp:.2} {dyp:.2}A{r:.2} {r:.2} 0 0 0 {ax:.2} {ay:.2}Z"
        );
    }
    out
}

fn tokenize_svg_path(d: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() {
            tokens.push((b as char).to_string());
            i += 1;
            continue;
        }
        let start = i;
        if b == b'+' || b == b'-' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_digit() {
                i += 1;
            } else if c == b'.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else {
                break;
            }
        }
        if i > start {
            tokens.push(d[start..i].to_string());
        } else {
            i += 1;
        }
    }
    tokens
}

fn sample_arc(
    x1: f64,
    y1: f64,
    mut rx: f64,
    mut ry: f64,
    phi_deg: f64,
    fa: i32,
    fs: i32,
    x2: f64,
    y2: f64,
    steps: usize,
) -> Vec<(f64, f64)> {
    rx = rx.abs();
    ry = ry.abs();
    if rx < 1e-9 || ry < 1e-9 || ((x1 - x2).abs() < 1e-9 && (y1 - y2).abs() < 1e-9) {
        return vec![(x2, y2)];
    }
    let phi = (phi_deg % 360.0).to_radians();
    let (cos_p, sin_p) = (phi.cos(), phi.sin());
    let (dx2, dy2) = ((x1 - x2) * 0.5, (y1 - y2) * 0.5);
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;
    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut coef = if den > 1e-12 { (num / den).sqrt() } else { 0.0 };
    if fa == fs {
        coef = -coef;
    }
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);
    let cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5;
    let ang = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let n = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
        let c = if n > 1e-12 { (dot / n).clamp(-1.0, 1.0) } else { 1.0 };
        let a = c.acos();
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };
    let (ux, uy) = ((x1p - cxp) / rx, (y1p - cyp) / ry);
    let (vx, vy) = ((-x1p - cxp) / rx, (-y1p - cyp) / ry);
    let t1 = ang(1.0, 0.0, ux, uy);
    let mut dt = ang(ux, uy, vx, vy);
    if fs == 0 && dt > 0.0 {
        dt -= std::f64::consts::TAU;
    } else if fs == 1 && dt < 0.0 {
        dt += std::f64::consts::TAU;
    }
    let mut pts = Vec::with_capacity(steps);
    for i in 1..=steps {
        let t = t1 + dt * (i as f64 / steps as f64);
        let (ex, ey) = (rx * t.cos(), ry * t.sin());
        pts.push((cos_p * ex - sin_p * ey + cx, sin_p * ex + cos_p * ey + cy));
    }
    pts
}

fn parse_svg_path_segments(d: &str) -> Vec<((f64, f64), (f64, f64))> {
    let mut tokens = tokenize_svg_path(d);
    let mut idx = 0usize;
    let mut cmd = '\0';
    let (mut x, mut y, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
    let mut last_cp: Option<(f64, f64)> = None;
    let mut segs = Vec::new();

    let next_f = |toks: &[String], i: &mut usize| -> f64 {
        let v = toks.get(*i).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        *i += 1;
        v
    };
    let next_flag = |toks: &mut [String], i: &mut usize| -> i32 {
        if let Some(t) = toks.get_mut(*i) {
            if t.len() > 1 && (t.starts_with('0') || t.starts_with('1')) && !t[..2].contains('.') {
                let f = if t.starts_with('1') { 1 } else { 0 };
                *t = t[1..].to_string();
                return f;
            }
            let f = t.parse::<f64>().unwrap_or(0.0) as i32;
            *i += 1;
            return f;
        }
        0
    };

    while idx < tokens.len() {
        if tokens[idx].len() == 1 && tokens[idx].as_bytes()[0].is_ascii_alphabetic() {
            cmd = tokens[idx].as_bytes()[0] as char;
            idx += 1;
        } else if cmd == 'M' {
            cmd = 'L';
        } else if cmd == 'm' {
            cmd = 'l';
        }
        match cmd {
            'M' | 'm' => {
                let mut nx = next_f(&tokens, &mut idx);
                let mut ny = next_f(&tokens, &mut idx);
                if cmd == 'm' {
                    nx += x;
                    ny += y;
                }
                x = nx;
                y = ny;
                sx = nx;
                sy = ny;
                last_cp = None;
            }
            'L' | 'l' => {
                let mut nx = next_f(&tokens, &mut idx);
                let mut ny = next_f(&tokens, &mut idx);
                if cmd == 'l' {
                    nx += x;
                    ny += y;
                }
                segs.push(((x, y), (nx, ny)));
                x = nx;
                y = ny;
                last_cp = None;
            }
            'H' | 'h' => {
                let mut nx = next_f(&tokens, &mut idx);
                if cmd == 'h' {
                    nx += x;
                }
                segs.push(((x, y), (nx, y)));
                x = nx;
                last_cp = None;
            }
            'V' | 'v' => {
                let mut ny = next_f(&tokens, &mut idx);
                if cmd == 'v' {
                    ny += y;
                }
                segs.push(((x, y), (x, ny)));
                y = ny;
                last_cp = None;
            }
            'Q' | 'q' => {
                let mut x1 = next_f(&tokens, &mut idx);
                let mut y1 = next_f(&tokens, &mut idx);
                let mut nx = next_f(&tokens, &mut idx);
                let mut ny = next_f(&tokens, &mut idx);
                if cmd == 'q' {
                    x1 += x;
                    y1 += y;
                    nx += x;
                    ny += y;
                }
                let (mut px, mut py) = (x, y);
                for s in 1..=12 {
                    let t = s as f64 / 12.0;
                    let mt = 1.0 - t;
                    let qx = mt * mt * x + 2.0 * mt * t * x1 + t * t * nx;
                    let qy = mt * mt * y + 2.0 * mt * t * y1 + t * t * ny;
                    segs.push(((px, py), (qx, qy)));
                    px = qx;
                    py = qy;
                }
                last_cp = Some((x1, y1));
                x = nx;
                y = ny;
            }
            'C' | 'c' => {
                let mut x1 = next_f(&tokens, &mut idx);
                let mut y1 = next_f(&tokens, &mut idx);
                let mut x2 = next_f(&tokens, &mut idx);
                let mut y2 = next_f(&tokens, &mut idx);
                let mut nx = next_f(&tokens, &mut idx);
                let mut ny = next_f(&tokens, &mut idx);
                if cmd == 'c' {
                    x1 += x;
                    y1 += y;
                    x2 += x;
                    y2 += y;
                    nx += x;
                    ny += y;
                }
                let (mut px, mut py) = (x, y);
                for s in 1..=12 {
                    let t = s as f64 / 12.0;
                    let mt = 1.0 - t;
                    let qx = mt.powi(3) * x
                        + 3.0 * mt * mt * t * x1
                        + 3.0 * mt * t * t * x2
                        + t.powi(3) * nx;
                    let qy = mt.powi(3) * y
                        + 3.0 * mt * mt * t * y1
                        + 3.0 * mt * t * t * y2
                        + t.powi(3) * ny;
                    segs.push(((px, py), (qx, qy)));
                    px = qx;
                    py = qy;
                }
                last_cp = Some((x2, y2));
                x = nx;
                y = ny;
            }
            'S' | 's' => {
                let mut x2 = next_f(&tokens, &mut idx);
                let mut y2 = next_f(&tokens, &mut idx);
                let mut nx = next_f(&tokens, &mut idx);
                let mut ny = next_f(&tokens, &mut idx);
                if cmd == 's' {
                    x2 += x;
                    y2 += y;
                    nx += x;
                    ny += y;
                }
                let (x1, y1) = match last_cp {
                    Some((lx, ly)) => (2.0 * x - lx, 2.0 * y - ly),
                    None => (x, y),
                };
                let (mut px, mut py) = (x, y);
                for s in 1..=12 {
                    let t = s as f64 / 12.0;
                    let mt = 1.0 - t;
                    let qx = mt.powi(3) * x
                        + 3.0 * mt * mt * t * x1
                        + 3.0 * mt * t * t * x2
                        + t.powi(3) * nx;
                    let qy = mt.powi(3) * y
                        + 3.0 * mt * mt * t * y1
                        + 3.0 * mt * t * t * y2
                        + t.powi(3) * ny;
                    segs.push(((px, py), (qx, qy)));
                    px = qx;
                    py = qy;
                }
                last_cp = Some((x2, y2));
                x = nx;
                y = ny;
            }
            'A' | 'a' => {
                let rx = next_f(&tokens, &mut idx);
                let ry = next_f(&tokens, &mut idx);
                let rot = next_f(&tokens, &mut idx);
                let fa = next_flag(&mut tokens, &mut idx);
                let fs = next_flag(&mut tokens, &mut idx);
                let mut nx = next_f(&tokens, &mut idx);
                let mut ny = next_f(&tokens, &mut idx);
                if cmd == 'a' {
                    nx += x;
                    ny += y;
                }
                let pts = sample_arc(x, y, rx, ry, rot, fa, fs, nx, ny, 16);
                let (mut px, mut py) = (x, y);
                for (qx, qy) in pts {
                    segs.push(((px, py), (qx, qy)));
                    px = qx;
                    py = qy;
                }
                x = nx;
                y = ny;
                last_cp = None;
            }
            'Z' | 'z' => {
                if ((x - sx).powi(2) + (y - sy).powi(2)).sqrt() > 1e-6 {
                    segs.push(((x, y), (sx, sy)));
                }
                x = sx;
                y = sy;
                last_cp = None;
            }
            _ => break,
        }
    }
    segs
}
