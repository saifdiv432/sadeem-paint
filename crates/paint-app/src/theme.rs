//! Sadeem OS Design Identity loader for `sadeem-paint`.
//! Loads `identity.css` at high application priority so legacy `/usr/share/sadeem-ui/sadeem-ui.css`
//! rules never override the editor's design tokens, syncs `.sadeem-dark` / `.sadeem-light`
//! automatically with Libadwaita's StyleManager, and syncs `.sadeem-no-motion` with `gtk-enable-animations`.

use gtk4::gdk::Display;
use gtk4::prelude::*;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};
use libadwaita as adw;

pub const SADEEM_IDENTITY_CSS: &str = include_str!("identity.css");

pub fn load_css() {
    if let Ok(theme_env) = std::env::var("SADEEM_PAINT_THEME") {
        let sm = adw::StyleManager::default();
        match theme_env.trim().to_ascii_lowercase().as_str() {
            "light" => sm.set_color_scheme(adw::ColorScheme::ForceLight),
            "dark" => sm.set_color_scheme(adw::ColorScheme::ForceDark),
            _ => {}
        }
    }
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
        provider.load_from_string(SADEEM_IDENTITY_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION + 10,
        );
    }
}

/// Bind `.sadeem-dark` / `.sadeem-light` CSS classes on the window to `adw::StyleManager::is_dark`,
/// and `.sadeem-no-motion` to `gtk-enable-animations = false`.
pub fn bind_theme_classes(widget: &impl IsA<gtk4::Widget>) {
    let sm = adw::StyleManager::default();
    let apply_theme = |w: &gtk4::Widget, dark: bool| {
        if dark {
            w.remove_css_class("sadeem-light");
            w.add_css_class("sadeem-dark");
        } else {
            w.remove_css_class("sadeem-dark");
            w.add_css_class("sadeem-light");
        }
    };
    let w_ref = widget.upcast_ref::<gtk4::Widget>();
    w_ref.add_css_class("sadeem-paint-window");
    apply_theme(w_ref, sm.is_dark());
    let weak = w_ref.downgrade();
    sm.connect_dark_notify(move |mgr| {
        if let Some(w) = weak.upgrade() {
            apply_theme(&w, mgr.is_dark());
        }
    });

    if let Some(settings) = gtk4::Settings::default() {
        let apply_motion = |w: &gtk4::Widget, enabled: bool| {
            if enabled {
                w.remove_css_class("sadeem-no-motion");
            } else {
                w.add_css_class("sadeem-no-motion");
            }
        };
        apply_motion(w_ref, settings.is_gtk_enable_animations());
        let weak_m = w_ref.downgrade();
        settings.connect_gtk_enable_animations_notify(move |s| {
            if let Some(w) = weak_m.upgrade() {
                apply_motion(&w, s.is_gtk_enable_animations());
            }
        });
    }
}
