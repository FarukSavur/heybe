//! Bulunan videonun önizlemesi ve indirme seçenekleri.

use crate::bilgi::{Bilgi, Oge, boyut_yaz};
use crate::dil::metin;
use crate::resim;
use crate::satir::resim_kutusu;
use crate::secenek::{
    BOYUT_SINIRLARI, GENEL_KALITELER, SES_HIZLARI, Secenek, SesBicimi, Tur, VideoBicimi, sure_coz,
    sure_yaz,
};
use adw::prelude::*;
use gtk::{glib, pango};
use std::cell::Cell;
use std::rc::Rc;

pub enum KartIstegi {
    /// Son bilgi: kaliteyi kullanıcı mı seçti.
    Indir(Vec<Oge>, Secenek, bool),
    Kapat,
    TumListe(String),
}

struct Kart {
    bilgi: Bilgi,
    onceki: Secenek,
    kaliteler: Vec<Option<u32>>,
    kalite_secildi: Cell<bool>,
    video: gtk::ToggleButton,
    kalite: adw::ComboRow,
    bicim: adw::ComboRow,
    ses_bicimi: adw::ComboRow,
    ses_hizi: adw::ComboRow,
    bas: adw::EntryRow,
    son: adw::EntryRow,
    altyazi: adw::ComboRow,
    sponsor: adw::SwitchRow,
    sigdir: adw::ComboRow,
    secimler: Vec<gtk::CheckButton>,
    liste: adw::ExpanderRow,
    indir: gtk::Button,
}

fn secmeli(baslik: &str, secenekler: &[&str], secili: usize) -> adw::ComboRow {
    let satir = adw::ComboRow::builder()
        .title(baslik)
        .model(&gtk::StringList::new(secenekler))
        .build();
    satir.set_selected(secili as u32);
    satir
}

/// Kayıtlı tercihi aşmayan ilk kalite; tercih yoksa en iyisi.
fn kalite_sirasi(kaliteler: &[Option<u32>], en_iyi: Option<u32>, tercih: Option<u32>) -> usize {
    let Some(t) = tercih else { return 0 };
    kaliteler
        .iter()
        .position(|k| k.or(en_iyi).is_some_and(|k| k <= t))
        .unwrap_or(kaliteler.len() - 1)
}

impl Kart {
    fn tur(&self) -> Tur {
        if self.video.is_active() {
            Tur::Video
        } else {
            Tur::Ses
        }
    }

    /// Kesit alanlarını okur; geçersizse kutuyu işaretler ve None döner.
    fn kesit(&self) -> Option<(Option<f64>, Option<f64>)> {
        let oku = |satir: &adw::EntryRow| -> Result<Option<f64>, ()> {
            let m = satir.text();
            if m.trim().is_empty() {
                return Ok(None);
            }
            let sure = self.bilgi.sure.unwrap_or(f64::MAX);
            sure_coz(&m)
                .filter(|s| *s <= sure + 1.0)
                .map(Some)
                .ok_or(())
        };
        let (bas, mut son) = (oku(&self.bas), oku(&self.son));
        if let (Ok(Some(b)), Ok(Some(s))) = (bas, son)
            && s <= b
        {
            son = Err(());
        }
        for (satir, hatali) in [(&self.bas, bas.is_err()), (&self.son, son.is_err())] {
            if hatali {
                satir.add_css_class("error");
            } else {
                satir.remove_css_class("error");
            }
        }
        Some((bas.ok()?, son.ok()?))
    }

    fn secenek(&self) -> Option<Secenek> {
        let (bas, son) = self.kesit()?;
        let sec = |satir: &adw::ComboRow| satir.selected() as usize;
        let tur = self.tur();
        let video = tur == Tur::Video;
        Some(Secenek {
            tur,
            kalite: self.kaliteler.get(sec(&self.kalite)).copied().flatten(),
            video_bicimi: match sec(&self.bicim) {
                0 => VideoBicimi::Mp4,
                _ => VideoBicimi::Mkv,
            },
            ses_bicimi: SesBicimi::HEPSI[sec(&self.ses_bicimi).min(3)],
            ses_hizi: SES_HIZLARI[sec(&self.ses_hizi).min(3)],
            bas,
            son,
            altyazi: (video && sec(&self.altyazi) > 0)
                .then(|| self.bilgi.altyazilar[sec(&self.altyazi) - 1].clone()),
            sponsor_atla: self.sponsor.is_active(),
            sigdir_mb: (video && sec(&self.sigdir) > 0)
                .then(|| BOYUT_SINIRLARI[sec(&self.sigdir) - 1]),
        })
    }

    fn secili_ogeler(&self) -> Vec<Oge> {
        if self.secimler.is_empty() {
            return self.bilgi.ogeler.clone();
        }
        let ciftler = self.bilgi.ogeler.iter().zip(&self.secimler);
        ciftler
            .filter(|(_, s)| s.is_active())
            .map(|(o, _)| o.clone())
            .collect()
    }

    /// Kalite seçeneklerini, boyut tahminleriyle yazar.
    fn kaliteleri_yaz(&self) {
        let m = metin();
        let bicim = match self.bicim.selected() {
            0 => VideoBicimi::Mp4,
            _ => VideoBicimi::Mkv,
        };
        let adlar: Vec<String> = self
            .kaliteler
            .iter()
            .map(|k| {
                let ad = match (k, self.bilgi.kaliteler.first()) {
                    (Some(k), _) => format!("{k}p"),
                    (None, Some(k)) => format!("{} ({k}p)", m.en_iyi),
                    (None, None) => m.en_iyi.to_owned(),
                };
                let s = Secenek {
                    kalite: *k,
                    video_bicimi: bicim,
                    ..Default::default()
                };
                match self.bilgi.tahmini_boyut(&s) {
                    Some(b) => format!("{ad}  ≈ {}", boyut_yaz(b)),
                    None => ad,
                }
            })
            .collect();
        let adlar: Vec<&str> = adlar.iter().map(String::as_str).collect();
        let secili = self.kalite.selected();
        let onceden = self.kalite_secildi.get();
        self.kalite.set_model(Some(&gtk::StringList::new(&adlar)));
        self.kalite.set_selected(secili);
        self.kalite_secildi.set(onceden);
    }

    /// Seçimlere göre görünürlüğü ve düğmeyi yeniler.
    fn tazele(&self) {
        let m = metin();
        let video = self.tur() == Tur::Video;
        let sigdir = video && self.sigdir.selected() > 0;
        self.kalite.set_visible(video);
        self.kalite.set_sensitive(!sigdir);
        self.bicim.set_visible(video);
        self.bicim.set_sensitive(!sigdir);
        self.sigdir.set_visible(video);
        self.altyazi
            .set_visible(video && !self.bilgi.altyazilar.is_empty());
        self.ses_bicimi.set_visible(!video);
        self.ses_hizi
            .set_visible(!video && self.ses_bicimi.selected() == 0);

        let kesit = self.kesit();
        self.sponsor.set_sensitive(kesit == Some((None, None)));
        let adet = self.secili_ogeler().len();
        self.indir.set_sensitive(kesit.is_some() && adet > 0);
        if self.bilgi.tek() {
            self.indir.set_label(m.indir);
        } else {
            let yaz = if video { m.n_indir } else { m.n_indir_ses };
            self.indir.set_label(&yaz(adet));
            self.liste
                .set_title(&(m.n_secili)(adet, self.bilgi.ogeler.len()));
        }
    }
}

/// Kartı kurar. `istek` kullanıcının seçimini bildirir.
pub fn kur(bilgi: Bilgi, onceki: Secenek, istek: impl Fn(KartIstegi) + 'static) -> gtk::Box {
    let m = metin();
    let istek = Rc::new(istek);
    let tek = bilgi.tek();

    let kaliteler: Vec<Option<u32>> = if tek {
        let digerleri = bilgi.kaliteler.iter().skip(1).filter(|k| **k >= 144);
        std::iter::once(None)
            .chain(digerleri.map(|k| Some(*k)))
            .collect()
    } else {
        std::iter::once(None)
            .chain(GENEL_KALITELER.map(Some))
            .collect()
    };
    let secili = kalite_sirasi(&kaliteler, bilgi.kaliteler.first().copied(), onceki.kalite);

    // Üst bölüm: resim, başlık, kaynak.
    let (kutu, goruntu) = resim_kutusu(176, 99);
    resim::getir(bilgi.kucuk_resim.clone(), None, move |d| {
        goruntu.set_paintable(Some(&d))
    });
    let baslik = gtk::Label::builder()
        .label(&bilgi.baslik)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .lines(3)
        .ellipsize(pango::EllipsizeMode::End)
        .css_classes(["title-4"])
        .build();
    let mut kaynak: Vec<String> = Vec::new();
    kaynak.extend((!bilgi.platform.is_empty()).then(|| bilgi.platform.clone()));
    kaynak.extend(bilgi.yukleyen.clone());
    kaynak.extend(bilgi.sure.map(sure_yaz));
    let alt = gtk::Label::builder()
        .label(kaynak.join("  ·  "))
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::End)
        .css_classes(["dim-label", "numeric"])
        .build();
    let yazilar = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .hexpand(true)
        .valign(gtk::Align::Center)
        .build();
    yazilar.append(&baslik);
    yazilar.append(&alt);
    if let Some(adres) = bilgi.liste_adresi.clone() {
        let d = gtk::Button::builder()
            .label(m.tum_liste)
            .halign(gtk::Align::Start)
            .css_classes(["flat", "ince"])
            .build();
        let istek = istek.clone();
        d.connect_clicked(move |_| istek(KartIstegi::TumListe(adres.clone())));
        yazilar.append(&d);
    }
    let kapat = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .tooltip_text(m.kapat)
        .valign(gtk::Align::Start)
        .css_classes(["flat", "circular"])
        .build();
    kapat.connect_clicked({
        let istek = istek.clone();
        move |_| istek(KartIstegi::Kapat)
    });
    let ust = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    if bilgi.kucuk_resim.is_some() {
        ust.append(&kutu);
    }
    ust.append(&yazilar);
    ust.append(&kapat);

    // Video / Ses.
    let video = gtk::ToggleButton::builder()
        .label(m.video)
        .hexpand(true)
        .active(onceki.tur == Tur::Video && !bilgi.yalniz_ses)
        .build();
    let ses = gtk::ToggleButton::builder()
        .label(m.ses)
        .hexpand(true)
        .group(&video)
        .active(onceki.tur == Tur::Ses || bilgi.yalniz_ses)
        .build();
    let turler = gtk::Box::builder()
        .css_classes(["linked"])
        .visible(!bilgi.yalniz_ses)
        .homogeneous(true)
        .build();
    turler.append(&video);
    turler.append(&ses);

    let bos: Vec<&str> = vec![""; kaliteler.len()];
    let kalite = secmeli(m.kalite, &bos, secili);
    let bicim = secmeli(
        m.bicim,
        &[m.mp4_aciklama, m.mkv_aciklama],
        usize::from(onceki.video_bicimi == VideoBicimi::Mkv),
    );
    let sira = |v: Option<usize>| v.unwrap_or(0);
    let ses_bicimi = secmeli(
        m.bicim,
        &SesBicimi::HEPSI.map(SesBicimi::ad),
        sira(
            SesBicimi::HEPSI
                .iter()
                .position(|b| *b == onceki.ses_bicimi),
        ),
    );
    let hizlar = SES_HIZLARI.map(|h| format!("{h} kbps"));
    let ses_hizi = secmeli(
        m.ses_kalitesi,
        &hizlar.each_ref().map(String::as_str),
        sira(SES_HIZLARI.iter().position(|h| *h == onceki.ses_hizi)),
    );

    let bas = adw::EntryRow::builder()
        .title(m.kesit_basi)
        .visible(tek)
        .build();
    let son = adw::EntryRow::builder()
        .title(m.kesit_sonu)
        .visible(tek)
        .build();
    let mut dil_adlari = vec![m.altyazi_yok.to_owned()];
    dil_adlari.extend(bilgi.altyazilar.iter().map(|k| m.dil_adi(k)));
    let dil_adlari: Vec<&str> = dil_adlari.iter().map(String::as_str).collect();
    let altyazi = secmeli(m.altyazi, &dil_adlari, 0);
    let youtube = bilgi
        .ogeler
        .iter()
        .any(|o| crate::baglanti::bilinen_platform(&o.url) == Some("YouTube"));
    let sponsor = adw::SwitchRow::builder()
        .title(m.sponsor)
        .subtitle(m.sponsor_alt)
        .active(onceki.sponsor_atla)
        .visible(youtube)
        .build();
    let sinirlar = BOYUT_SINIRLARI.map(|b| format!("{b} MB"));
    let mut sinir_adlari = vec![m.sigdir_yok];
    sinir_adlari.extend(sinirlar.iter().map(String::as_str));
    let sigdir = secmeli(m.sigdir, &sinir_adlari, 0);
    sigdir.set_subtitle(m.sigdir_alt);

    let fazla = adw::ExpanderRow::builder().title(m.daha_fazla).build();
    for s in [&bas, &son] {
        fazla.add_row(s);
    }
    fazla.add_row(&sigdir);
    fazla.add_row(&altyazi);
    fazla.add_row(&sponsor);

    // Çoklu seçim listesi.
    let liste = adw::ExpanderRow::builder()
        .visible(!tek)
        .expanded(bilgi.ogeler.len() <= 8)
        .build();
    let mut secimler = Vec::new();
    let tumu = gtk::CheckButton::builder()
        .active(true)
        .tooltip_text(m.tumunu_sec)
        .valign(gtk::Align::Center)
        .build();
    if !tek {
        liste.add_prefix(&tumu);
        for o in &bilgi.ogeler {
            let s = gtk::CheckButton::builder()
                .active(true)
                .valign(gtk::Align::Center)
                .build();
            let satir = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&o.baslik))
                .title_lines(1)
                .activatable_widget(&s)
                .build();
            satir.add_prefix(&s);
            if let Some(sure) = o.sure {
                let e = gtk::Label::builder()
                    .label(sure_yaz(sure))
                    .css_classes(["dim-label", "numeric"])
                    .build();
                satir.add_suffix(&e);
            }
            liste.add_row(&satir);
            secimler.push(s);
        }
    }

    let satirlar = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    satirlar.append(&liste);
    for s in [&kalite, &bicim, &ses_bicimi, &ses_hizi] {
        satirlar.append(s);
    }
    satirlar.append(&fazla);

    let indir = gtk::Button::builder()
        .css_classes(["suggested-action", "pill"])
        .halign(gtk::Align::Center)
        .build();

    let kok = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(14)
        .css_classes(["card", "hazirlik"])
        .build();
    kok.append(&ust);
    kok.append(&turler);
    kok.append(&satirlar);
    kok.append(&indir);

    let kart = Rc::new(Kart {
        bilgi,
        onceki,
        kaliteler,
        kalite_secildi: Cell::new(false),
        video,
        kalite,
        bicim,
        ses_bicimi,
        ses_hizi,
        bas,
        son,
        altyazi,
        sponsor,
        sigdir,
        secimler,
        liste,
        indir,
    });
    kart.kaliteleri_yaz();
    kart.kalite.connect_selected_notify({
        let kart = Rc::downgrade(&kart);
        move |_| {
            if let Some(k) = kart.upgrade() {
                k.kalite_secildi.set(true)
            }
        }
    });
    // Düğme kartı tutar; diğer bağlar zayıftır, yoksa kart hiç silinmez.
    let zayif = Rc::downgrade(&kart);
    let tazele = move || {
        if let Some(k) = zayif.upgrade() {
            k.tazele()
        }
    };
    kart.video.connect_toggled({
        let t = tazele.clone();
        move |_| t()
    });
    for s in [&kart.ses_bicimi, &kart.sigdir] {
        let t = tazele.clone();
        s.connect_selected_notify(move |_| t());
    }
    kart.bicim.connect_selected_notify({
        let kart = Rc::downgrade(&kart);
        move |_| {
            if let Some(k) = kart.upgrade() {
                k.kaliteleri_yaz()
            }
        }
    });
    for e in [&kart.bas, &kart.son] {
        let t = tazele.clone();
        e.connect_changed(move |_| t());
    }
    for s in &kart.secimler {
        let t = tazele.clone();
        s.connect_toggled(move |_| t());
    }
    tumu.connect_toggled({
        let kart = Rc::downgrade(&kart);
        move |t| {
            for s in kart.upgrade().iter().flat_map(|k| &k.secimler) {
                s.set_active(t.is_active());
            }
        }
    });
    kart.tazele();
    let dugme = kart.indir.clone();
    dugme.connect_clicked(move |_| {
        if let Some(mut s) = kart.secenek() {
            let secildi = kart.kalite_secildi.get();
            if kart.tur() == Tur::Ses {
                s.kalite = kart.onceki.kalite;
            }
            istek(KartIstegi::Indir(kart.secili_ogeler(), s, secildi));
        }
    });
    kok
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kalite_tercihe_gore_secilir() {
        let k = [None, Some(1440), Some(1080), Some(720)];
        assert_eq!(kalite_sirasi(&k, Some(2160), Some(1080)), 2);
        assert_eq!(kalite_sirasi(&k, Some(2160), None), 0);
        assert_eq!(kalite_sirasi(&k, Some(2160), Some(360)), 3);
        assert_eq!(kalite_sirasi(&[None], Some(720), Some(1080)), 0);
        assert_eq!(kalite_sirasi(&k, None, Some(1080)), 2);
        assert_eq!(kalite_sirasi(&[None], None, Some(1080)), 0);
    }
}
