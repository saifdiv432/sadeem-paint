//! Sadeem OS 45 calm Libadwaita CSS styling for Sadeem Paint v1.2.
//! Unified Libadwaita proportions (8px radius, 30px bar height across all toolbar/header controls;
//! floating canvas docks use 999px frosted pills). Burgundy (#7a1c33) is strictly reserved for
//! primary confirmation actions and subtle active focus rings.

use gtk4::gdk::Display;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};

pub const SADEEM_PAINT_CSS: &str = r#"
.sadeem-primary-btn {
    background-color: @accent_bg_color;
    color: @accent_fg_color;
    border-radius: 10px;
    font-weight: 600;
    padding: 3px 13px;
    min-height: 30px;
}
.sadeem-primary-btn:hover {
    background-color: shade(@accent_bg_color, 1.10);
}
.sadeem-primary-btn:active {
    background-color: shade(@accent_bg_color, 0.90);
}

.sadeem-pill-btn {
    border-radius: 8px;
    padding: 3px 11px;
    min-height: 30px;
}

.sadeem-pill-btn > button {
    border-radius: 8px;
    min-height: 30px;
    padding: 3px 11px;
}

.sadeem-menu-bar {
    background-color: @headerbar_bg_color;
    border-bottom: 1px solid alpha(@borders, 0.55);
    padding: 2px 8px;
}

.sadeem-menu-bar menubutton > button {
    border-radius: 6px;
    padding: 2px 10px;
    min-height: 26px;
    font-weight: 500;
    font-size: 0.93em;
}

.sadeem-tab-strip {
    background-color: alpha(@window_fg_color, 0.04);
    border-bottom: 1px solid alpha(@borders, 0.65);
    padding: 4px 8px;
}

.sadeem-tab-pill {
    border-radius: 8px;
    padding: 2px 6px 2px 10px;
    min-height: 28px;
    background-color: transparent;
    border: 1px solid transparent;
}
.sadeem-tab-pill:hover {
    background-color: alpha(@window_fg_color, 0.07);
}
.sadeem-tab-pill-active {
    background-color: @window_bg_color;
    border: 1px solid alpha(@window_fg_color, 0.16);
}
.sadeem-tab-close {
    min-width: 20px;
    min-height: 20px;
    padding: 0;
    border-radius: 6px;
}

.sadeem-context-bar {
    background-color: @headerbar_bg_color;
    border-bottom: 1px solid alpha(@borders, 0.7);
    padding: 5px 10px;
}
.sadeem-context-bar button,
.sadeem-context-bar menubutton > button,
.sadeem-context-bar dropdown > button {
    border-radius: 8px;
    min-height: 30px;
}

.sadeem-bottom-dock {
    background-color: alpha(@window_bg_color, 0.94);
    border: 1px solid alpha(@window_fg_color, 0.16);
    border-radius: 14px;
    padding: 6px 12px;
    box-shadow: 0 6px 20px alpha(black, 0.30);
}
.sadeem-bottom-dock button {
    border-radius: 10px;
    min-height: 30px;
    padding: 3px 13px;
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
    border-radius: 10px;
    background: transparent;
}
.sadeem-tool-btn:checked {
    background-color: alpha(@accent_bg_color, 0.22);
    color: @accent_color;
    box-shadow: inset 0 0 0 1px alpha(@accent_bg_color, 0.50);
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
    box-shadow: 0 0 0 2px @accent_bg_color;
    border-radius: 10px;
}

.sadeem-layer-row {
    border-radius: 8px;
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
    box-shadow: 0 0 0 2px @accent_bg_color;
    border-radius: 6px;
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
    background-color: alpha(@window_bg_color, 0.95);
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
        let shared = std::path::Path::new("/usr/share/sadeem-ui/sadeem-ui.css");
        if shared.is_file() {
            let shared_prov = CssProvider::new();
            shared_prov.load_from_path(shared);
            gtk4::style_context_add_provider_for_display(
                &display,
                &shared_prov,
                STYLE_PROVIDER_PRIORITY_APPLICATION - 1,
            );
        }
        let provider = CssProvider::new();
        provider.load_from_string(SADEEM_PAINT_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
