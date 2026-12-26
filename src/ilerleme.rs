//! Motorun ilerleme satırlarını çözer ve tek yüzdeye toplar.

use std::path::PathBuf;

/// Motora verilen, bu modülün anladığı çıktı şablonları.
pub const SABLONLAR: [&str; 13] = [
    "--newline",
    "--progress",
    "--no-quiet",
    "--progress-delta",
    "0.25",
    "--progress-template",
    "download:@I|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s",
    "--progress-template",
    "postprocess:@P|%(progress.status)s|%(progress.postprocessor)s",
    "--print",
    "before_dl:@B|%(title)j|%(width)s|%(height)s|%(requested_formats.:.filesize_approx)j",
    "--print",
    "after_move:@D|%(filepath)s",
];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ilerleme {
    /// 0–1; bilinmiyorsa None.
    pub oran: Option<f64>,
    /// Saniyedeki bayt.
    pub hiz: Option<f64>,
    pub kalan_sn: Option<f64>,
    /// İndirme bitti, dosya birleştiriliyor veya dönüştürülüyor.
    pub isleniyor: bool,
}

#[derive(Default)]
pub struct Toplayici {
    boyutlar: Vec<f64>,
    biten: usize,
    pub son: Ilerleme,
    pub dosya: Option<PathBuf>,
    pub baslik: Option<String>,
    /// İnen görüntünün kısa kenarı.
    pub kalite: Option<u32>,
}

impl Toplayici {
    /// Satırı işler; gösterilecek bir şey değiştiyse true döner.
    pub fn satir(&mut self, satir: &str) -> bool {
        if let Some(k) = satir.strip_prefix("@I|") {
            return self.indirme(k);
        }
        if let Some(k) = satir.strip_prefix("@P|") {
            if k == "started|MoveFiles" || !k.starts_with("started|") {
                return false;
            }
            self.son = Ilerleme {
                isleniyor: true,
                ..Default::default()
            };
            return true;
        }
        if let Some(k) = satir.strip_prefix("@B|") {
            // Başlıkta da | olabilir; boyut dizisi sondadır.
            let p: Vec<&str> = k.rsplitn(4, '|').collect();
            if let [boyutlar, yukseklik, genislik, baslik] = p[..] {
                let sayi = |s: &str| s.parse::<u32>().ok();
                self.kalite = sayi(genislik).zip(sayi(yukseklik)).map(|(g, y)| g.min(y));
                self.baslik = serde_json::from_str(baslik).ok();
                let ham: Vec<Option<f64>> = serde_json::from_str(boyutlar).unwrap_or_default();
                // Birinin boyutu bilinmiyorsa hepsi eşit ağırlık alır.
                let tam: Option<Vec<f64>> = ham.iter().copied().collect();
                self.boyutlar = tam.unwrap_or_else(|| vec![1.0; ham.len()]);
            }
            return self.baslik.is_some();
        }
        if let Some(k) = satir.strip_prefix("@D|") {
            self.dosya = Some(PathBuf::from(k));
        }
        false
    }

    fn indirme(&mut self, kalan: &str) -> bool {
        let p: Vec<&str> = kalan.split('|').collect();
        let [durum, inen, toplam, tahmin, hiz, eta] = p[..] else {
            return false;
        };
        let sayi = |s: &str| s.parse::<f64>().ok().filter(|x| x.is_finite());
        let parca = match durum {
            "finished" => Some(1.0),
            _ => sayi(toplam)
                .or_else(|| sayi(tahmin))
                .filter(|t| *t > 0.0)
                .and_then(|t| Some((sayi(inen)? / t).clamp(0.0, 1.0))),
        };
        let oran = parca.map(|x| self.genel(x));
        if durum == "finished" {
            self.biten += 1;
        }
        // Tahminler oynar; çubuk geri gitmez.
        let onceki = self.son.oran.unwrap_or(0.0);
        self.son = Ilerleme {
            oran: oran.map(|o| o.max(onceki)),
            hiz: sayi(hiz),
            kalan_sn: sayi(eta),
            isleniyor: false,
        };
        true
    }

    fn genel(&self, parca: f64) -> f64 {
        let toplam: f64 = self.boyutlar.iter().sum();
        match self.boyutlar.get(self.biten) {
            Some(b) if toplam > 0.0 => {
                let onceki: f64 = self.boyutlar[..self.biten].iter().sum();
                (onceki + parca * b) / toplam
            }
            _ => parca,
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn iki_akis_agirlikla_toplanir() {
        let mut t = Toplayici::default();
        assert!(t.satir(r#"@B|"A | B"|720|1280|[300, 100]"#));
        assert_eq!(t.kalite, Some(720));
        assert_eq!(t.baslik.as_deref(), Some("A | B"));
        assert!(t.satir("@I|downloading|150|300|NA|2048.5|3"));
        assert_eq!(t.son.oran, Some(0.375));
        assert_eq!((t.son.hiz, t.son.kalan_sn), (Some(2048.5), Some(3.0)));
        t.satir("@I|finished|300|300|NA|NA|NA");
        t.satir("@I|downloading|50|NA|100|NA|NA");
        assert_eq!(t.son.oran, Some(0.875));
        assert!(t.satir("@P|started|Merger"));
        assert!(t.son.isleniyor && t.son.oran.is_none());
        t.satir("@D|/a/b|c.mp4");
        assert_eq!(t.dosya, Some(PathBuf::from("/a/b|c.mp4")));
    }

    #[test]
    fn tek_akis_ve_bilinmeyen_boyut() {
        let mut t = Toplayici::default();
        t.satir(r#"@B|"A"|NA|NA|NA"#);
        t.satir("@I|downloading|50|100|NA|NA|NA");
        assert_eq!(t.son.oran, Some(0.5));
        t.satir("@I|downloading|50|NA|200|NA|NA");
        assert_eq!(t.son.oran, Some(0.5), "geri gitmez");
        t.satir("@I|downloading|50|NA|NA|NA|NA");
        assert_eq!(t.son.oran, None);
        assert!(!t.satir("[youtube] a: Downloading webpage"));
        assert!(!t.satir("@I|bozuk"));
    }
}
