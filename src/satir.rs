//! İndirilenler listesindeki tek satır.

use crate::bilgi::boyut_yaz;
use crate::defter::{Durum, Is};
use crate::dil::metin;
use crate::ilerleme::Ilerleme;
use crate::resim;
use crate::secenek::sure_yaz;
use gtk::{gio, pango, prelude::*};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Istek {
    Durdur,
    Surdur,
    Ac,
    KlasordeGoster,
    Kopyala,
    Ayrinti,
    Kaldir,
}

pub struct Satir {
    pub kok: gtk::ListBoxRow,
    goruntu: gtk::Picture,
    baslik: gtk::Label,
    alt: gtk::Label,
    cubuk: gtk::ProgressBar,
    dugme: gtk::Button,
    klasor: gtk::Button,
    menu: gio::Menu,
    ana_istek: Rc<RefCell<Istek>>,
}

/// Küçük resim kutusu: resim gelene dek film simgesi görünür.
pub fn resim_kutusu(genislik: i32, yukseklik: i32) -> (gtk::Overlay, gtk::Picture) {
    let simge = gtk::Image::builder()
        .icon_name("video-x-generic-symbolic")
        .pixel_size(yukseklik / 3)
        .opacity(0.4)
        .build();
    let resim = gtk::Picture::builder()
        .content_fit(gtk::ContentFit::Cover)
        .can_shrink(true)
        .build();
    let kutu = gtk::Overlay::builder()
        .child(&simge)
        .width_request(genislik)
        .height_request(yukseklik)
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Center)
        .overflow(gtk::Overflow::Hidden)
        .css_classes(["kucuk-resim"])
        .build();
    kutu.add_overlay(&resim);
    (kutu, resim)
}

impl Satir {
    pub fn yeni(is: &Is, istek: impl Fn(Istek) + 'static) -> Self {
        let m = metin();
        let istek = Rc::new(istek);
        let (kutu, goruntu) = resim_kutusu(96, 54);

        let baslik = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(pango::EllipsizeMode::End)
            .css_classes(["heading"])
            .build();
        let alt = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .css_classes(["caption", "dim-label", "numeric"])
            .build();
        let cubuk = gtk::ProgressBar::builder().margin_top(4).build();
        let orta = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(3)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .build();
        orta.append(&baslik);
        orta.append(&alt);
        orta.append(&cubuk);

        let duz_dugme = || {
            gtk::Button::builder()
                .valign(gtk::Align::Center)
                .css_classes(["flat", "circular"])
                .build()
        };
        let dugme = duz_dugme();
        let ana_istek = Rc::new(RefCell::new(Istek::Durdur));
        dugme.connect_clicked({
            let (istek, ana) = (istek.clone(), ana_istek.clone());
            move |_| {
                let secilen = *ana.borrow();
                istek(secilen)
            }
        });
        let klasor = duz_dugme();
        klasor.set_icon_name("folder-open-symbolic");
        klasor.set_tooltip_text(Some(m.klasorde_goster));
        klasor.connect_clicked({
            let istek = istek.clone();
            move |_| istek(Istek::KlasordeGoster)
        });

        let menu = gio::Menu::new();
        let menu_dugmesi = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .menu_model(&menu)
            .valign(gtk::Align::Center)
            .css_classes(["flat", "circular"])
            .build();
        // İpucu, açılan menünün üstünü örttüğü için yalnızca erişilebilir ad verilir.
        menu_dugmesi.update_property(&[gtk::accessible::Property::Label(m.daha_fazla)]);

        let satir = gtk::Box::builder()
            .spacing(12)
            .margin_top(10)
            .margin_bottom(10)
            .margin_start(12)
            .margin_end(8)
            .build();
        satir.append(&kutu);
        satir.append(&orta);
        let dugmeler = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dugmeler.append(&dugme);
        dugmeler.append(&klasor);
        dugmeler.append(&menu_dugmesi);
        satir.append(&dugmeler);

        let kok = gtk::ListBoxRow::builder()
            .child(&satir)
            .activatable(false)
            .selectable(false)
            .build();
        let eylemler = gio::SimpleActionGroup::new();
        for (ad, i) in [
            ("kopyala", Istek::Kopyala),
            ("ayrinti", Istek::Ayrinti),
            ("kaldir", Istek::Kaldir),
        ] {
            let eylem = gio::SimpleAction::new(ad, None);
            let istek = istek.clone();
            eylem.connect_activate(move |_, _| istek(i));
            eylemler.add_action(&eylem);
        }
        kok.insert_action_group("satir", Some(&eylemler));

        let ben = Self {
            kok,
            goruntu,
            baslik,
            alt,
            cubuk,
            dugme,
            klasor,
            menu,
            ana_istek,
        };
        ben.resmi_getir(is);
        ben.guncelle(is, None);
        ben
    }

    fn resmi_getir(&self, is: &Is) {
        let goruntu = self.goruntu.clone();
        resim::getir(
            is.kucuk_resim.clone(),
            Some(resim::onbellek_yolu(is.id)),
            move |d| goruntu.set_paintable(Some(&d)),
        );
    }

    /// Satırı kaydın son durumuna getirir.
    pub fn guncelle(&self, is: &Is, ilerleme: Option<&Ilerleme>) {
        let m = metin();
        self.baslik.set_label(&is.baslik);
        self.baslik.set_tooltip_text(Some(&is.baslik));

        let (istek, simge, ipucu) = match is.durum {
            Durum::Bekliyor | Durum::Calisiyor => {
                (Istek::Durdur, "media-playback-pause-symbolic", m.durdur)
            }
            Durum::Durdu => (Istek::Surdur, "media-playback-start-symbolic", m.surdur),
            Durum::Bitti { .. } => (Istek::Ac, "media-playback-start-symbolic", m.ac),
            Durum::Hatali(_) => (Istek::Surdur, "view-refresh-symbolic", m.yeniden_dene),
        };
        self.ana_istek.replace(istek);
        self.dugme.set_icon_name(simge);
        self.dugme.set_tooltip_text(Some(ipucu));
        let bitti = matches!(is.durum, Durum::Bitti { .. });
        self.klasor.set_visible(bitti);
        if bitti && self.goruntu.paintable().is_none() {
            self.resmi_getir(is);
        }

        self.menu.remove_all();
        self.menu
            .append(Some(m.baglantiyi_kopyala), Some("satir.kopyala"));
        if matches!(&is.durum, Durum::Hatali(h) if !h.ayrinti.is_empty()) {
            self.menu.append(Some(m.ayrinti), Some("satir.ayrinti"));
        }
        self.menu
            .append(Some(m.listeden_kaldir), Some("satir.kaldir"));

        self.alt.remove_css_class("error");
        self.cubuk.set_visible(is.durum == Durum::Calisiyor);
        if is.durum == Durum::Calisiyor {
            self.ilerlet(is, ilerleme);
            return;
        }
        let son = match &is.durum {
            Durum::Bitti { dosya, .. } if !dosya.exists() => m.dosya_yok.to_owned(),
            Durum::Bitti { boyut, .. } => boyut_yaz(*boyut as f64),
            Durum::Hatali(h) => {
                self.alt.add_css_class("error");
                self.alt.set_label(m.hata(h.tur));
                return;
            }
            Durum::Durdu => m.durduruldu.to_owned(),
            _ => m.bekliyor.to_owned(),
        };
        self.alt.set_label(&self.ozet(is, &[son]));
    }

    /// Yalnızca ilerleme çubuğunu ve alt yazıyı yeniler.
    pub fn ilerlet(&self, is: &Is, ilerleme: Option<&Ilerleme>) {
        let m = metin();
        let Some(i) = ilerleme else {
            self.cubuk.set_fraction(0.0);
            self.alt
                .set_label(&self.ozet(is, &[m.baslatiliyor.to_owned()]));
            return;
        };
        match i.oran {
            Some(o) => self.cubuk.set_fraction(o),
            None => self.cubuk.pulse(),
        }
        let yuzde = i.oran.map(|o| (o * 100.0) as u32);
        let mut ek = Vec::new();
        match (i.isleniyor, yuzde) {
            (true, Some(y)) => ek.push((m.kucultuluyor)(y)),
            (true, None) => ek.push(m.isleniyor.to_owned()),
            (false, y) => {
                ek.extend(y.map(m.yuzde));
                ek.extend(i.hiz.map(|h| (m.hiz)(boyut_yaz(h))));
                ek.extend(i.kalan_sn.map(|k| (m.kalan)(sure_yaz(k))));
            }
        }
        self.alt.set_label(&self.ozet(is, &ek));
    }

    fn ozet(&self, is: &Is, ek: &[String]) -> String {
        let mut p = vec![
            is.platform.clone(),
            is.secenek.ozet(metin().en_iyi, is.gercek_kalite),
        ];
        p.extend_from_slice(ek);
        p.join("  ·  ")
    }
}
