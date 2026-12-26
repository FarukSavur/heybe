//! İndirme kayıtları: kuyruk, geçmiş ve diske yazılması.

use crate::hata::Hata;
use crate::secenek::Secenek;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Durum {
    Bekliyor,
    Calisiyor,
    Durdu,
    Bitti { dosya: PathBuf, boyut: u64 },
    Hatali(Hata),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Is {
    pub id: u64,
    pub url: String,
    pub sira: Option<u32>,
    pub baslik: String,
    pub platform: String,
    pub sure: Option<f64>,
    pub kucuk_resim: Option<String>,
    pub secenek: Secenek,
    /// İnen videonun gerçek çözünürlüğü; istenenden düşük olabilir.
    pub gercek_kalite: Option<u32>,
    /// Dosyanın konacağı klasör.
    pub klasor: PathBuf,
    pub durum: Durum,
}

impl Is {
    /// İnerken kullanılan, hedefle aynı diskteki gizli klasör.
    pub fn gecici_klasor(&self) -> PathBuf {
        self.klasor.join(".heybe").join(self.id.to_string())
    }

    pub fn etkin(&self) -> bool {
        matches!(self.durum, Durum::Bekliyor | Durum::Calisiyor)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Defter {
    son_id: u64,
    /// En yeni başta.
    pub isler: Vec<Is>,
}

const EN_COK_BITEN: usize = 300;

impl Defter {
    /// Kayıtlı defteri açar. Yarım kalan işler durmuş görünür.
    pub fn ac(yol: &Path) -> Self {
        let mut d: Self = json_oku(yol).unwrap_or_else(|| Self {
            // Defter kaybolduysa eski numaralar yeniden kullanılmaz; yoksa yeni iş
            // eskisinin yarım dosyalarını ve küçük resmini üstlenir.
            son_id: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |s| s.as_secs()),
            isler: Vec::new(),
        });
        for is in &mut d.isler {
            if is.etkin() {
                is.durum = Durum::Durdu;
            }
        }
        d
    }

    pub fn kaydet(&self, yol: &Path) -> io::Result<()> {
        json_yaz(yol, self)
    }

    pub fn yeni_id(&mut self) -> u64 {
        self.son_id += 1;
        self.son_id
    }

    pub fn ekle(&mut self, is: Is) {
        self.isler.insert(0, is);
        let mut biten = 0;
        self.isler.retain(|i| {
            let bitti = matches!(i.durum, Durum::Bitti { .. });
            biten += usize::from(bitti);
            !bitti || biten <= EN_COK_BITEN
        });
    }

    pub fn bul(&self, id: u64) -> Option<&Is> {
        self.isler.iter().find(|i| i.id == id)
    }

    pub fn bul_mut(&mut self, id: u64) -> Option<&mut Is> {
        self.isler.iter_mut().find(|i| i.id == id)
    }

    /// Boş yer varsa sırası gelen işler: önce eklenen önce başlar.
    pub fn siradakiler(&self, esanli: usize) -> Vec<u64> {
        let calisan = self
            .isler
            .iter()
            .filter(|i| i.durum == Durum::Calisiyor)
            .count();
        let mut idler: Vec<u64> = self
            .isler
            .iter()
            .filter(|i| i.durum == Durum::Bekliyor)
            .map(|i| i.id)
            .collect();
        idler.sort_unstable();
        idler.truncate(esanli.saturating_sub(calisan));
        idler
    }
}

/// Okunamayan dosyayı yok saymak yerine kenara koyar; üstüne yazılıp kaybolmaz.
pub fn json_oku<T: DeserializeOwned>(yol: &Path) -> Option<T> {
    let ham = std::fs::read(yol).ok()?;
    match serde_json::from_slice(&ham) {
        Ok(v) => Some(v),
        Err(h) => {
            eprintln!("heybe: {}: {h}", yol.display());
            let _ = std::fs::rename(yol, yol.with_extension("bozuk.json"));
            None
        }
    }
}

/// Yarım dosya kalmasın diye önce yanına yazar.
pub fn json_yaz(yol: &Path, deger: &impl Serialize) -> io::Result<()> {
    if let Some(k) = yol.parent() {
        std::fs::create_dir_all(k)?;
    }
    let gecici = yol.with_extension("yeni");
    std::fs::write(&gecici, serde_json::to_vec_pretty(deger)?)?;
    std::fs::rename(gecici, yol)
}

#[cfg(test)]
pub mod testler {
    use super::*;

    pub fn ornek(id: u64, durum: Durum) -> Is {
        Is {
            id,
            url: "https://youtu.be/a".into(),
            sira: None,
            baslik: "A".into(),
            platform: "YouTube".into(),
            sure: None,
            kucuk_resim: None,
            secenek: Secenek::default(),
            gercek_kalite: None,
            klasor: "/yok".into(),
            durum,
        }
    }

    #[test]
    fn sira_ve_esanli_sinir() {
        let mut d = Defter::default();
        for _ in 0..4 {
            let id = d.yeni_id();
            d.ekle(ornek(id, Durum::Bekliyor));
        }
        assert_eq!(d.siradakiler(2), [1, 2]);
        d.bul_mut(1).unwrap().durum = Durum::Calisiyor;
        assert_eq!(d.siradakiler(2), [2]);
        assert!(d.siradakiler(1).is_empty());
    }

    #[test]
    fn yarim_isler_durmus_acilir() {
        let k = tempfile::tempdir().unwrap();
        let yol = k.path().join("alt/defter.json");
        let mut d = Defter::default();
        let bitti = Durum::Bitti {
            dosya: "/a".into(),
            boyut: 1,
        };
        for durum in [Durum::Calisiyor, Durum::Bekliyor, bitti.clone()] {
            let id = d.yeni_id();
            d.ekle(ornek(id, durum));
        }
        d.kaydet(&yol).unwrap();
        let mut d = Defter::ac(&yol);
        let durumlar: Vec<_> = d.isler.iter().map(|i| i.durum.clone()).collect();
        assert_eq!(durumlar, [bitti, Durum::Durdu, Durum::Durdu]);
        assert_eq!(d.yeni_id(), 4);
    }

    #[test]
    fn bozuk_dosya_saklanir() {
        let k = tempfile::tempdir().unwrap();
        let yol = k.path().join("d.json");
        std::fs::write(&yol, "{bozuk").unwrap();
        assert!(Defter::ac(&yol).isler.is_empty());
        assert!(k.path().join("d.bozuk.json").exists());
        assert!(Defter::ac(&yol).yeni_id() > 1_700_000_000);
    }

    #[test]
    fn gecmis_sinirli_ama_kuyruk_degil() {
        let mut d = Defter::default();
        for _ in 0..EN_COK_BITEN + 5 {
            let id = d.yeni_id();
            let bitti = Durum::Bitti {
                dosya: "/a".into(),
                boyut: 1,
            };
            d.ekle(ornek(id, bitti));
            let id = d.yeni_id();
            d.ekle(ornek(id, Durum::Durdu));
        }
        assert_eq!(d.isler.len(), EN_COK_BITEN * 2 + 5);
    }
}
