//! Sadeem Paint (`sadeem-paint`) — Native Rust + GTK4/Libadwaita Photoshop-Lite Studio.

mod canvas;
mod dialogs;
mod i18n;
mod icons;
mod state;
mod text_render;
mod theme;
mod window;

use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;

const APP_ID: &str = "org.sadeem.Paint";

fn main() {
    i18n::init_system_lang();

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    app.connect_startup(|_| {
        icons::register_custom_icon_theme();
        theme::load_css();
    });

    app.connect_activate(|app| {
        if let Some(win) = app.active_window() {
            win.present();
            return;
        }
        let win = window::build_main_window(app, None);
        win.present();
    });

    app.connect_open(|app, files, _| {
        let initial = files.first().and_then(|f| f.path());
        let win = window::build_main_window(app, initial);
        win.present();
    });

    app.run();
}
