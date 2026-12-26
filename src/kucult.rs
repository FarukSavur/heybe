//! Videoyu seçilen dosya boyutuna sığdırır (iki geçişli H.264).

use crate::hata::{Hata, HataTuru};
use crate::surec::{self, Iptal};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub video_kbps: u32,
    pub ses_kbps: u32,
    /// Kısa kenarın üst sınırı.
    pub kisa_kenar: u32,
}

/// Süre ve sınıra göre bit hızlarını belirler. İzlenmez olacaksa None.
pub fn planla(sure: f64, sinir_bayt: f64, pay: f64) -> Option<Plan> {
    if sure <= 0.0 {
        return None;
    }
    // Dosya yapısı saniyede yaklaşık 1 KB tutar; uzun videoda bu belirgindir.
    const YAPI_KBPS: f64 = 8.0;
    let toplam = sinir_bayt * pay * 8.0 / 1000.0 / sure - YAPI_KBPS;
    let ses = if toplam > 600.0 {
        128.0
    } else if toplam > 250.0 {
        64.0
    } else {
        40.0
    };
    let video = (toplam - ses).min(12_000.0);
    if video < 50.0 {
        return None;
    }
    let kisa_kenar = match video as u32 {
        2500.. => 1080,
        1100.. => 720,
        450.. => 480,
        150.. => 360,
        _ => 240,
    };
    Some(Plan {
        video_kbps: video as u32,
        ses_kbps: ses as u32,
        kisa_kenar,
    })
}

fn sure_oku(dosya: &Path) -> Option<f64> {
    let c = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(dosya)
        .output()
        .ok()?;
    String::from_utf8_lossy(&c.stdout).trim().parse().ok()
}

fn gecis(kaynak: &Path, hedef: Option<&Path>, plan: Plan, klasor: &Path) -> Command {
    let k = plan.kisa_kenar;
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-nostats", "-loglevel", "error", "-y", "-i"])
        .arg(kaynak)
        .args(["-map", "0:v:0", "-map", "0:a:0?", "-map_metadata", "0"])
        .arg("-vf")
        .arg(format!(
            "scale=w='if(gt(iw,ih),-2,2*trunc(min({k},iw)/2))':h='if(gt(iw,ih),2*trunc(min({k},ih)/2),-2)',fps='min(source_fps,30)'"
        ))
        .args(["-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p"])
        .args(["-b:v", &format!("{}k", plan.video_kbps)])
        .arg("-passlogfile")
        .arg(klasor.join("gecis"))
        .args(["-progress", "pipe:1"]);
    match hedef {
        None => c.args(["-pass", "1", "-an", "-f", "null", "-"]),
        Some(h) => c
            .args(["-pass", "2", "-c:a", "aac", "-ac", "2"])
            .args(["-b:a", &format!("{}k", plan.ses_kbps)])
            .args(["-movflags", "+faststart", "-f", "mp4"])
            .arg(h),
    };
    c
}

/// Dosyayı sınıra sığdırır ve sonuç yolunu verir. Zaten küçükse dokunmaz.
/// İptalde None döner.
pub fn sigdir(
    kaynak: &Path,
    sinir_mb: u32,
    klasor: &Path,
    iptal: &Iptal,
    mut oran: impl FnMut(f64),
) -> Result<Option<PathBuf>, Hata> {
    let sinir = f64::from(sinir_mb) * 1e6;
    if kaynak.metadata()?.len() as f64 <= sinir {
        return Ok(Some(kaynak.to_owned()));
    }
    let sure =
        sure_oku(kaynak).ok_or_else(|| Hata::yeni(HataTuru::Diger, "ffprobe: duration unknown"))?;
    let hedef = klasor.join("kucuk.mp4");

    let mut pay = 0.96;
    for deneme in 0..3 {
        let mut plan = planla(sure, sinir, pay).ok_or_else(|| Hata::yeni(HataTuru::CokUzun, ""))?;
        // Zor sıkışan görüntü taştıysa çözünürlük de düşer.
        plan.kisa_kenar = plan.kisa_kenar * 2 / (2 + deneme);
        for (no, cikis) in [None, Some(hedef.as_path())].into_iter().enumerate() {
            let s = surec::calistir(gecis(kaynak, cikis, plan, klasor), iptal, |satir| {
                let us = satir
                    .strip_prefix("out_time_us=")
                    .and_then(|x| x.parse::<f64>().ok());
                if let Some(us) = us {
                    oran((no as f64 + (us / 1e6 / sure).clamp(0.0, 1.0)) / 2.0);
                }
            })?;
            if iptal.edildi() {
                return Ok(None);
            }
            if !s.basarili {
                return Err(Hata::yeni(HataTuru::Diger, s.hata_ciktisi.trim()));
            }
        }
        let boyut = hedef.metadata()?.len() as f64;
        if boyut <= sinir {
            // İndirilen dosyanın adı korunur.
            let son = kaynak.with_extension("mp4");
            std::fs::remove_file(kaynak)?;
            std::fs::rename(&hedef, &son)?;
            return Ok(Some(son));
        }
        // Sonraki deneme, taşma oranı kadar kısılır.
        pay *= sinir / boyut * 0.95;
    }
    Err(Hata::yeni(HataTuru::CokUzun, ""))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn plan_sureye_gore_degisir() {
        let kisa = planla(20.0, 16e6, 0.96).unwrap();
        assert_eq!((kisa.kisa_kenar, kisa.ses_kbps), (1080, 128));
        let uzun = planla(600.0, 16e6, 0.96).unwrap();
        assert_eq!((uzun.kisa_kenar, uzun.ses_kbps), (360, 40));
        assert!(planla(7200.0, 16e6, 0.96).is_none());
        assert!(planla(0.0, 16e6, 0.96).is_none());
    }

    #[test]
    fn gercek_video_sinira_sigar() {
        let k = tempfile::tempdir().unwrap();
        let kaynak = k.path().join("a'ç [1].mkv");
        // Dikey ve gürültülü: sıkışması zor örnek.
        let tamam = Command::new("ffmpeg")
            .args(["-loglevel", "error", "-f", "lavfi", "-i"])
            .arg("testsrc2=s=405x720:r=60:d=4,noise=alls=12:allf=t")
            .args([
                "-f",
                "lavfi",
                "-i",
                "sine=d=4",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
            ])
            .args(["-crf", "10"])
            .arg(&kaynak)
            .status()
            .unwrap()
            .success();
        assert!(tamam);
        assert!(kaynak.metadata().unwrap().len() > 1_000_000);
        let mut oranlar = Vec::new();
        let s = sigdir(&kaynak, 1, k.path(), &Iptal::default(), |o| oranlar.push(o))
            .unwrap()
            .unwrap();
        assert_eq!(s.file_name().unwrap(), "a'ç [1].mp4");
        assert!(s.metadata().unwrap().len() <= 1_000_000);
        // Yeniden denemede çubuk baştan başlar.
        assert!(oranlar.iter().all(|o| (0.0..=1.0).contains(o)));
        assert!(*oranlar.last().unwrap() > 0.9);
    }
}
