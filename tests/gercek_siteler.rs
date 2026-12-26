//! Gerçek sitelerden indirir; internet ister, bu yüzden elle çalıştırılır:
//! HEYBE_MOTOR=/yol/yt-dlp cargo test --test gercek_siteler -- --ignored

use heybe::defter::{Durum, Is};
use heybe::ilerleme::Ilerleme;
use heybe::indirici::{Haber, Ortam, bilgi_getir, indir};
use heybe::secenek::{Secenek, SesBicimi, Tur, VideoBicimi};
use heybe::surec::Iptal;
use std::path::{Path, PathBuf};
use std::process::Command;

const KISA: &str = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
const UZUN: &str = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";

fn ortam() -> Ortam {
    Ortam {
        motor: std::env::var_os("HEYBE_MOTOR").expect("HEYBE_MOTOR").into(),
        ..Default::default()
    }
}

fn is(url: &str, klasor: &Path, secenek: Secenek) -> Is {
    Is {
        id: 1,
        url: url.into(),
        sira: None,
        baslik: String::new(),
        platform: heybe::baglanti::platform(url),
        sure: None,
        kucuk_resim: None,
        secenek,
        gercek_kalite: None,
        klasor: klasor.into(),
        durum: Durum::Calisiyor,
    }
}

fn indirt(url: &str, secenek: Secenek) -> (tempfile::TempDir, PathBuf) {
    let k = tempfile::tempdir().unwrap();
    let b = bilgi_getir(url, &ortam(), &Iptal::default())
        .unwrap()
        .unwrap();
    let mut i = is(url, k.path(), secenek);
    i.sira = b.ogeler[0].sira;
    let mut son = Ilerleme::default();
    let (yol, _) = indir(&i, &ortam(), &Iptal::default(), |h| {
        if let Haber::Ilerleme(x) = h {
            son = x
        }
    })
    .unwrap()
    .unwrap();
    let kalan = std::fs::read_dir(k.path()).unwrap().count();
    assert_eq!(kalan, 1, "yalnızca sonuç dosyası kalmalı");
    (k, yol)
}

/// ffprobe çıktısı: her akış için "codec_name,width,height", sonda süre.
fn incele(yol: &Path) -> String {
    let c = Command::new("ffprobe")
        .args(["-v", "error", "-of", "csv=p=0", "-show_entries"])
        .arg("stream=codec_name,width,height:format=duration")
        .arg(yol)
        .output()
        .unwrap();
    let s = String::from_utf8(c.stdout).unwrap();
    println!("{}: {}", yol.display(), s.replace('\n', " "));
    s
}

fn sure(cikti: &str) -> f64 {
    cikti.lines().last().unwrap().parse().unwrap()
}

#[test]
#[ignore]
fn youtube_mp4() {
    let (_k, y) = indirt(KISA, Secenek::default());
    let c = incele(&y);
    assert!(c.contains("h264") && c.contains("aac") && y.extension().unwrap() == "mp4");
}

#[test]
#[ignore]
fn youtube_ses_bicimleri() {
    for (b, kodek) in [
        (SesBicimi::Mp3, "mp3"),
        (SesBicimi::M4a, "aac"),
        (SesBicimi::Opus, "opus"),
        (SesBicimi::Wav, "pcm_s16le"),
    ] {
        let s = Secenek {
            tur: Tur::Ses,
            ses_bicimi: b,
            ..Default::default()
        };
        let (_k, y) = indirt(KISA, s);
        assert!(incele(&y).contains(kodek));
    }
}

#[test]
#[ignore]
fn kesit_4k_ve_dogru_uzunlukta() {
    let s = Secenek {
        kalite: None,
        video_bicimi: VideoBicimi::Mkv,
        bas: Some(60.0),
        son: Some(63.0),
        ..Default::default()
    };
    let (_k, y) = indirt(UZUN, s);
    let c = incele(&y);
    assert!(c.contains("3840,2160") && (sure(&c) - 3.0).abs() < 0.6);
}

#[test]
#[ignore]
fn altyazi_ve_kucultme() {
    let b = bilgi_getir(KISA, &ortam(), &Iptal::default())
        .unwrap()
        .unwrap();
    println!("altyazılar: {:?}", b.altyazilar);
    let s = Secenek {
        altyazi: Some(b.altyazilar[0].clone()),
        ..Default::default()
    };
    let (_k, y) = indirt(KISA, s);
    assert!(incele(&y).contains("mov_text"));
}

#[test]
#[ignore]
fn boyuta_sigar() {
    let s = Secenek {
        kalite: Some(360),
        sigdir_mb: Some(10),
        ..Default::default()
    };
    let (_k, y) = indirt(UZUN, s);
    incele(&y);
    assert!(y.metadata().unwrap().len() <= 10_000_000);
}

#[test]
#[ignore]
fn durdur_ve_surdur() {
    let k = tempfile::tempdir().unwrap();
    let s = Secenek {
        kalite: Some(480),
        ..Default::default()
    };
    let i = is(UZUN, k.path(), s);
    let iptal = Iptal::default();
    let yarida = indir(&i, &ortam(), &iptal, |h| {
        if matches!(h, Haber::Ilerleme(x) if x.oran.is_some_and(|o| o > 0.3)) {
            iptal.et()
        }
    });
    assert!(yarida.unwrap().is_none());
    let mut ilk = None;
    let (y, _) = indir(&i, &ortam(), &Iptal::default(), |h| {
        if let Haber::Ilerleme(x) = h {
            ilk = ilk.or(x.oran)
        }
    })
    .unwrap()
    .unwrap();
    println!("sürdürme oranı: {ilk:?}");
    assert!(ilk.unwrap() > 0.2);
    assert!((sure(&incele(&y)) - 634.0).abs() < 2.0);
}

#[test]
#[ignore]
fn diger_platformlar() {
    // Kodek beklentisi: Instagram örneği sessizdir, Facebook yalnızca VP9 verir.
    let adresler = [
        (
            "https://www.instagram.com/reel/Chunk8-jurw/",
            &["h264"] as &[&str],
        ),
        (
            "https://www.tiktok.com/@tiktok/video/7722257662485875999",
            &["h264", "aac"] as &[&str],
        ),
        (
            "https://x.com/SpaceX/status/1732824684683784516",
            &["h264", "aac"] as &[&str],
        ),
        (
            "https://www.facebook.com/watch/?v=647537299265662",
            &["vp9", "aac"] as &[&str],
        ),
        (
            "https://www.dailymotion.com/video/x5kesuj",
            &["h264", "aac"] as &[&str],
        ),
    ];
    let hatalar: Vec<String> = std::thread::scope(|s| {
        let isler = adresler.map(|(a, kodekler)| {
            s.spawn(move || {
                let s = Secenek {
                    kalite: Some(720),
                    ..Default::default()
                };
                let (_k, y) = indirt(a, s);
                let c = incele(&y);
                assert!(kodekler.iter().all(|k| c.contains(k)), "{c}");
            })
        });
        let ciftler = isler.into_iter().zip(adresler);
        ciftler
            .filter_map(|(i, (a, _))| i.join().is_err().then(|| a.to_owned()))
            .collect()
    });
    assert!(hatalar.is_empty(), "{hatalar:?}");
}
