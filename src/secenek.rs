//! İndirme seçenekleri ve motor argümanlarına çevrilmesi.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tur {
    Video,
    Ses,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoBicimi {
    /// Çoğu cihazda açılan H.264 ve AAC öncelikli.
    Mp4,
    /// Kodlayıcı ayırmadan en iyi görüntü.
    Mkv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SesBicimi {
    Mp3,
    M4a,
    Opus,
    Wav,
}

impl SesBicimi {
    pub const HEPSI: [Self; 4] = [Self::Mp3, Self::M4a, Self::Opus, Self::Wav];

    pub fn ad(self) -> &'static str {
        match self {
            Self::Mp3 => "MP3",
            Self::M4a => "M4A",
            Self::Opus => "Opus",
            Self::Wav => "WAV",
        }
    }
}

/// Seçilebilen ses bit hızları (kbps). Yalnızca MP3 için anlamlıdır.
pub const SES_HIZLARI: [u32; 4] = [320, 256, 192, 128];
/// Paylaşım için seçilebilen boyut sınırları (MB).
pub const BOYUT_SINIRLARI: [u32; 5] = [10, 16, 25, 50, 100];
/// Kalite bilinmiyorken (liste, çoklu bağlantı) sunulan çözünürlükler.
pub const GENEL_KALITELER: [u32; 6] = [2160, 1440, 1080, 720, 480, 360];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Secenek {
    pub tur: Tur,
    /// Kısa kenarın üst sınırı; None en iyisi demektir.
    pub kalite: Option<u32>,
    pub video_bicimi: VideoBicimi,
    pub ses_bicimi: SesBicimi,
    pub ses_hizi: u32,
    /// Saniye cinsinden kesit başı ve sonu.
    pub bas: Option<f64>,
    pub son: Option<f64>,
    pub altyazi: Option<String>,
    pub sponsor_atla: bool,
    pub sigdir_mb: Option<u32>,
}

impl Default for Secenek {
    fn default() -> Self {
        Self {
            tur: Tur::Video,
            kalite: Some(1080),
            video_bicimi: VideoBicimi::Mp4,
            ses_bicimi: SesBicimi::Mp3,
            ses_hizi: 320,
            bas: None,
            son: None,
            altyazi: None,
            sponsor_atla: false,
            sigdir_mb: None,
        }
    }
}

impl Secenek {
    pub fn kesit_var(&self) -> bool {
        self.bas.is_some() || self.son.is_some()
    }

    /// Satırda gösterilen kısa özet: "MP4 · 1080p". Biliniyorsa gerçek kaliteyi yazar.
    pub fn ozet(&self, en_iyi: &str, gercek: Option<u32>) -> String {
        match self.tur {
            Tur::Video => {
                let bicim = match self.video_bicimi {
                    VideoBicimi::Mp4 => "MP4",
                    VideoBicimi::Mkv => "MKV",
                };
                let kalite = gercek
                    .or(self.kalite)
                    .map_or_else(|| en_iyi.to_owned(), |k| format!("{k}p"));
                match self.sigdir_mb {
                    Some(mb) => format!("MP4 · ≤ {mb} MB"),
                    None => format!("{bicim} · {kalite}"),
                }
            }
            Tur::Ses if self.ses_bicimi == SesBicimi::Mp3 => {
                format!("MP3 · {} kbps", self.ses_hizi)
            }
            Tur::Ses => self.ses_bicimi.ad().to_owned(),
        }
    }

    /// Yalnızca bu seçeneklerden doğan motor argümanları.
    pub fn argumanlar(&self, youtube: bool) -> Vec<String> {
        let mut a: Vec<String> = vec!["--embed-metadata".into()];
        let mut ekle = |parcalar: &[&str]| a.extend(parcalar.iter().map(|p| p.to_string()));

        match self.tur {
            Tur::Video => {
                // Küçültülecek videonun 1080p'den fazlasını indirmek boşunadır.
                let kalite = match (self.kalite, self.sigdir_mb) {
                    (k, Some(_)) => Some(k.unwrap_or(1080).min(1080)),
                    (k, None) => k,
                };
                let mut sira = vec!["lang".to_owned()];
                sira.push(kalite.map_or("res".into(), |k| format!("res:{k}")));
                sira.push("fps".into());
                let mp4 = self.video_bicimi == VideoBicimi::Mp4 || self.sigdir_mb.is_some();
                if mp4 {
                    sira.push("vcodec:h264".into());
                    sira.push("acodec:aac".into());
                }
                let kap = if mp4 { "mp4" } else { "mkv" };
                ekle(&["-f", "bv*+ba/b", "-S", &sira.join(",")]);
                ekle(&["--merge-output-format", kap, "--remux-video", kap]);
                if let Some(dil) = &self.altyazi {
                    ekle(&["--write-subs", "--write-auto-subs", "--sub-langs", dil]);
                    ekle(&["--embed-subs"]);
                }
            }
            Tur::Ses => {
                let sira = match self.ses_bicimi {
                    SesBicimi::M4a => "lang,acodec:aac",
                    _ => "lang",
                };
                ekle(&["-f", "ba/b", "-S", sira, "-x", "--audio-format"]);
                match self.ses_bicimi {
                    SesBicimi::Mp3 => {
                        ekle(&["mp3", "--audio-quality", &format!("{}K", self.ses_hizi)])
                    }
                    SesBicimi::M4a => ekle(&["m4a"]),
                    SesBicimi::Opus => ekle(&["opus"]),
                    SesBicimi::Wav => ekle(&["wav"]),
                }
                if self.ses_bicimi != SesBicimi::Wav {
                    ekle(&["--embed-thumbnail"]);
                }
            }
        }

        if self.kesit_var() {
            let bas = self.bas.unwrap_or(0.0);
            let son = self.son.map_or("inf".to_owned(), |s| s.to_string());
            ekle(&["--download-sections", &format!("*{bas}-{son}")]);
            ekle(&["--force-keyframes-at-cuts"]);
        } else if self.sponsor_atla && youtube {
            ekle(&["--sponsorblock-remove", "sponsor,selfpromo,interaction"]);
        }
        a
    }
}

/// "83", "1:23", "1:02:03.5" biçimindeki süreyi saniyeye çevirir.
pub fn sure_coz(metin: &str) -> Option<f64> {
    let parcalar: Vec<&str> = metin.trim().split(':').collect();
    if parcalar.len() > 3 {
        return None;
    }
    let son = parcalar.len() - 1;
    let mut toplam = 0.0;
    for (i, p) in parcalar.iter().enumerate() {
        let p = p.replace(',', ".");
        let izinli = |c: char| c.is_ascii_digit() || (i == son && c == '.');
        if p.is_empty() || !p.chars().all(izinli) {
            return None;
        }
        let deger: f64 = p.parse().ok()?;
        if i > 0 && deger >= 60.0 {
            return None;
        }
        toplam = toplam * 60.0 + deger;
    }
    Some(toplam)
}

/// Saniyeyi "1:23" veya "1:02:03" yazar.
pub fn sure_yaz(saniye: f64) -> String {
    let s = saniye.max(0.0).round() as u64;
    let (sa, dk, sn) = (s / 3600, s / 60 % 60, s % 60);
    if sa > 0 {
        format!("{sa}:{dk:02}:{sn:02}")
    } else {
        format!("{dk}:{sn:02}")
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn birlesik(s: &Secenek, yt: bool) -> String {
        s.argumanlar(yt).join(" ")
    }

    #[test]
    fn video_argumanlari() {
        let a = birlesik(&Secenek::default(), true);
        assert!(a.contains("-S lang,res:1080,fps,vcodec:h264,acodec:aac"));
        assert!(a.contains("--remux-video mp4"));
        let mkv = Secenek {
            kalite: None,
            video_bicimi: VideoBicimi::Mkv,
            ..Default::default()
        };
        let a = birlesik(&mkv, true);
        assert!(a.contains("-S lang,res,fps --merge-output-format mkv"));
    }

    #[test]
    fn sigdirma_kaliteyi_sinirlar_ve_mp4_yapar() {
        let s = Secenek {
            kalite: None,
            video_bicimi: VideoBicimi::Mkv,
            sigdir_mb: Some(16),
            ..Default::default()
        };
        let a = birlesik(&s, false);
        assert!(a.contains("res:1080") && a.contains("--remux-video mp4"));
        assert_eq!(s.ozet("En iyi", Some(1080)), "MP4 · ≤ 16 MB");
    }

    #[test]
    fn ses_argumanlari() {
        let mut s = Secenek {
            tur: Tur::Ses,
            ses_hizi: 192,
            sigdir_mb: Some(10),
            ..Default::default()
        };
        assert!(birlesik(&s, true).contains("--audio-format mp3 --audio-quality 192K"));
        assert_eq!(s.ozet("", None), "MP3 · 192 kbps");
        s.ses_bicimi = SesBicimi::Wav;
        assert!(!birlesik(&s, true).contains("--embed-thumbnail"));
    }

    #[test]
    fn kesit_ve_sponsor() {
        let mut s = Secenek {
            sponsor_atla: true,
            ..Default::default()
        };
        assert!(birlesik(&s, true).contains("--sponsorblock-remove"));
        assert!(!birlesik(&s, false).contains("--sponsorblock-remove"));
        s.bas = Some(12.5);
        let a = birlesik(&s, true);
        assert!(a.contains("--download-sections *12.5-inf") && !a.contains("sponsorblock"));
    }

    #[test]
    fn sure_cozme_ve_yazma() {
        assert_eq!(sure_coz("83"), Some(83.0));
        assert_eq!(sure_coz(" 1:23 "), Some(83.0));
        assert_eq!(sure_coz("1:02:03,5"), Some(3723.5));
        for yanlis in ["", ":", "1:60", "a", "-5", "1:2:3:4", "1.5:00", "1e3", "."] {
            assert_eq!(sure_coz(yanlis), None, "{yanlis}");
        }
        assert_eq!(sure_yaz(83.4), "1:23");
        assert_eq!(sure_yaz(3723.0), "1:02:03");
    }
}
