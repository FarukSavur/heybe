//! Alt süreç çalıştırma ve güvenli iptal.

use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Ic {
    iptal: bool,
    /// Çalışan sürecin grubu. Süreç toplanmadan önce boşaltılır, böylece
    /// numarası başkasına geçmiş bir sürece işaret gönderilmez.
    grup: Option<libc::pid_t>,
}

/// Bir işin bütün alt süreçlerini durduran tutamak.
#[derive(Clone, Default)]
pub struct Iptal(Arc<Mutex<Ic>>);

impl Iptal {
    fn kilit(&self) -> MutexGuard<'_, Ic> {
        self.0.lock().unwrap_or_else(|z| z.into_inner())
    }

    pub fn edildi(&self) -> bool {
        self.kilit().iptal
    }

    /// Verilen süre kadar bekler; iptal edilirse hemen döner.
    pub fn bekle(&self, sure: Duration) {
        let son = Instant::now() + sure;
        while !self.edildi() {
            let kalan = son.saturating_duration_since(Instant::now());
            if kalan.is_zero() {
                break;
            }
            thread::sleep(kalan.min(Duration::from_millis(50)));
        }
    }

    /// Süreci nazikçe durdurur; üç saniyede kapanmazsa zorlar.
    pub fn et(&self) {
        let grup = {
            let mut ic = self.kilit();
            ic.iptal = true;
            ic.grup.inspect(|g| isaret(*g, libc::SIGTERM))
        };
        if let Some(grup) = grup {
            let ben = self.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(3));
                let ic = ben.kilit();
                if ic.grup == Some(grup) {
                    isaret(grup, libc::SIGKILL);
                }
            });
        }
    }
}

fn isaret(grup: libc::pid_t, no: libc::c_int) {
    // SAFETY: kill yalnızca bizim açtığımız ve henüz toplanmamış gruba gider.
    unsafe {
        libc::kill(-grup, no);
    }
}

pub struct Sonuc {
    pub basarili: bool,
    pub hata_ciktisi: String,
}

/// Süreci çalıştırır, standart çıktıyı satır satır verir ve bitmesini bekler.
/// İptal edildiyse `basarili` false döner.
pub fn calistir(
    mut komut: Command,
    iptal: &Iptal,
    mut satir_geldi: impl FnMut(&str),
) -> io::Result<Sonuc> {
    komut
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    // SAFETY: prctl, fork sonrasında çağrılması güvenli bir sistem çağrısıdır.
    // Uygulama çökerse indirme sahipsiz sürmesin diye kullanılır.
    unsafe {
        komut.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }

    let mut surec = {
        let mut ic = iptal.kilit();
        if ic.iptal {
            return Ok(Sonuc {
                basarili: false,
                hata_ciktisi: String::new(),
            });
        }
        let surec = komut.spawn()?;
        ic.grup = Some(surec.id() as libc::pid_t);
        surec
    };

    let hata_borusu = surec.stderr.take();
    let hata_okuyan = thread::spawn(move || {
        let mut ham = Vec::new();
        if let Some(mut boru) = hata_borusu {
            let _ = boru.read_to_end(&mut ham);
        }
        String::from_utf8_lossy(&ham).into_owned()
    });

    if let Some(boru) = surec.stdout.take() {
        let mut okuyan = BufReader::new(boru);
        let mut ham = Vec::new();
        while okuyan.read_until(b'\n', &mut ham).unwrap_or(0) > 0 {
            satir_geldi(String::from_utf8_lossy(&ham).trim_end_matches(['\n', '\r']));
            ham.clear();
        }
    }
    let hata_ciktisi = hata_okuyan.join().unwrap_or_default();

    loop {
        let mut ic = iptal.kilit();
        if let Some(durum) = surec.try_wait()? {
            ic.grup = None;
            return Ok(Sonuc {
                basarili: durum.success() && !ic.iptal,
                hata_ciktisi,
            });
        }
        drop(ic);
        thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kabuk(betik: &str) -> Command {
        let mut k = Command::new("sh");
        k.args(["-c", betik]);
        k
    }

    #[test]
    fn ciktiyi_ve_hatayi_toplar() {
        let mut satirlar = Vec::new();
        let s = calistir(
            kabuk("echo bir; echo iki; echo sorun >&2; exit 3"),
            &Iptal::default(),
            |x| satirlar.push(x.to_owned()),
        )
        .unwrap();
        assert!(!s.basarili);
        assert_eq!(satirlar, ["bir", "iki"]);
        assert_eq!(s.hata_ciktisi, "sorun\n");
    }

    #[test]
    fn iptal_torunlari_da_durdurur() {
        let iptal = Iptal::default();
        let kopya = iptal.clone();
        let bas = Instant::now();
        let s = calistir(kabuk("echo hazir; sleep 30 & sleep 30"), &iptal, |_| {
            kopya.et()
        })
        .unwrap();
        assert!(!s.basarili);
        assert!(bas.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn bekleme_iptalde_kesilir() {
        let iptal = Iptal::default();
        let kopya = iptal.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            kopya.et()
        });
        let bas = Instant::now();
        iptal.bekle(Duration::from_secs(10));
        assert!(bas.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn iptal_edilmis_is_baslamaz() {
        let iptal = Iptal::default();
        iptal.et();
        let s = calistir(kabuk("echo olmamali"), &iptal, |_| panic!()).unwrap();
        assert!(!s.basarili);
    }
}
