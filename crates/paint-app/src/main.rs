//! Sadeem Paint (`sadeem-paint`) — Native Rust + GTK4/Libadwaita Photoshop-Lite Studio.

mod canvas;
mod dialogs;
mod i18n;
mod icons;
mod state;
mod text_render;
mod theme;
mod tongue;
mod value_bar;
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

    app.connect_startup(|app| {
        icons::register_custom_icon_theme();
        theme::load_css();
        let quit_act = gio::SimpleAction::new("quit", None);
        let app_weak = app.downgrade();
        quit_act.connect_activate(move |_, _| {
            if let Some(a) = app_weak.upgrade() {
                if let Some(w) = a.active_window() {
                    w.close();
                } else {
                    a.quit();
                }
            }
        });
        app.add_action(&quit_act);
        app.set_accels_for_action("app.quit", &["<Control>q", "<Control>w"]);

        let about_act = gio::SimpleAction::new("about", None);
        let app_weak2 = app.downgrade();
        about_act.connect_activate(move |_, _| {
            let dlg = adw::AboutDialog::builder()
                .application_name(i18n::tr(i18n::StrKey::AppTitle))
                .application_icon("sadeem-paint")
                .version(env!("CARGO_PKG_VERSION"))
                .developer_name("Sadeem OS")
                .website("https://github.com/saifdiv432/sadeem-paint")
                .build();
            if let Some(a) = app_weak2.upgrade() {
                if let Some(w) = a.active_window() {
                    adw::prelude::AdwDialogExt::present(&dlg, Some(&w));
                }
            }
        });
        app.add_action(&about_act);

        let sc_act = gio::SimpleAction::new("shortcuts", None);
        let app_weak3 = app.downgrade();
        sc_act.connect_activate(move |_, _| {
            let sc_win = gtk4::ShortcutsWindow::builder().modal(true).build();
            if let Some(a) = app_weak3.upgrade() {
                if let Some(w) = a.active_window() {
                    sc_win.set_transient_for(Some(&w));
                }
            }
            let sec = gtk4::ShortcutsSection::builder().visible(true).build();
            let grp = gtk4::ShortcutsGroup::builder()
                .title(i18n::tr(i18n::StrKey::AppTitle))
                .visible(true)
                .build();
            for (accel, key) in [
                ("<Control>z", i18n::StrKey::Undo),
                ("<Control><Shift>z", i18n::StrKey::Redo),
                ("<Control>s", i18n::StrKey::Save),
                ("<Control>o", i18n::StrKey::Open),
                ("<Control>q", i18n::StrKey::AppTitle),
            ] {
                let s = gtk4::ShortcutsShortcut::builder()
                    .accelerator(accel)
                    .title(i18n::tr(key))
                    .visible(true)
                    .build();
                grp.append(&s);
            }
            sec.append(&grp);
            sc_win.add_section(&sec);
            sc_win.present();
        });
        app.add_action(&sc_act);
        app.set_accels_for_action("app.shortcuts", &["F1", "<Control>question"]);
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
