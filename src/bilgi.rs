//! Motorun verdiği JSON'dan video, liste ve kalite bilgisi.

use crate::baglanti;
use crate::hata::{Hata, HataTuru};
use crate::secenek::{Secenek, VideoBicimi};
use serde_json::Value;
use std::collections::BTreeSet;

/// İndirilebilecek tek bir video.
#[derive(Debug, Clone, PartialEq)]
pub struct Oge {
    pub url: String,
    /// Aynı adreste birden çok video varsa (Instagram albümü) sırası.
    pub sira: Option<u32>,
    pub baslik: String,
    pub sure: Option<f64>,
    pub kucuk_resim: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Bicim {
    kisa_kenar: u32,
    h264: bool,
    sesli: bool,
    boyut: Option<f64>,
    bit_hizi: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bilgi {
    pub baslik: String,
    pub yukleyen: Option<String>,
    pub platform: String,
    pub sure: Option<f64>,
    pub kucuk_resim: Option<String>,
    pub ogeler: Vec<Oge>,
    /// Tek videoda büyükten küçüğe var olan çözünürlükler.
    pub kaliteler: Vec<u32>,
    /// Altyazı dil kodları: önce elle yazılanlar.
    pub altyazilar: Vec<String>,
    /// Görüntüsü olmayan kaynak (SoundCloud gibi).
    pub yalniz_ses: bool,
    /// Aynı bağlantının gösterdiği tüm liste.
    pub liste_adresi: Option<String>,
    bicimler: Vec<Bicim>,
    ses_boyutu: Option<f64>,
}

fn metin(v: &Value, ad: &str) -> Option<String> {
    v[ad]
        .as_str()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
}

fn resim(v: &Value) -> Option<String> {
    let son = v["thumbnails"].as_array().and_then(|t| t.last());
    v["thumbnail"]
        .as_str()
        .or_else(|| son.and_then(|t| t["url"].as_str()))
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .map(str::to_owned)
}

fn var(v: &Value, ad: &str) -> bool {
    v[ad].as_str().is_some_and(|k| k != "none")
}

fn oge(v: &Value, asil_url: &str, sira: usize) -> Option<Oge> {
    if v.is_null() {
        return None;
    }
    // Düz listede öğe yalnızca bir adrestir. Tam öğe ise özgün bağlantının
    // içindedir ve sırasıyla istenir.
    let gonderme = matches!(v["_type"].as_str(), Some("url" | "url_transparent"));
    let (url, sira_no) = match v["url"].as_str() {
        Some(u) if gonderme && baglanti::alan_adi(u).is_some() => (u.to_owned(), None),
        _ => (asil_url.to_owned(), Some(sira as u32 + 1)),
    };
    Some(Oge {
        baslik: metin(v, "title").unwrap_or_else(|| url.clone()),
        url,
        sira: sira_no,
        sure: v["duration"].as_f64(),
        kucuk_resim: resim(v),
    })
}

fn bicimleri_oku(v: &Value, sure: Option<f64>) -> (Vec<Bicim>, Option<f64>, bool) {
    let mut goruntulu = Vec::new();
    let mut ses: Option<(f64, Option<f64>)> = None;
    let (mut sesli_var, mut goruntu_var) = (false, false);
    for b in v["formats"].as_array().into_iter().flatten() {
        let bit_hizi = b["tbr"].as_f64().unwrap_or(0.0);
        let boyut = b["filesize"]
            .as_f64()
            .or_else(|| b["filesize_approx"].as_f64())
            .or_else(|| Some(bit_hizi * 125.0 * sure?).filter(|x| *x > 0.0));
        let kenarlar = (b["width"].as_u64(), b["height"].as_u64());
        let kisa = match kenarlar {
            (Some(g), Some(y)) => g.min(y),
            (None, Some(y)) => y,
            _ => 0,
        } as u32;
        let goruntu = b["vcodec"].as_str() != Some("none");
        goruntu_var |= goruntu;
        if goruntu && kisa > 0 {
            goruntulu.push(Bicim {
                kisa_kenar: kisa,
                h264: b["vcodec"].as_str().is_some_and(|k| k.starts_with("avc")),
                sesli: b["acodec"].as_str() != Some("none"),
                boyut,
                bit_hizi,
            });
        } else if !goruntu && var(b, "acodec") {
            sesli_var = true;
            if ses.is_none_or(|(h, _)| bit_hizi > h) {
                ses = Some((bit_hizi, boyut));
            }
        }
    }
    let yalniz_ses = sesli_var && !goruntu_var;
    (goruntulu, ses.and_then(|(_, b)| b), yalniz_ses)
}

fn altyazilar(v: &Value) -> Vec<String> {
    let kodlar = |ad: &str| -> Vec<String> {
        v[ad]
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    };
    let mut hepsi: Vec<String> = kodlar("subtitles")
        .into_iter()
        .filter(|k| k != "live_chat" && k != "rechat")
        .collect();
    // Makine çevirileri yüzlercedir ve sık sık engellenir. Yalnızca videonun
    // kendi dilindeki otomatik altyazı alınır.
    hepsi.extend(
        kodlar("automatic_captions")
            .into_iter()
            .filter(|k| k.ends_with("-orig")),
    );
    hepsi
}

/// Tek bağlantının JSON'unu çözer.
pub fn coz(json: &str, url: &str) -> Result<Bilgi, Hata> {
    let v: Value =
        serde_json::from_str(json).map_err(|h| Hata::yeni(HataTuru::Diger, h.to_string()))?;
    let bos = || Hata::yeni(HataTuru::VideoYok, "");
    if !v.is_object() {
        return Err(bos());
    }
    let yukleyen = metin(&v, "uploader").or_else(|| metin(&v, "channel"));
    let platform = baglanti::platform(url);

    if v["_type"].as_str() == Some("playlist") {
        let girisler = v["entries"].as_array().cloned().unwrap_or_default();
        // Tek videolu gönderi, liste değil video olarak gösterilir.
        if let [tek] = &girisler[..]
            && tek["formats"].is_array()
        {
            let mut b = tek_video(tek, url, platform, yukleyen)?;
            b.ogeler[0].sira = Some(1);
            return Ok(b);
        }
        let ogeler: Vec<Oge> = girisler
            .iter()
            .enumerate()
            .filter_map(|(i, g)| oge(g, url, i))
            .collect();
        if ogeler.is_empty() {
            return Err(bos());
        }
        return Ok(Bilgi {
            baslik: metin(&v, "title").unwrap_or_else(|| url.to_owned()),
            yukleyen,
            platform,
            kucuk_resim: resim(&v).or_else(|| ogeler[0].kucuk_resim.clone()),
            ogeler,
            ..Default::default()
        });
    }
    tek_video(&v, url, platform, yukleyen)
}

fn tek_video(
    v: &Value,
    url: &str,
    platform: String,
    yukleyen: Option<String>,
) -> Result<Bilgi, Hata> {
    if v["is_live"].as_bool() == Some(true) || v["live_status"].as_str() == Some("is_upcoming") {
        return Err(Hata::yeni(HataTuru::Canli, ""));
    }
    let sure = v["duration"].as_f64();
    let baslik = metin(v, "title").unwrap_or_else(|| url.to_owned());
    let (bicimler, ses_boyutu, yalniz_ses) = bicimleri_oku(v, sure);
    let kaliteler: BTreeSet<u32> = bicimler.iter().map(|b| b.kisa_kenar).collect();
    Ok(Bilgi {
        ogeler: vec![Oge {
            url: url.to_owned(),
            sira: None,
            baslik: baslik.clone(),
            sure,
            kucuk_resim: resim(v),
        }],
        baslik,
        yukleyen: yukleyen.or_else(|| metin(v, "uploader")),
        platform,
        sure,
        kucuk_resim: resim(v),
        kaliteler: kaliteler.into_iter().rev().collect(),
        altyazilar: altyazilar(v),
        yalniz_ses,
        liste_adresi: baglanti::liste_adresi(url),
        bicimler,
        ses_boyutu,
    })
}

/// Birden çok bağlantı yapıştırıldığında, sorgulamadan oluşturulan toplu iş.
pub fn coklu(urller: Vec<String>, baslik: String) -> Bilgi {
    let ogeler = urller
        .into_iter()
        .map(|url| Oge {
            baslik: url.clone(),
            url,
            sira: None,
            sure: None,
            kucuk_resim: None,
        })
        .collect();
    Bilgi {
        baslik,
        ogeler,
        ..Default::default()
    }
}

impl Bilgi {
    pub fn tek(&self) -> bool {
        self.ogeler.len() == 1
    }

    /// Seçilen kalitedeki videonun yaklaşık boyutu (bayt).
    pub fn tahmini_boyut(&self, s: &Secenek) -> Option<f64> {
        let hedef = s.kalite.unwrap_or(u32::MAX);
        let kenar = self
            .bicimler
            .iter()
            .map(|b| b.kisa_kenar)
            .filter(|k| *k <= hedef)
            .max()
            .or_else(|| self.bicimler.iter().map(|b| b.kisa_kenar).min())?;
        let adaylar = || self.bicimler.iter().filter(|b| b.kisa_kenar == kenar);
        let h264 = s.video_bicimi == VideoBicimi::Mp4 && adaylar().any(|b| b.h264);
        let b = adaylar()
            .filter(|b| !h264 || b.h264)
            .max_by(|a, b| a.bit_hizi.total_cmp(&b.bit_hizi))?;
        let ses = if b.sesli {
            0.0
        } else {
            self.ses_boyutu.unwrap_or(0.0)
        };
        Some(b.boyut? + ses)
    }
}

/// Baytı okunur yazar: "45 MB".
pub fn boyut_yaz(bayt: f64) -> String {
    if bayt >= 1e9 {
        format!("{:.1} GB", bayt / 1e9)
    } else if bayt >= 1e6 {
        format!("{:.0} MB", bayt / 1e6)
    } else {
        format!("{:.0} KB", bayt / 1e3)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    const YT: &str = "https://www.youtube.com/watch?v=a";

    #[test]
    fn tek_video_cozulur() {
        let j = r#"{"title":" Bir\n video ","duration":100,"uploader":"K","thumbnail":"https://i/a.jpg",
          "subtitles":{"tr":[],"live_chat":[]},"automatic_captions":{"en-orig":[],"de":[]},
          "formats":[
           {"vcodec":"none","acodec":"none","width":48,"height":27},
           {"vcodec":"none","acodec":"opus","tbr":100,"filesize":1000},
           {"vcodec":"avc1.1","acodec":"none","width":1920,"height":1080,"tbr":10,"filesize":5000},
           {"vcodec":"vp9","acodec":"none","width":1920,"height":1080,"tbr":20,"filesize":9000},
           {"vcodec":"avc1.1","acodec":"mp4a","width":720,"height":1280,"tbr":8}]}"#;
        let b = coz(j, YT).unwrap();
        assert_eq!(b.baslik, "Bir video");
        assert_eq!(b.kaliteler, [1080, 720]);
        assert_eq!(b.altyazilar, ["tr", "en-orig"]);
        assert!(b.tek() && !b.yalniz_ses);
        let mut s = Secenek::default();
        assert_eq!(b.tahmini_boyut(&s), Some(6000.0));
        s.video_bicimi = VideoBicimi::Mkv;
        assert_eq!(b.tahmini_boyut(&s), Some(10000.0));
        s.kalite = Some(720);
        assert_eq!(b.tahmini_boyut(&s), Some(100_000.0));
    }

    #[test]
    fn liste_ve_album_ayrilir() {
        let j = r#"{"_type":"playlist","title":"L","entries":[
          {"_type":"url","url":"https://www.youtube.com/watch?v=b","title":"B","duration":5},
          null, {"title":"C","formats":[]}]}"#;
        let b = coz(j, YT).unwrap();
        assert_eq!(b.ogeler.len(), 2);
        assert_eq!(
            (b.ogeler[0].url.ends_with("v=b"), b.ogeler[0].sira),
            (true, None)
        );
        assert_eq!((b.ogeler[1].url.as_str(), b.ogeler[1].sira), (YT, Some(3)));
    }

    #[test]
    fn tek_ogeli_album_video_sayilir() {
        let j = r#"{"_type":"playlist","entries":[{"title":"A","formats":[{"vcodec":"avc1","width":10,"height":20}]}]}"#;
        let b = coz(j, "https://www.instagram.com/p/1").unwrap();
        assert_eq!(b.kaliteler, [10]);
        assert_eq!(b.ogeler[0].sira, Some(1));
    }

    #[test]
    fn bos_ve_canli_hata_verir() {
        assert_eq!(coz("null", YT).unwrap_err().tur, HataTuru::VideoYok);
        assert_eq!(
            coz(r#"{"_type":"playlist","entries":[]}"#, YT)
                .unwrap_err()
                .tur,
            HataTuru::VideoYok
        );
        assert_eq!(
            coz(r#"{"is_live":true}"#, YT).unwrap_err().tur,
            HataTuru::Canli
        );
    }

    #[test]
    fn yalniz_ses_taninir() {
        let j = r#"{"title":"M","formats":[{"vcodec":"none","acodec":"mp4a","tbr":96}]}"#;
        assert!(coz(j, "https://soundcloud.com/a/b").unwrap().yalniz_ses);
        // Kodlayıcısı bilinmeyen biçim (Facebook) görüntülü sayılır.
        let j = r#"{"title":"M","formats":[{"vcodec":"none","acodec":"mp4a"},{"format_id":"hd"}]}"#;
        assert!(!coz(j, "https://fb.watch/a").unwrap().yalniz_ses);
    }
}
