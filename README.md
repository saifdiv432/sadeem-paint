# Sadeem Image Editor (محرر صور سديم)

Fast, native **Rust + GTK4/Libadwaita** image editor, drawing studio, and offline AI photo studio designed for **Sadeem OS 45** (package: `sadeem-paint`).

## Highlights
- **Pure Rust Core Engine (`sadeem-paint-core`):** Multi-layer compositing with 6 blend modes (`Normal`, `Multiply`, `Screen`, `Overlay`, `Darken`, `Lighten`) accelerated via `rayon`, memory-efficient 64×64 tile-based Undo/Redo, and OpenRaster (`.ora`) multi-layer project support.
- **12 Brush Engines:** Pencil, Soft Brush, Calligraphy 1 & 2, Airbrush, Oil, Crayon, Marker, Watercolor, Highlighter, Smooth Alpha Eraser, and Privacy Blur/Pixelate Brush.
- **22 Live Editable Shapes:** Lines, Bezier Curves, Rectangles, Rounded Rectangles, Ellipses, Triangles, Diamonds, Polygons, Arrows, 4/5/6-point Stars, Callouts, Heart, and Lightning — adjustable before committing.
- **Arabic/RTL Text Tool:** Powered by Pango + HarfBuzz for crisp Arabic, Persian, Urdu, and Pashto shaping.
- **Selections & Editing:** Rectangle, Free-form Lasso, Magic Wand, Transparent Selection, Flood Fill with Tolerance, Linear & Radial Gradients, Step Number Stamps (`① ② ③`), Interactive Crop, Resize & Skew, Color Adjustments, Filters, and One-Click Smart Background Removal.
- **18 Languages & Calm Libadwaita Identity:** Full localization across all 18 official Sadeem OS languages with proper RTL layout for Arabic, Urdu, Persian/Dari, and Pashto.

## Build & Test
```bash
cargo test --workspace
cargo build --release
```
