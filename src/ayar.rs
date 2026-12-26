//! Kullanıcı ayarları.

use crate::defter::{json_oku, json_yaz};
use crate::dil::Dil;
use crate::motor::ev;
use crate::secenek::Secenek;
use gtk::glib;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Oturumu kullanılabilen tarayıcılar: motorun tanıdığı ad ve görünen ad.
pub const TARAYICILAR: [(&str, &str); 6] = [
    ("firefox", "Firefox"),
    ("chrome", "Google Chrome"),
    ("chromium", "Chromium"),
    ("brave", "Brave"),
    ("edge", "Microsoft Edge"),
    ("vivaldi", "Vivaldi"),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ayar {
    /// None sistem dilidir.
    pub dil: Option<Dil>,
    pub klasor: PathBuf,
    pub esanli: u32,
    /// Saniyede en çok MB; 0 sınırsız.
    pub hiz_siniri: u32,
    pub tarayici: Option<String>,
    pub panoyu_izle: bool,
    pub bildirim: bool,
    /// Son indirmede kullanılan seçenekler.
    pub son: Secenek,
}

impl Default for Ayar {
    fn default() -> Self {
        Self {
            dil: None,
            klasor: glib::user_special_dir(glib::UserDirectory::Downloads)
                .unwrap_or_else(ev)
                .join("Heybe"),
            esanli: 2,
            hiz_siniri: 0,
            tarayici: None,
            panoyu_izle: true,
            bildirim: true,
            son: Secenek::default(),
        }
    }
}

impl Ayar {
    pub fn ac(yol: &Path) -> Self {
        let mut a: Self = json_oku(yol).unwrap_or_default();
        a.esanli = a.esanli.clamp(1, 5);
        // Listede olmayan ad motora aktarılmaz.
        a.tarayici = a
            .tarayici
            .filter(|t| TARAYICILAR.iter().any(|(ad, _)| ad == t));
        a
    }

    pub fn kaydet(&self, yol: &Path) {
        if let Err(h) = json_yaz(yol, self) {
            eprintln!("heybe: {}: {h}", yol.display());
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn eksik_ve_gecersiz_alanlar_duzelir() {
        let k = tempfile::tempdir().unwrap();
        let yol = k.path().join("ayar.json");
        std::fs::write(
            &yol,
            r#"{"esanli":99,"tarayici":"x --exec","son":{"kalite":720}}"#,
        )
        .unwrap();
        let a = Ayar::ac(&yol);
        assert_eq!(
            (a.esanli, a.tarayici.clone(), a.son.kalite),
            (5, None, Some(720))
        );
        assert!(a.panoyu_izle);
        a.kaydet(&yol);
        assert_eq!(Ayar::ac(&yol), a);
    }
}
