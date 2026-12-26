//! Ana pencere.

use crate::baglanti;
use crate::bilgi::{self, Bilgi};
use crate::defter::Durum;
use crate::dil::metin;
use crate::hata::Hata;
use crate::kart::{self, KartIstegi};
use crate::kuyruk::{Kuyruk, Olay};
use crate::satir::{Istek, Satir};
use crate::surec::Iptal;
use crate::{motor, tercihler};
use adw::prelude::*;
use gtk::{gdk, gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub struct Pencere {
    pub kok: adw::ApplicationWindow,
    app: adw::Application,
    kuyruk: Rc<Kuyruk>,
    giris: gtk::Entry,
    /// Bağlantı kutusunun altı: bekleme, hata veya seçenek kartı.
    hazirlik: adw::Bin,
    oneri: gtk::Box,
    oneri_yazisi: gtk::Label,
    onerilen: RefCell<Vec<String>>,
    /// Daha önce önerilen veya kullanılan bağlantılar bir daha önerilmez.
    gorulen: RefCell<Vec<String>>,
    liste: gtk::ListBox,
    liste_bolumu: gtk::Box,
    temizle: gtk::Button,
    bos: adw::StatusPage,
    satirlar: RefCell<HashMap<u64, Satir>>,
    iletiler: adw::ToastOverlay,
    arama: RefCell<Option<Iptal>>,
    cikis_onayli: Cell<bool>,
}

fn dikey(bosluk: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, bosluk)
}

impl Pencere {
    pub fn yeni(app: &adw::Application, kuyruk: &Rc<Kuyruk>) -> Rc<Self> {
        let m = metin();
        let giris = gtk::Entry::builder()
            .placeholder_text(m.baglanti_yapistir)
            .hexpand(true)
            .height_request(42)
            .secondary_icon_name("edit-paste-symbolic")
            .secondary_icon_tooltip_text(m.yapistir)
            .input_purpose(gtk::InputPurpose::Url)
            .build();
        let getir = gtk::Button::builder()
            .label(m.getir)
            .css_classes(["suggested-action"])
            .build();
        let ust = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        ust.append(&giris);
        ust.append(&getir);

        let oneri_yazisi = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        let oneri_getir = gtk::Button::builder()
            .label(m.getir)
            .css_classes(["flat"])
            .build();
        let oneri_kapat = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text(m.kapat)
            .css_classes(["flat", "circular"])
            .build();
        let oneri = gtk::Box::builder()
            .spacing(4)
            .visible(false)
            .css_classes(["card", "pano-onerisi"])
            .build();
        oneri.append(&oneri_yazisi);
        oneri.append(&oneri_getir);
        oneri.append(&oneri_kapat);

        let hazirlik = adw::Bin::new();
        let bos = adw::StatusPage::builder()
            .icon_name(crate::uygulama::UYGULAMA_KIMLIGI)
            .title(m.bos_baslik)
            .description(m.bos_aciklama)
            .vexpand(true)
            .build();

        let liste_basligi = gtk::Label::builder()
            .label(m.indirilenler)
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["title-4"])
            .build();
        let temizle = gtk::Button::builder()
            .label(m.bitenleri_temizle)
            .tooltip_text(m.bitenleri_temizle_ipucu)
            .css_classes(["flat"])
            .build();
        let baslik_satiri = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        baslik_satiri.append(&liste_basligi);
        baslik_satiri.append(&temizle);
        let liste = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build();
        let liste_bolumu = dikey(8);
        liste_bolumu.append(&baslik_satiri);
        liste_bolumu.append(&liste);

        let icerik = dikey(16);
        for (yon, deger) in [("top", 16), ("bottom", 24), ("start", 16), ("end", 16)] {
            icerik.set_property(&format!("margin-{yon}"), deger);
        }
        icerik.append(&ust);
        icerik.append(&oneri);
        icerik.append(&hazirlik);
        icerik.append(&liste_bolumu);
        icerik.append(&bos);
        let kaydirma = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(
                &adw::Clamp::builder()
                    .maximum_size(720)
                    .child(&icerik)
                    .build(),
            )
            .vexpand(true)
            .build();

        let cubuk = adw::HeaderBar::new();
        let klasor = gtk::Button::builder()
            .icon_name("folder-open-symbolic")
            .tooltip_text(m.klasoru_ac)
            .build();
        let ayarlar = gtk::Button::builder()
            .icon_name("emblem-system-symbolic")
            .tooltip_text(m.ayarlar)
            .build();
        cubuk.pack_start(&klasor);
        cubuk.pack_end(&ayarlar);

        let gorunum = adw::ToolbarView::builder().content(&kaydirma).build();
        gorunum.add_top_bar(&cubuk);
        let eksik = if motor::motor_yolu().is_none() {
            Some(m.motor_eksik)
        } else if !motor::ffmpeg_var() {
            Some(m.ffmpeg_eksik)
        } else {
            None
        };
        if let Some(e) = eksik {
            gorunum.add_top_bar(&adw::Banner::builder().title(e).revealed(true).build());
        }
        let iletiler = adw::ToastOverlay::new();
        iletiler.set_child(Some(&gorunum));

        let kok = adw::ApplicationWindow::builder()
            .application(app)
            .title("Heybe")
            .default_width(760)
            .default_height(780)
            .width_request(420)
            .content(&iletiler)
            .build();

        let ben = Rc::new(Self {
            kok,
            app: app.clone(),
            kuyruk: kuyruk.clone(),
            giris,
            hazirlik,
            oneri,
            oneri_yazisi,
            onerilen: RefCell::default(),
            gorulen: RefCell::default(),
            liste,
            liste_bolumu,
            temizle,
            bos,
            satirlar: RefCell::default(),
            iletiler,
            arama: RefCell::default(),
            cikis_onayli: Cell::new(false),
        });

        let bagla = |f: fn(&Rc<Self>)| {
            let z = Rc::downgrade(&ben);
            move || {
                if let Some(b) = z.upgrade() {
                    f(&b)
                }
            }
        };
        let f = bagla(Self::girdiyi_getir);
        ben.giris.connect_activate(move |_| f());
        let f = bagla(Self::girdiyi_getir);
        getir.connect_clicked(move |_| f());
        let f = bagla(Self::panodan_yapistir);
        ben.giris.connect_icon_press(move |_, _| f());
        let f = bagla(|b| {
            let urller = b.onerilen.take();
            b.getir(urller);
        });
        oneri_getir.connect_clicked(move |_| f());
        let f = bagla(|b| b.oneri.set_visible(false));
        oneri_kapat.connect_clicked(move |_| f());
        let f = bagla(|b| b.kuyruk.bitenleri_temizle());
        ben.temizle.connect_clicked(move |_| f());
        let f = bagla(Self::klasoru_ac);
        klasor.connect_clicked(move |_| f());
        let f = bagla(Self::ayarlari_ac);
        ayarlar.connect_clicked(move |_| f());
        let f = bagla(|b| {
            if b.kok.is_active() {
                b.panoya_bak()
            }
        });
        ben.kok.connect_is_active_notify(move |_| f());

        let z = Rc::downgrade(&ben);
        ben.kok.connect_close_request(move |_| match z.upgrade() {
            Some(b) => b.kapanma_istegi(),
            None => glib::Propagation::Proceed,
        });
        ben.surukle_birak_kur();

        let z = Rc::downgrade(&ben);
        kuyruk.dinle(move |olay| {
            if let Some(b) = z.upgrade() {
                b.olay(olay)
            }
        });
        let idler: Vec<u64> = kuyruk.defter.borrow().isler.iter().map(|i| i.id).collect();
        for id in idler.into_iter().rev() {
            ben.satir_ekle(id);
        }
        ben.bolumleri_tazele();
        ben
    }

    fn ileti(&self, metin: &str) {
        self.iletiler.add_toast(adw::Toast::new(metin));
    }

    // ---- Bağlantı alma ----

    fn girdiyi_getir(self: &Rc<Self>) {
        let urller = baglanti::girdiden(&self.giris.text());
        if urller.is_empty() {
            self.giris.add_css_class("error");
            self.ileti(metin().baglanti_degil);
            return;
        }
        self.getir(urller);
    }

    fn panodan_yapistir(self: &Rc<Self>) {
        let ben = self.clone();
        glib::spawn_future_local(async move {
            let m = ben.kok.clipboard().read_text_future().await;
            if let Ok(Some(m)) = m {
                ben.giris.set_text(m.trim());
                ben.girdiyi_getir();
            }
        });
    }

    /// Panoda bilinen bir platformun yeni bağlantısı varsa önerir. İstek göndermez.
    fn panoya_bak(self: &Rc<Self>) {
        let pano = self.kok.clipboard();
        if !self.kuyruk.ayar.borrow().panoyu_izle
            || !pano.formats().contains_type(glib::Type::STRING)
        {
            return;
        }
        let ben = self.clone();
        glib::spawn_future_local(async move {
            let Ok(Some(m)) = pano.read_text_future().await else {
                return;
            };
            let urller: Vec<String> = baglanti::ayikla(&m)
                .into_iter()
                .filter(|u| baglanti::bilinen_platform(u).is_some())
                .collect();
            let yeni = urller.iter().any(|u| !ben.gorulen.borrow().contains(u));
            if !yeni || ben.giris.text().contains(&urller[0]) {
                return;
            }
            let m = metin();
            let ozet = match &urller[..] {
                [tek] => tek.trim_start_matches("https://").to_owned(),
                _ => (m.n_baglanti)(urller.len()),
            };
            ben.oneri_yazisi
                .set_label(&format!("{}: {ozet}", m.panoda_var));
            ben.gorulen.borrow_mut().extend(urller.iter().cloned());
            ben.onerilen.replace(urller);
            ben.oneri.set_visible(true);
        });
    }

    /// Bağlantıları açar: tekse bilgisini getirir, çoksa seçim listesi gösterir.
    pub fn getir(self: &Rc<Self>, urller: Vec<String>) {
        if let Some(eski) = self.arama.take() {
            eski.et();
        }
        let Some(ilk) = urller.first().cloned() else {
            return;
        };
        self.oneri.set_visible(false);
        self.giris.remove_css_class("error");
        self.gorulen.borrow_mut().extend(urller.iter().cloned());
        self.giris.set_text(&urller.join(" "));
        if urller.len() > 1 {
            let baslik = (metin().n_baglanti)(urller.len());
            self.kart_goster(bilgi::coklu(urller, baslik));
            return;
        }

        self.bekleme_goster();
        let z = Rc::downgrade(self);
        let iptal = self.kuyruk.bilgi_getir(ilk, move |sonuc| {
            let Some(b) = z.upgrade() else { return };
            b.arama.take();
            match sonuc {
                Ok(bilgi) => b.kart_goster(bilgi),
                Err(h) => b.hata_goster(&h),
            }
        });
        self.arama.replace(Some(iptal));
    }

    fn hazirligi_kapat(&self) {
        self.hazirlik.set_child(gtk::Widget::NONE);
        self.bolumleri_tazele();
    }

    fn bekleme_goster(self: &Rc<Self>) {
        let m = metin();
        let kutu = gtk::Box::builder()
            .spacing(12)
            .css_classes(["card", "hazirlik"])
            .build();
        kutu.append(&gtk::Spinner::builder().spinning(true).build());
        kutu.append(
            &gtk::Label::builder()
                .label(m.araniyor)
                .xalign(0.0)
                .hexpand(true)
                .build(),
        );
        let vazgec = gtk::Button::builder()
            .label(m.vazgec)
            .css_classes(["flat"])
            .build();
        let z = Rc::downgrade(self);
        vazgec.connect_clicked(move |_| {
            if let Some(b) = z.upgrade() {
                if let Some(i) = b.arama.take() {
                    i.et();
                }
                b.hazirligi_kapat();
            }
        });
        kutu.append(&vazgec);
        self.hazirlik.set_child(Some(&kutu));
        self.bolumleri_tazele();
    }

    fn hata_goster(self: &Rc<Self>, h: &Hata) {
        let m = metin();
        let kutu = gtk::Box::builder()
            .spacing(12)
            .css_classes(["card", "hazirlik"])
            .build();
        kutu.append(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
        kutu.append(
            &gtk::Label::builder()
                .label(m.hata(h.tur))
                .xalign(0.0)
                .wrap(true)
                .hexpand(true)
                .build(),
        );
        if !h.ayrinti.is_empty() {
            let d = gtk::Button::builder()
                .label(m.ayrinti)
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();
            let (z, ayrinti) = (Rc::downgrade(self), h.ayrinti.clone());
            d.connect_clicked(move |_| {
                if let Some(b) = z.upgrade() {
                    b.ayrinti_goster(&ayrinti)
                }
            });
            kutu.append(&d);
        }
        let d = gtk::Button::builder()
            .label(m.yeniden_dene)
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        let z = Rc::downgrade(self);
        d.connect_clicked(move |_| {
            if let Some(b) = z.upgrade() {
                b.girdiyi_getir()
            }
        });
        kutu.append(&d);
        self.hazirlik.set_child(Some(&kutu));
        self.bolumleri_tazele();
    }

    fn kart_goster(self: &Rc<Self>, bilgi: Bilgi) {
        let son = self.kuyruk.ayar.borrow().son.clone();
        let z = Rc::downgrade(self);
        let kart = kart::kur(bilgi, son, move |istek| {
            let Some(b) = z.upgrade() else { return };
            match istek {
                KartIstegi::Kapat => {
                    b.giris.set_text("");
                    b.hazirligi_kapat();
                }
                KartIstegi::TumListe(adres) => b.getir(vec![adres]),
                KartIstegi::Indir(ogeler, secenek, kalite_secildi) => {
                    b.kuyruk.ayar_degistir(|a| {
                        // Kesit, altyazı ve boyut sınırı o videoya özgüdür.
                        let kalite = match kalite_secildi {
                            true => secenek.kalite,
                            false => a.son.kalite,
                        };
                        a.son = crate::secenek::Secenek {
                            kalite,
                            bas: None,
                            son: None,
                            altyazi: None,
                            sigdir_mb: None,
                            ..secenek.clone()
                        };
                    });
                    b.giris.set_text("");
                    b.hazirligi_kapat();
                    b.kuyruk.ekle(ogeler, &secenek);
                }
            }
        });
        self.hazirlik.set_child(Some(&kart));
        self.bolumleri_tazele();
    }

    fn surukle_birak_kur(self: &Rc<Self>) {
        let hedef = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::COPY);
        let kok = self.kok.clone();
        hedef.connect_enter(move |_, _, _| {
            kok.add_css_class("birak-hedefi");
            gdk::DragAction::COPY
        });
        let kok = self.kok.clone();
        hedef.connect_leave(move |_| kok.remove_css_class("birak-hedefi"));
        let z = Rc::downgrade(self);
        hedef.connect_drop(move |_, deger, _, _| {
            let Some(b) = z.upgrade() else { return false };
            b.kok.remove_css_class("birak-hedefi");
            let urller = baglanti::ayikla(&deger.get::<String>().unwrap_or_default());
            let var = !urller.is_empty();
            b.getir(urller);
            var
        });
        self.kok.add_controller(hedef);
    }

    // ---- İndirilenler ----

    fn satir_ekle(self: &Rc<Self>, id: u64) {
        let Some(is) = self.kuyruk.is(id) else { return };
        let z = Rc::downgrade(self);
        let satir = Satir::yeni(&is, move |istek| {
            if let Some(b) = z.upgrade() {
                b.satir_istegi(id, istek)
            }
        });
        satir.guncelle(&is, self.kuyruk.ilerlemesi(id).as_ref());
        self.liste.prepend(&satir.kok);
        self.satirlar.borrow_mut().insert(id, satir);
    }

    fn bolumleri_tazele(&self) {
        let defter = self.kuyruk.defter.borrow();
        let var = !defter.isler.is_empty();
        self.liste_bolumu.set_visible(var);
        self.bos
            .set_visible(!var && self.hazirlik.child().is_none());
        let biten = defter
            .isler
            .iter()
            .any(|i| matches!(i.durum, Durum::Bitti { .. }));
        self.temizle.set_visible(biten);
    }

    fn olay(self: &Rc<Self>, olay: Olay) {
        match olay {
            Olay::Eklendi(id) => self.satir_ekle(id),
            Olay::Silindi(id) => {
                if let Some(s) = self.satirlar.borrow_mut().remove(&id) {
                    self.liste.remove(&s.kok);
                }
            }
            Olay::Ilerledi(id) => {
                if let (Some(s), Some(is)) = (self.satirlar.borrow().get(&id), self.kuyruk.is(id)) {
                    s.ilerlet(&is, self.kuyruk.ilerlemesi(id).as_ref());
                }
                return;
            }
            Olay::Degisti(id) | Olay::Sonuclandi(id) => {
                if let (Some(s), Some(is)) = (self.satirlar.borrow().get(&id), self.kuyruk.is(id)) {
                    s.guncelle(&is, self.kuyruk.ilerlemesi(id).as_ref());
                }
            }
        }
        if let Olay::Sonuclandi(id) = olay {
            self.bildir(id);
        }
        self.bolumleri_tazele();
    }

    /// Pencere önde değilken sonucu masaüstü bildirimiyle duyurur.
    fn bildir(&self, id: u64) {
        if self.kok.is_active() || !self.kuyruk.ayar.borrow().bildirim {
            return;
        }
        let Some(is) = self.kuyruk.is(id) else { return };
        let m = metin();
        let b = gio::Notification::new(match is.durum {
            Durum::Hatali(_) => m.hata_bildirim,
            _ => m.bitti_bildirim,
        });
        b.set_body(Some(&is.baslik));
        self.app.send_notification(Some(&format!("is-{id}")), &b);
    }

    fn satir_istegi(self: &Rc<Self>, id: u64, istek: Istek) {
        let Some(is) = self.kuyruk.is(id) else { return };
        match istek {
            Istek::Durdur => self.kuyruk.durdur(id),
            Istek::Surdur => self.kuyruk.surdur(id),
            Istek::Kaldir => self.kuyruk.sil(id),
            Istek::Kopyala => {
                self.gorulen.borrow_mut().push(is.url.clone());
                self.kok.clipboard().set_text(&is.url);
                self.ileti(metin().kopyalandi);
            }
            Istek::Ayrinti => {
                if let Durum::Hatali(h) = &is.durum {
                    self.ayrinti_goster(&h.ayrinti)
                }
            }
            Istek::Ac | Istek::KlasordeGoster => {
                let Durum::Bitti { dosya, .. } = &is.durum else {
                    return;
                };
                if !dosya.exists() {
                    if let Some(s) = self.satirlar.borrow().get(&id) {
                        s.guncelle(&is, None);
                    }
                    self.ileti(metin().dosya_yok);
                    return;
                }
                let f = gtk::FileLauncher::new(Some(&gio::File::for_path(dosya)));
                let ben = self.clone();
                glib::spawn_future_local(async move {
                    let sonuc = match istek {
                        Istek::Ac => f.launch_future(Some(&ben.kok)).await,
                        _ => f.open_containing_folder_future(Some(&ben.kok)).await,
                    };
                    ben.acma_sonucu(sonuc);
                });
            }
        }
    }

    fn acma_sonucu(&self, sonuc: Result<(), glib::Error>) {
        if let Err(h) = sonuc
            && !h.matches(gtk::DialogError::Dismissed)
        {
            eprintln!("heybe: {h}");
            self.ileti(metin().acilamadi);
        }
    }

    fn ayrinti_goster(&self, ayrinti: &str) {
        let m = metin();
        let d = adw::AlertDialog::new(Some(m.ayrinti), None);
        d.set_extra_child(Some(
            &gtk::Label::builder()
                .label(ayrinti)
                .wrap(true)
                .wrap_mode(pango::WrapMode::WordChar)
                .selectable(true)
                .xalign(0.0)
                .css_classes(["monospace"])
                .build(),
        ));
        d.add_response("kapat", m.kapat);
        d.present(Some(&self.kok));
    }

    fn klasoru_ac(self: &Rc<Self>) {
        let klasor = self.kuyruk.ayar.borrow().klasor.clone();
        if std::fs::create_dir_all(&klasor).is_err() {
            self.ileti(metin().klasor_hatasi);
            return;
        }
        let f = gtk::FileLauncher::new(Some(&gio::File::for_path(klasor)));
        let ben = self.clone();
        glib::spawn_future_local(async move {
            let sonuc = f.launch_future(Some(&ben.kok)).await;
            ben.acma_sonucu(sonuc);
        });
    }

    fn ayarlari_ac(self: &Rc<Self>) {
        let z = Rc::downgrade(self);
        tercihler::goster(&self.kok, &self.kuyruk, move || {
            // Dil değişince pencere yeni metinlerle yeniden kurulur.
            if let Some(b) = z.upgrade() {
                crate::uygulama::dil_degisti(&b.app);
            }
        });
    }

    // ---- Kapanış ----

    /// Onay sormadan kapatır.
    pub fn birak(&self) {
        self.cikis_onayli.set(true);
        self.kok.close();
    }

    fn kapanma_istegi(self: &Rc<Self>) -> glib::Propagation {
        if self.cikis_onayli.get() || self.kuyruk.etkin_sayisi() == 0 {
            return glib::Propagation::Proceed;
        }
        let m = metin();
        let d = adw::AlertDialog::new(Some(m.cikis_baslik), Some(m.cikis_aciklama));
        d.add_response("vazgec", m.vazgec);
        d.add_response("cik", m.cik);
        d.set_response_appearance("cik", adw::ResponseAppearance::Destructive);
        d.set_close_response("vazgec");
        let z = Rc::downgrade(self);
        d.connect_response(Some("cik"), move |_, _| {
            if let Some(b) = z.upgrade() {
                b.birak();
            }
        });
        d.present(Some(&self.kok));
        glib::Propagation::Stop
    }
}
