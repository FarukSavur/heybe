//! Ayarlar penceresi.

use crate::ayar::TARAYICILAR;
use crate::dil::{Dil, metin};
use crate::kuyruk::Kuyruk;
use crate::{indirici, motor};
use adw::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;

fn sayi_satiri(baslik: &str, en_az: f64, en_cok: f64, deger: u32) -> adw::SpinRow {
    let s = adw::SpinRow::with_range(en_az, en_cok, 1.0);
    s.set_title(baslik);
    s.set_value(f64::from(deger));
    s
}

/// Ayarları gösterir. `dil_degisti` pencereyi yeni dilde kurar.
pub fn goster(
    pencere: &adw::ApplicationWindow,
    kuyruk: &Rc<Kuyruk>,
    dil_degisti: impl Fn() + 'static,
) {
    let m = metin();
    let ayar = kuyruk.ayar.borrow().clone();
    let kutu = adw::PreferencesDialog::builder().title(m.ayarlar).build();
    let sayfa = adw::PreferencesPage::new();

    let genel = adw::PreferencesGroup::builder().title(m.genel).build();
    let klasor = adw::ActionRow::builder()
        .title(m.klasor)
        .subtitle(glib::markup_escape_text(&ayar.klasor.to_string_lossy()))
        .activatable(true)
        .build();
    klasor.add_suffix(&gtk::Image::from_icon_name("folder-open-symbolic"));
    klasor.connect_activated({
        let (pencere, kuyruk) = (pencere.clone(), kuyruk.clone());
        move |satir| {
            let (satir, kuyruk, pencere) = (satir.clone(), kuyruk.clone(), pencere.clone());
            glib::spawn_future_local(async move {
                let secici = gtk::FileDialog::builder()
                    .title(metin().klasor_sec)
                    .initial_folder(&gio::File::for_path(&kuyruk.ayar.borrow().klasor))
                    .build();
                let secilen = secici.select_folder_future(Some(&pencere)).await;
                if let Some(yol) = secilen.ok().and_then(|d| d.path()) {
                    satir.set_subtitle(&glib::markup_escape_text(&yol.to_string_lossy()));
                    kuyruk.ayar_degistir(|a| a.klasor = yol);
                }
            });
        }
    });
    genel.add(&klasor);

    let esanli = sayi_satiri(m.esanli, 1.0, 5.0, ayar.esanli);
    esanli.connect_value_notify({
        let kuyruk = kuyruk.clone();
        move |s| kuyruk.ayar_degistir(|a| a.esanli = s.value() as u32)
    });
    genel.add(&esanli);
    let hiz = sayi_satiri(m.hiz_siniri, 0.0, 1000.0, ayar.hiz_siniri);
    hiz.set_subtitle(m.hiz_siniri_alt);
    hiz.connect_value_notify({
        let kuyruk = kuyruk.clone();
        move |s| kuyruk.ayar_degistir(|a| a.hiz_siniri = s.value() as u32)
    });
    genel.add(&hiz);

    let pano = adw::SwitchRow::builder()
        .title(m.pano_izle)
        .subtitle(m.pano_izle_alt)
        .active(ayar.panoyu_izle)
        .build();
    pano.connect_active_notify({
        let kuyruk = kuyruk.clone();
        move |s| kuyruk.ayar_degistir(|a| a.panoyu_izle = s.is_active())
    });
    genel.add(&pano);
    let bildirim = adw::SwitchRow::builder()
        .title(m.bildirim)
        .active(ayar.bildirim)
        .build();
    bildirim.connect_active_notify({
        let kuyruk = kuyruk.clone();
        move |s| kuyruk.ayar_degistir(|a| a.bildirim = s.is_active())
    });
    genel.add(&bildirim);

    let dil = adw::ComboRow::builder()
        .title(m.dil)
        .model(&gtk::StringList::new(&[m.sistem_dili, "Türkçe", "English"]))
        .build();
    dil.set_selected(match ayar.dil {
        None => 0,
        Some(Dil::Turkce) => 1,
        Some(Dil::Ingilizce) => 2,
    });
    dil.connect_selected_notify({
        let (kuyruk, kutu) = (kuyruk.clone(), kutu.downgrade());
        move |s| {
            let secilen = match s.selected() {
                1 => Some(Dil::Turkce),
                2 => Some(Dil::Ingilizce),
                _ => None,
            };
            kuyruk.ayar_degistir(|a| a.dil = secilen);
            if let Some(k) = kutu.upgrade() {
                k.force_close();
            }
            dil_degisti();
        }
    });
    genel.add(&dil);
    sayfa.add(&genel);

    let giris = adw::PreferencesGroup::builder().title(m.giris).build();
    let mut adlar = vec![m.tarayici_yok];
    adlar.extend(TARAYICILAR.iter().map(|(_, ad)| *ad));
    let tarayici = adw::ComboRow::builder()
        .title(m.tarayici)
        .subtitle(m.tarayici_alt)
        .model(&gtk::StringList::new(&adlar))
        .build();
    let secili = TARAYICILAR
        .iter()
        .position(|(k, _)| Some(*k) == ayar.tarayici.as_deref());
    tarayici.set_selected(secili.map_or(0, |i| i as u32 + 1));
    tarayici.connect_selected_notify({
        let kuyruk = kuyruk.clone();
        move |s| {
            let secilen = (s.selected() as usize)
                .checked_sub(1)
                .map(|i| TARAYICILAR[i].0.to_owned());
            kuyruk.ayar_degistir(|a| a.tarayici = secilen);
        }
    });
    giris.add(&tarayici);
    sayfa.add(&giris);

    let motor_grubu = adw::PreferencesGroup::builder()
        .title(m.motor)
        .description(m.motor_alt)
        .build();
    let surum = adw::ActionRow::builder().title("yt-dlp").build();
    let guncelle = gtk::Button::builder()
        .label(m.guncelle)
        .valign(gtk::Align::Center)
        .build();
    surum.add_suffix(&guncelle);
    motor_grubu.add(&surum);
    sayfa.add(&motor_grubu);
    if let Some(yol) = motor::motor_yolu() {
        let surum = surum.clone();
        glib::spawn_future_local(async move {
            let s = gio::spawn_blocking(move || indirici::motor_surumu(&yol)).await;
            if let Ok(Some(s)) = s {
                surum.set_subtitle(&s);
            }
        });
    } else {
        surum.set_subtitle(m.motor_eksik);
        guncelle.set_sensitive(false);
    }
    guncelle.connect_clicked({
        let (kuyruk, kutu) = (kuyruk.clone(), kutu.downgrade());
        move |d| {
            let (dugme, surum, kutu) = (d.clone(), surum.clone(), kutu.clone());
            let bildir = move |ileti: &str| {
                if let Some(k) = kutu.upgrade() {
                    k.add_toast(adw::Toast::new(ileti));
                }
            };
            let mesgul = bildir.clone();
            let eski = surum.subtitle().unwrap_or_default();
            d.set_sensitive(false);
            d.set_label(metin().guncelleniyor);
            let geri = dugme.clone();
            let basladi = kuyruk.motoru_guncelle(move |sonuc| {
                let m = metin();
                dugme.set_sensitive(true);
                dugme.set_label(m.guncelle);
                match sonuc {
                    Ok(s) if s == eski.as_str() => bildir(m.motor_guncel),
                    Ok(s) => {
                        surum.set_subtitle(&s);
                        bildir(&(m.motor_yeni)(s));
                    }
                    Err(h) => {
                        eprintln!("heybe: yt-dlp -U: {}", h.ayrinti);
                        bildir(m.motor_guncellenemedi);
                    }
                }
            });
            if basladi.is_none() {
                geri.set_sensitive(true);
                geri.set_label(metin().guncelle);
                mesgul(metin().motor_mesgul);
            }
        }
    });

    kutu.add(&sayfa);
    kutu.present(Some(pencere));
}
