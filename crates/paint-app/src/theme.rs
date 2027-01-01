//! Sadeem OS Design Identity loader for `sadeem-paint`.
//! Loads `identity.css` at high application priority so legacy `/usr/share/sadeem-ui/sadeem-ui.css`
//! rules never override the editor's design tokens, and syncs `.sadeem-dark` / `.sadeem-light`
//! automatically with Libadwaita's StyleManager.

use gtk4::gdk::Display;
use gtk4::prelude::*;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};
use libadwaita as adw;

pub const SADEEM_IDENTITY_CSS: &str = include_str!("identity.css");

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
        provider.load_from_string(SADEEM_IDENTITY_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION + 10,
        );
    }
}

/// Bind `.sadeem-dark` / `.sadeem-light` CSS classes on the window to `adw::StyleManager::is_dark`.
pub fn bind_theme_classes(widget: &impl IsA<gtk4::Widget>) {
    let sm = adw::StyleManager::default();
    let apply = |w: &gtk4::Widget, dark: bool| {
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
    apply(w_ref, sm.is_dark());
    let weak = w_ref.downgrade();
    sm.connect_dark_notify(move |mgr| {
        if let Some(w) = weak.upgrade() {
            apply(&w, mgr.is_dark());
        }
    });
}
