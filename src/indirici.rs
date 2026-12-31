//! Tek bir işi baştan sona yürütür. Arka plan iş parçacığında çalışır.

use crate::defter::Is;
use crate::hata::{self, Hata, HataTuru};
use crate::ilerleme::{Ilerleme, SABLONLAR, Toplayici};
use crate::secenek::Tur;
use crate::surec::{self, Iptal};
use crate::{baglanti, bilgi, kucult, motor};
use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub enum Haber {
    Ilerleme(Ilerleme),
    /// Motorun bildirdiği gerçek başlık ve çözünürlük.
    Kaynak(String, Option<u32>),
    /// Geçici bir hata oldu; kısa bir aradan sonra baştan denenecek.
    YenidenDeneniyor,
}

/// Geçici hatadan sonraki aralar. Sayısı, ek deneme sayısıdır.
const BEKLEMELER: [Duration; 3] = if cfg!(test) {
    [Duration::from_millis(1); 3]
} else {
    [
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_secs(10),
    ]
};

/// Motorun davranışını etkileyen genel ayarlar.
#[derive(Debug, Clone, Default)]
pub struct Ortam {
    pub motor: PathBuf,
    pub tarayici: Option<String>,
    /// Saniyede en çok MB; 0 sınırsız.
    pub hiz_siniri: u32,
}

fn hazirla(ortam: &Ortam, is: &Is, gecici: &Path) -> Command {
    let mut k = motor::komut(&ortam.motor, ortam.tarayici.as_deref());
    k.args(SABLONLAR)
        .args(is.secenek.argumanlar(is.platform == "YouTube"))
        .args(["-N", "4", "-o", "%(title).150B.%(ext)s", "-P"])
        .arg(gecici);
    if ortam.hiz_siniri > 0 {
        k.args(["-r", &format!("{}M", ortam.hiz_siniri)]);
    }
    match is.sira {
        Some(s) => k.args(["-I", &s.to_string()]),
        None => k.arg("--no-playlist"),
    };
    k.args(["--", &is.url]);
    k
}

/// Motoru çalıştırır; geçici hatada aralarla baştan dener. İptalde None döner.
/// `satir` her denemede sıfırdan kurulan `T`'yi doldurur.
fn denemeli<T: Default>(
    iptal: &Iptal,
    komut: impl Fn() -> Command,
    mut satir: impl FnMut(&mut T, &str),
    mut yeniden: impl FnMut(),
) -> Result<Option<(T, String)>, Hata> {
    let mut aralar = BEKLEMELER.into_iter();
    loop {
        let mut t = T::default();
        let s = surec::calistir(komut(), iptal, |x| satir(&mut t, x))?;
        if iptal.edildi() {
            return Ok(None);
        }
        if s.basarili {
            return Ok(Some((t, s.hata_ciktisi)));
        }
        let h = hata::siniflandir(&s.hata_ciktisi);
        match aralar.next() {
            Some(ara) if h.tur.gecici() => {
                yeniden();
                iptal.bekle(ara);
            }
            _ => return Err(h),
        }
    }
}

/// İşi indirir. İptalde None döner; yarım dosyalar sürdürmek için kalır.
pub fn indir(
    is: &Is,
    ortam: &Ortam,
    iptal: &Iptal,
    mut haber: impl FnMut(Haber),
) -> Result<Option<(PathBuf, u64)>, Hata> {
    let gecici = is.gecici_klasor();
    fs::create_dir_all(&gecici)?;

    // İki bildirim de aynı alıcıya gider.
    let haber = RefCell::new(&mut haber);
    let sonuc = denemeli(
        iptal,
        || hazirla(ortam, is, &gecici),
        |t: &mut Toplayici, satir| {
            let baslik_vardi = t.baslik.is_some();
            if t.satir(satir) {
                let h = match &t.baslik {
                    Some(b) if !baslik_vardi => Haber::Kaynak(b.clone(), t.kalite),
                    _ => Haber::Ilerleme(t.son.clone()),
                };
                (haber.borrow_mut())(h);
            }
        },
        || (haber.borrow_mut())(Haber::YenidenDeneniyor),
    )?;
    let Some((t, hata_ciktisi)) = sonuc else {
        return Ok(None);
    };
    let haber = haber.into_inner();
    let mut dosya = t
        .dosya
        .filter(|d| d.starts_with(&gecici) && d.is_file())
        .ok_or_else(|| Hata::yeni(HataTuru::VideoYok, hata_ciktisi.trim()))?;

    if let (Tur::Video, Some(mb)) = (is.secenek.tur, is.secenek.sigdir_mb) {
        let kucuk = kucult::sigdir(&dosya, mb, &gecici, iptal, |oran| {
            haber(Haber::Ilerleme(Ilerleme {
                oran: Some(oran),
                isleniyor: true,
                ..Default::default()
            }))
        })?;
        match kucuk {
            Some(k) => dosya = k,
            None => return Ok(None),
        }
    }

    let son = tasi(&dosya, &is.klasor)?;
    temizle(is);
    let boyut = son.metadata()?.len();
    Ok(Some((son, boyut)))
}

/// Dosyayı klasöre taşır. Aynı ad varsa üstüne yazmaz, "ad (2)" yapar.
fn tasi(dosya: &Path, klasor: &Path) -> io::Result<PathBuf> {
    let govde = dosya.file_stem().unwrap_or_default().to_string_lossy();
    let uzanti = dosya.extension().unwrap_or_default().to_string_lossy();
    for no in 1.. {
        let ad = match no {
            1 => format!("{govde}.{uzanti}"),
            _ => format!("{govde} ({no}).{uzanti}"),
        };
        let hedef = klasor.join(ad);
        // Boş dosyayı yalnızca yoksa oluşturur; adı böylece kapmış oluruz.
        match fs::File::create_new(&hedef) {
            Ok(_) => {
                return match fs::rename(dosya, &hedef) {
                    Ok(()) => Ok(hedef),
                    Err(h) => {
                        let _ = fs::remove_file(&hedef);
                        Err(h)
                    }
                };
            }
            Err(h) if h.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(h) => return Err(h),
        }
    }
    unreachable!()
}

/// İşin yarım dosyalarını siler.
pub fn temizle(is: &Is) {
    let _ = fs::remove_dir_all(is.gecici_klasor());
    // Yalnızca boşsa silinir.
    let _ = fs::remove_dir(is.klasor.join(".heybe"));
}

/// Bağlantının bilgisini getirir. İptalde None döner.
pub fn bilgi_getir(url: &str, ortam: &Ortam, iptal: &Iptal) -> Result<Option<bilgi::Bilgi>, Hata> {
    let komut = || {
        let mut k = motor::komut(&ortam.motor, ortam.tarayici.as_deref());
        // Sonu olmayan listelere karşı üst sınır.
        k.args([
            "-J",
            "--flat-playlist",
            "--no-playlist",
            "-I",
            "1:500",
            "--",
            url,
        ]);
        k
    };
    match denemeli(
        iptal,
        komut,
        |j: &mut String, satir| j.push_str(satir),
        || {},
    )? {
        Some((json, _)) => bilgi::coz(&json, url).map(Some),
        None => Ok(None),
    }
}

/// Küçük resmi indirip PNG'ye çevirir. ffmpeg her biçimi açtığı için kullanılır.
pub fn kucuk_resim(url: &str) -> Option<Vec<u8>> {
    baglanti::alan_adi(url)?;
    let c = Command::new("timeout")
        .args(["15", "ffmpeg", "-loglevel", "error"])
        .args(["-protocol_whitelist", "http,https,tls,tcp", "-i", url])
        .args(["-frames:v", "1", "-vf", "scale=384:-2", "-f", "image2pipe"])
        .args(["-c:v", "png", "-"])
        .output()
        .ok()?;
    (c.status.success() && !c.stdout.is_empty()).then_some(c.stdout)
}

/// İnmiş dosyadan küçük resim çıkarır: videodan bir kare, seste kapak.
pub fn dosyadan_resim(dosya: &Path) -> Option<Vec<u8>> {
    let c = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-i"])
        .arg(dosya)
        .args(["-frames:v", "1", "-vf", "thumbnail=30,scale=384:-2"])
        .args(["-f", "image2pipe", "-c:v", "png", "-"])
        .output()
        .ok()?;
    (c.status.success() && !c.stdout.is_empty()).then_some(c.stdout)
}

/// Motorun sürümünü okur.
pub fn motor_surumu(motor: &Path) -> Option<String> {
    let c = Command::new(motor)
        .args(["--ignore-config", "--version"])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&c.stdout).trim().to_owned();
    (c.status.success() && !s.is_empty()).then_some(s)
}

/// Motoru kendi güncelleyicisiyle yeniler ve yeni sürümü verir.
pub fn motoru_guncelle(motor: &Path) -> Result<String, Hata> {
    let c = Command::new(motor)
        .args(["--ignore-config", "--color", "no_color", "-U"])
        .output()?;
    if !c.status.success() {
        return Err(hata::siniflandir(&String::from_utf8_lossy(&c.stderr)));
    }
    motor_surumu(motor).ok_or_else(|| Hata::yeni(HataTuru::Diger, "--version"))
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::defter::{Durum, testler::ornek};
    use std::os::unix::fs::PermissionsExt;

    /// Verilen betiği motor yerine koyan ortam ve iş.
    fn sahte(k: &Path, betik: &str) -> (Is, Ortam) {
        let motor = k.join("motor");
        fs::write(&motor, format!("#!/bin/bash\n{betik}")).unwrap();
        fs::set_permissions(&motor, fs::Permissions::from_mode(0o755)).unwrap();
        let mut is = ornek(7, Durum::Calisiyor);
        is.klasor = k.join("hedef");
        let ortam = Ortam {
            motor,
            ..Default::default()
        };
        (is, ortam)
    }

    const INDIR: &str = r#"
while [ $# -gt 0 ]; do [ "$1" = -P ] && k="$2"; son="$1"; shift; done
echo '@B|"Gerçek ad"|NA|NA|NA'
echo '@I|downloading|1|2|NA|NA|NA'
printf veri > "$k/Gerçek ad.mp4"
echo "@D|$k/Gerçek ad.mp4"
"#;

    #[test]
    fn dosya_tasinir_ustune_yazilmaz() {
        let k = tempfile::tempdir().unwrap();
        let (is, ortam) = sahte(k.path(), INDIR);
        fs::create_dir_all(&is.klasor).unwrap();
        fs::write(is.klasor.join("Gerçek ad.mp4"), "eski").unwrap();
        let mut baslik = None;
        let (yol, boyut) = indir(&is, &ortam, &Iptal::default(), |h| {
            if let Haber::Kaynak(b, _) = h {
                baslik = Some(b)
            }
        })
        .unwrap()
        .unwrap();
        assert_eq!(yol.file_name().unwrap(), "Gerçek ad (2).mp4");
        assert_eq!(boyut, 4);
        assert_eq!(fs::read(is.klasor.join("Gerçek ad.mp4")).unwrap(), b"eski");
        assert_eq!(baslik.as_deref(), Some("Gerçek ad"));
        assert!(!is.klasor.join(".heybe").exists());
    }

    #[test]
    fn klasor_disini_gosteren_sonuc_reddedilir() {
        let k = tempfile::tempdir().unwrap();
        let (is, ortam) = sahte(k.path(), "echo '@D|/etc/hostname'");
        let h = indir(&is, &ortam, &Iptal::default(), |_| {}).unwrap_err();
        assert_eq!(h.tur, HataTuru::VideoYok);
        assert!(Path::new("/etc/hostname").exists());
    }

    #[test]
    fn hata_siniflanir() {
        let k = tempfile::tempdir().unwrap();
        let (is, ortam) = sahte(k.path(), "echo 'ERROR: Video unavailable' >&2; exit 1");
        let h = indir(&is, &ortam, &Iptal::default(), |_| {}).unwrap_err();
        assert_eq!(h.tur, HataTuru::Bulunamadi);
    }

    /// İlk `kac` çağrıda verilen hatayla çıkan, sonra indiren motor.
    fn aksayan(k: &Path, kac: u32, ileti: &str) -> (Is, Ortam) {
        let sayac = k.join("sayac").display().to_string();
        sahte(
            k,
            &format!(
                "echo x >> '{sayac}'\nif [ $(wc -l < '{sayac}') -le {kac} ]; then echo '{ileti}' >&2; exit 1; fi\n{INDIR}"
            ),
        )
    }

    fn cagri_sayisi(k: &Path) -> usize {
        fs::read_to_string(k.join("sayac")).unwrap().lines().count()
    }

    const YASAK: &str = "ERROR: unable to download video data: HTTP Error 403: Forbidden";

    #[test]
    fn gecici_hata_kendiliginden_yeniden_denenir() {
        let k = tempfile::tempdir().unwrap();
        let (is, ortam) = aksayan(k.path(), 2, YASAK);
        fs::create_dir_all(&is.klasor).unwrap();
        let sonuc = indir(&is, &ortam, &Iptal::default(), |_| {});
        assert!(sonuc.unwrap().is_some());
        assert_eq!(cagri_sayisi(k.path()), 3);
    }

    #[test]
    fn gecmeyen_gecici_hatada_sonunda_birakilir() {
        let k = tempfile::tempdir().unwrap();
        let (is, ortam) = aksayan(k.path(), 99, YASAK);
        let h = indir(&is, &ortam, &Iptal::default(), |_| {}).unwrap_err();
        assert_eq!(h.tur, HataTuru::SiteHatasi);
        assert_eq!(cagri_sayisi(k.path()), 1 + BEKLEMELER.len());
    }

    #[test]
    fn kalici_hata_yeniden_denenmez() {
        for ileti in ["ERROR: Private video", "ERROR: Video unavailable"] {
            let k = tempfile::tempdir().unwrap();
            let (is, ortam) = aksayan(k.path(), 99, ileti);
            assert!(indir(&is, &ortam, &Iptal::default(), |_| {}).is_err());
            assert_eq!(cagri_sayisi(k.path()), 1, "{ileti}");
        }
    }

    #[test]
    fn beklerken_durdurulan_is_yeniden_baslamaz() {
        let k = tempfile::tempdir().unwrap();
        let (is, ortam) = aksayan(k.path(), 99, YASAK);
        let iptal = Iptal::default();
        let sonuc = indir(&is, &ortam, &iptal, |h| {
            if matches!(h, Haber::YenidenDeneniyor) {
                iptal.et()
            }
        });
        assert!(sonuc.unwrap().is_none());
        assert_eq!(cagri_sayisi(k.path()), 1);
    }

    #[test]
    fn bilgi_de_yeniden_denenir() {
        let k = tempfile::tempdir().unwrap();
        let (is, ortam) = aksayan(k.path(), 99, "ERROR: a: Connection reset by peer");
        let h = bilgi_getir(&is.url, &ortam, &Iptal::default()).unwrap_err();
        assert_eq!(h.tur, HataTuru::Ag);
        assert_eq!(cagri_sayisi(k.path()), 1 + BEKLEMELER.len());
    }

    #[test]
    fn baglanti_secenek_sayilmaz() {
        let (mut is, ortam) = (ornek(1, Durum::Bekliyor), Ortam::default());
        is.sira = Some(3);
        let k = hazirla(&ortam, &is, Path::new("/g"));
        let a: Vec<_> = k.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(a[a.len() - 4..], ["-I", "3", "--", "https://youtu.be/a"]);
    }
}
