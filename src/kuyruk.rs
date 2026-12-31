//! Uygulamanın durumu: ayarlar, kayıtlar ve süren indirmeler.

use crate::ayar::Ayar;
use crate::bilgi::{Bilgi, Oge};
use crate::defter::{Defter, Durum, Is};
use crate::hata::{Hata, HataTuru};
use crate::ilerleme::Ilerleme;
use crate::indirici::{self, Haber, Ortam};
use crate::secenek::Secenek;
use crate::surec::Iptal;
use crate::{baglanti, motor, resim};
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Olay {
    Eklendi(u64),
    Degisti(u64),
    Ilerledi(u64),
    Silindi(u64),
    /// İş kendiliğinden bitti veya hata verdi.
    Sonuclandi(u64),
}

enum IsHaberi {
    Ara(Haber),
    Son(Result<Option<(PathBuf, u64)>, Hata>),
}

type Dinleyici = Rc<dyn Fn(Olay)>;

pub struct Kuyruk {
    pub ayar: RefCell<Ayar>,
    pub defter: RefCell<Defter>,
    ilerleme: RefCell<HashMap<u64, Ilerleme>>,
    /// Süreci henüz kapanmamış işler. Durdurulan iş süreci bitene dek burada kalır.
    calisan: RefCell<HashMap<u64, Iptal>>,
    dinleyici: RefCell<Option<Dinleyici>>,
    guncelleniyor: Cell<bool>,
    ayar_yolu: PathBuf,
    defter_yolu: PathBuf,
}

impl Kuyruk {
    pub fn yeni() -> Rc<Self> {
        let ayar_yolu = glib::user_config_dir().join("heybe").join("ayar.json");
        let defter_yolu = motor::veri_klasoru().join("defter.json");
        Rc::new(Self {
            ayar: RefCell::new(Ayar::ac(&ayar_yolu)),
            defter: RefCell::new(Defter::ac(&defter_yolu)),
            ilerleme: RefCell::default(),
            calisan: RefCell::default(),
            dinleyici: RefCell::default(),
            guncelleniyor: Cell::new(false),
            ayar_yolu,
            defter_yolu,
        })
    }

    pub fn dinle(&self, d: impl Fn(Olay) + 'static) {
        self.dinleyici.replace(Some(Rc::new(d)));
    }

    fn duyur(&self, olay: Olay) {
        let d = self.dinleyici.borrow().clone();
        if let Some(d) = d {
            d(olay);
        }
    }

    pub fn ayar_degistir(self: &Rc<Self>, f: impl FnOnce(&mut Ayar)) {
        f(&mut self.ayar.borrow_mut());
        self.ayar.borrow().kaydet(&self.ayar_yolu);
        self.ilerlet();
    }

    fn kaydet(&self) {
        if let Err(h) = self.defter.borrow().kaydet(&self.defter_yolu) {
            eprintln!("heybe: {}: {h}", self.defter_yolu.display());
        }
    }

    pub fn is(&self, id: u64) -> Option<Is> {
        self.defter.borrow().bul(id).cloned()
    }

    pub fn ilerlemesi(&self, id: u64) -> Option<Ilerleme> {
        self.ilerleme.borrow().get(&id).cloned()
    }

    pub fn etkin_sayisi(&self) -> usize {
        self.defter
            .borrow()
            .isler
            .iter()
            .filter(|i| i.etkin())
            .count()
    }

    pub fn ortam(&self) -> Result<Ortam, Hata> {
        let ayar = self.ayar.borrow();
        Ok(Ortam {
            motor: motor::motor_yolu().ok_or_else(|| Hata::yeni(HataTuru::MotorYok, ""))?,
            tarayici: ayar.tarayici.clone(),
            hiz_siniri: ayar.hiz_siniri,
        })
    }

    pub fn ekle(self: &Rc<Self>, ogeler: Vec<Oge>, secenek: &Secenek) {
        let klasor = self.ayar.borrow().klasor.clone();
        for o in ogeler {
            let id = self.defter.borrow_mut().yeni_id();
            self.defter.borrow_mut().ekle(Is {
                id,
                platform: baglanti::platform(&o.url),
                url: o.url,
                sira: o.sira,
                baslik: o.baslik,
                sure: o.sure,
                kucuk_resim: o.kucuk_resim,
                secenek: secenek.clone(),
                gercek_kalite: None,
                klasor: klasor.clone(),
                durum: Durum::Bekliyor,
            });
            self.duyur(Olay::Eklendi(id));
        }
        self.kaydet();
        self.ilerlet();
    }

    fn durum_yaz(&self, id: u64, durum: Durum) -> bool {
        let oldu = match self.defter.borrow_mut().bul_mut(id) {
            Some(is) => {
                is.durum = durum;
                true
            }
            None => false,
        };
        if oldu {
            self.kaydet();
        }
        oldu
    }

    pub fn durdur(self: &Rc<Self>, id: u64) {
        if !self.is(id).is_some_and(|i| i.etkin()) {
            return;
        }
        if let Some(iptal) = self.calisan.borrow().get(&id) {
            iptal.et();
        }
        self.durum_yaz(id, Durum::Durdu);
        self.duyur(Olay::Degisti(id));
        self.ilerlet();
    }

    /// Durmuş veya hatalı işi yeniden sıraya koyar.
    pub fn surdur(self: &Rc<Self>, id: u64) {
        if self.durum_yaz(id, Durum::Bekliyor) {
            self.duyur(Olay::Degisti(id));
            self.ilerlet();
        }
    }

    /// Kaydı ve yarım dosyalarını siler. İnmiş dosyaya dokunmaz.
    pub fn sil(self: &Rc<Self>, id: u64) {
        let Some(is) = self.is(id) else { return };
        self.defter.borrow_mut().isler.retain(|i| i.id != id);
        let suruyor = match self.calisan.borrow().get(&id) {
            Some(iptal) => {
                iptal.et();
                true
            }
            None => false,
        };
        // Süreç hâlâ yazıyorsa temizlik, o kapandıktan sonra yapılır.
        if !suruyor && !matches!(is.durum, Durum::Bitti { .. }) {
            indirici::temizle(&is);
        }
        let _ = std::fs::remove_file(resim::onbellek_yolu(id));
        self.kaydet();
        self.duyur(Olay::Silindi(id));
        self.ilerlet();
    }

    pub fn bitenleri_temizle(self: &Rc<Self>) {
        let bitenler: Vec<u64> = self
            .defter
            .borrow()
            .isler
            .iter()
            .filter(|i| matches!(i.durum, Durum::Bitti { .. }))
            .map(|i| i.id)
            .collect();
        self.defter
            .borrow_mut()
            .isler
            .retain(|i| !bitenler.contains(&i.id));
        self.kaydet();
        for id in bitenler {
            let _ = std::fs::remove_file(resim::onbellek_yolu(id));
            self.duyur(Olay::Silindi(id));
        }
    }

    pub fn hepsini_durdur(&self) {
        for iptal in self.calisan.borrow().values() {
            iptal.et();
        }
    }

    /// Yer varsa sıradaki işleri başlatır.
    fn ilerlet(self: &Rc<Self>) {
        if self.guncelleniyor.get() {
            return;
        }
        let esanli = self.ayar.borrow().esanli as usize;
        let idler = self.defter.borrow().siradakiler(esanli);
        for id in idler {
            // Önceki süreci kapanmamışsa bekler; kapanınca buraya yine gelinir.
            if !self.calisan.borrow().contains_key(&id) {
                self.baslat(id);
            }
        }
    }

    fn baslat(self: &Rc<Self>, id: u64) {
        let Some(is) = self.is(id) else { return };
        let ortam = match self.ortam() {
            Ok(o) => o,
            Err(h) => {
                self.durum_yaz(id, Durum::Hatali(h));
                self.duyur(Olay::Sonuclandi(id));
                return;
            }
        };
        let iptal = Iptal::default();
        self.calisan.borrow_mut().insert(id, iptal.clone());
        self.ilerleme.borrow_mut().remove(&id);
        self.durum_yaz(id, Durum::Calisiyor);
        self.duyur(Olay::Degisti(id));

        let (gonder, al) = async_channel::unbounded();
        let arka_is = is.clone();
        std::thread::spawn(move || {
            let sonuc = indirici::indir(&arka_is, &ortam, &iptal, |h| {
                let _ = gonder.send_blocking(IsHaberi::Ara(h));
            });
            if let Ok(Some((dosya, _))) = &sonuc {
                resim::dosyadan_sakla(arka_is.id, dosya);
            }
            let _ = gonder.send_blocking(IsHaberi::Son(sonuc));
        });

        let ben = self.clone();
        glib::spawn_future_local(async move {
            while let Ok(haber) = al.recv().await {
                match haber {
                    IsHaberi::Ara(h) => ben.ara_haber(id, h),
                    IsHaberi::Son(s) => ben.bitti(&is, s),
                }
            }
        });
    }

    fn ara_haber(&self, id: u64, haber: Haber) {
        let calisiyor = self.is(id).is_some_and(|i| i.durum == Durum::Calisiyor);
        if !calisiyor {
            return;
        }
        match haber {
            Haber::Ilerleme(i) => {
                self.ilerleme.borrow_mut().insert(id, i);
                self.duyur(Olay::Ilerledi(id));
            }
            Haber::YenidenDeneniyor => {
                self.ilerleme.borrow_mut().remove(&id);
                self.duyur(Olay::Degisti(id));
            }
            Haber::Kaynak(baslik, kalite) => {
                if let Some(is) = self.defter.borrow_mut().bul_mut(id) {
                    is.baslik = baslik;
                    is.gercek_kalite = kalite;
                }
                self.duyur(Olay::Degisti(id));
            }
        }
    }

    fn bitti(self: &Rc<Self>, is: &Is, sonuc: Result<Option<(PathBuf, u64)>, Hata>) {
        let id = is.id;
        self.calisan.borrow_mut().remove(&id);
        self.ilerleme.borrow_mut().remove(&id);
        let durum = match sonuc {
            Ok(Some((dosya, boyut))) => Some(Durum::Bitti { dosya, boyut }),
            Ok(None) => None,
            Err(h) => Some(Durum::Hatali(h)),
        };
        if self.is(id).is_none() {
            // İnerken silinmiş.
            indirici::temizle(is);
            let _ = std::fs::remove_file(resim::onbellek_yolu(id));
        } else if let Some(durum) = durum {
            self.durum_yaz(id, durum);
            self.duyur(Olay::Sonuclandi(id));
        }
        self.ilerlet();
    }

    /// Bağlantının bilgisini arka planda getirir. İptal edilirse `geldi` çağrılmaz.
    pub fn bilgi_getir(
        &self,
        url: String,
        geldi: impl FnOnce(Result<Bilgi, Hata>) + 'static,
    ) -> Iptal {
        let iptal = Iptal::default();
        let ortam = self.ortam();
        let (gonder, al) = async_channel::bounded(1);
        let kopya = iptal.clone();
        std::thread::spawn(move || {
            let sonuc = ortam.and_then(|o| indirici::bilgi_getir(&url, &o, &kopya));
            let _ = gonder.send_blocking(sonuc);
        });
        let kopya = iptal.clone();
        glib::spawn_future_local(async move {
            if let Ok(Some(sonuc)) = al.recv().await.map(Result::transpose)
                && !kopya.edildi()
            {
                geldi(sonuc);
            }
        });
        iptal
    }

    /// Motoru günceller. İndirme sürerken veya güncelleme varken None döner.
    pub fn motoru_guncelle(
        self: &Rc<Self>,
        bitti: impl FnOnce(Result<String, Hata>) + 'static,
    ) -> Option<()> {
        if self.guncelleniyor.get() || !self.calisan.borrow().is_empty() {
            return None;
        }
        self.guncelleniyor.set(true);
        let ortam = self.ortam();
        let ben = self.clone();
        glib::spawn_future_local(async move {
            let sonuc = gtk::gio::spawn_blocking(move || {
                ortam.and_then(|o| indirici::motoru_guncelle(&o.motor))
            })
            .await
            .unwrap_or_else(|_| Err(Hata::yeni(HataTuru::Diger, "")));
            ben.guncelleniyor.set(false);
            bitti(sonuc);
            ben.ilerlet();
        });
        Some(())
    }
}
