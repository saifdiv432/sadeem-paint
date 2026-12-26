//! Sadeem OS 45 calm Libadwaita CSS styling for Sadeem Paint v2.
//! Burgundy (#7a1c33) is strictly reserved for primary actions and subtle focus rings.
//! Active tools, layers, tabs, cards, and backdrops remain calm neutral Libadwaita grays.

use gtk4::gdk::Display;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};

pub const SADEEM_PAINT_CSS: &str = r#"
@define-color accent_bg_color #7a1c33;
@define-color accent_fg_color #ffffff;
@define-color accent_color #9c2944;

.sadeem-primary-btn {
    background-color: #7a1c33;
    color: #ffffff;
    border-radius: 9999px;
    font-weight: 600;
    padding: 4px 14px;
    min-height: 28px;
}
.sadeem-primary-btn:hover {
    background-color: #8f223d;
}
.sadeem-primary-btn:active {
    background-color: #651629;
}

.sadeem-pill-btn {
    border-radius: 9999px;
    padding: 4px 12px;
    min-height: 28px;
}

.sadeem-context-bar {
    background-color: @headerbar_bg_color;
    border-bottom: 1px solid alpha(@borders, 0.7);
    padding: 5px 10px;
}

.sadeem-selection-banner {
    background-color: alpha(@window_fg_color, 0.08);
    border-bottom: 1px solid alpha(@borders, 0.7);
    padding: 4px 12px;
}

.sadeem-tool-rail {
    background-color: @sidebar_bg_color;
    border-right: 1px solid alpha(@borders, 0.7);
    padding: 8px 6px;
}
.sadeem-tool-rail:dir(rtl) {
    border-right: none;
    border-left: 1px solid alpha(@borders, 0.7);
}

.sadeem-layers-panel {
    background-color: @sidebar_bg_color;
    border-left: 1px solid alpha(@borders, 0.7);
}
.sadeem-layers-panel:dir(rtl) {
    border-left: none;
    border-right: 1px solid alpha(@borders, 0.7);
}

.sadeem-tool-btn {
    min-width: 34px;
    min-height: 34px;
    padding: 4px;
    border-radius: 8px;
}
.sadeem-tool-btn:checked {
    background-color: alpha(@window_fg_color, 0.15);
    box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.25);
}

.sadeem-shape-tile {
    min-width: 34px;
    min-height: 34px;
    padding: 4px;
    border-radius: 8px;
}
.sadeem-shape-tile-active {
    background-color: alpha(@window_fg_color, 0.16);
    box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.28);
}

.sadeem-swatch-btn {
    min-width: 18px;
    min-height: 18px;
    padding: 0;
    margin: 1px;
    border-radius: 5px;
    border: 1px solid alpha(@window_fg_color, 0.22);
}
.sadeem-swatch-btn:hover {
    border-color: alpha(@window_fg_color, 0.65);
}

.sadeem-color-well-active {
    box-shadow: 0 0 0 2px #7a1c33;
    border-radius: 8px;
}

.sadeem-layer-row {
    border-radius: 10px;
    padding: 5px 7px;
    margin: 2px 6px;
}
.sadeem-layer-row-active {
    background-color: alpha(@window_fg_color, 0.12);
    box-shadow: inset 0 0 0 1px alpha(@window_fg_color, 0.20);
}

.sadeem-thumb-frame {
    border-radius: 5px;
    border: 1px solid alpha(@window_fg_color, 0.24);
}
.sadeem-thumb-editing {
    box-shadow: 0 0 0 2px #7a1c33;
    border-radius: 5px;
}

.sadeem-status-bar {
    background-color: @headerbar_bg_color;
    border-top: 1px solid alpha(@borders, 0.7);
    padding: 3px 12px;
    font-size: 12px;
}

.sadeem-canvas-viewport {
    background-color: alpha(@window_fg_color, 0.055);
}

.sadeem-ai-overlay-pill {
    background-color: alpha(@window_bg_color, 0.94);
    border: 1px solid alpha(@window_fg_color, 0.18);
    border-radius: 999px;
    padding: 10px 22px;
    box-shadow: 0 8px 28px alpha(black, 0.36);
}

.sadeem-ai-overlay-pill label {
    font-weight: 600;
}
"#;

pub fn load_css() {
    if let Some(display) = Display::default() {
        let provider = CssProvider::new();
        provider.load_from_string(SADEEM_PAINT_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
