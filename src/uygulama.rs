//! Komut satırı ve uygulama ömrü.

use crate::kuyruk::Kuyruk;
use crate::pencere::Pencere;
use crate::{baglanti, dil};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

pub const UYGULAMA_KIMLIGI: &str = "io.heybe.Heybe";

thread_local! {
    static KUYRUK: OnceCell<Rc<Kuyruk>> = const { OnceCell::new() };
    static PENCERE: RefCell<Option<Rc<Pencere>>> = const { RefCell::new(None) };
}

fn kuyruk() -> Rc<Kuyruk> {
    KUYRUK.with(|k| k.get_or_init(Kuyruk::yeni).clone())
}

fn pencere(app: &adw::Application) -> Rc<Pencere> {
    let var = PENCERE.with_borrow(Clone::clone);
    var.unwrap_or_else(|| {
        let p = Pencere::yeni(app, &kuyruk());
        PENCERE.set(Some(p.clone()));
        p
    })
}

/// Pencereyi seçilen dilde yeniden kurar; indirmeler sürer.
pub fn dil_degisti(app: &adw::Application) {
    dil::ayarla(kuyruk().ayar.borrow().dil);
    let app = app.clone();
    // Kapanan ayar penceresinin olayı bitince yapılır.
    glib::idle_add_local_once(move || {
        let _tut = app.hold();
        if let Some(eski) = PENCERE.take() {
            eski.birak();
        }
        pencere(&app).kok.present();
    });
}

pub fn calistir() -> glib::ExitCode {
    // Kullanım iletisi de seçilen dilde yazılır.
    dil::ayarla(None);
    let bilinmeyen = std::env::args()
        .skip(1)
        .any(|a| baglanti::girdiden(&a).is_empty());
    if bilinmeyen {
        eprintln!("{}", dil::metin().kullanim);
        return glib::ExitCode::from(2);
    }

    let app = adw::Application::new(
        Some(UYGULAMA_KIMLIGI),
        gio::ApplicationFlags::HANDLES_COMMAND_LINE,
    );
    app.connect_startup(|_| {
        gtk::Window::set_default_icon_name(UYGULAMA_KIMLIGI);
        dil::ayarla(kuyruk().ayar.borrow().dil);
        let bicim = gtk::CssProvider::new();
        bicim.load_from_string(include_str!("bicim.css"));
        if let Some(e) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &e,
                &bicim,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    app.connect_command_line(|app, satir| {
        let p = pencere(app);
        p.kok.present();
        let urller: Vec<String> = satir
            .arguments()
            .iter()
            .skip(1)
            .flat_map(|a| baglanti::girdiden(&a.to_string_lossy()))
            .collect();
        p.getir(urller);
        glib::ExitCode::SUCCESS
    });
    // Bildirime tıklanınca pencere öne gelir.
    app.connect_activate(|app| pencere(app).kok.present());
    app.connect_shutdown(|_| kuyruk().hepsini_durdur());
    app.run()
}
