//! yt-dlp motorunun ve yardımcı programların yerini bulur.

use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn ev() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// Uygulamanın kalıcı verileri.
pub fn veri_klasoru() -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|y| y.is_absolute())
        .unwrap_or_else(|| ev().join(".local/share"))
        .join("heybe")
}

fn yolda_ara(ad: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|k| k.join(ad))
        .find(|y| y.is_file())
}

/// Uygulamayla kurulan motor, yoksa sistemdeki.
pub fn motor_yolu() -> Option<PathBuf> {
    let kendi = veri_klasoru().join("yt-dlp");
    if kendi.is_file() {
        return Some(kendi);
    }
    yolda_ara("yt-dlp")
}

pub fn ffmpeg_var() -> bool {
    yolda_ara("ffmpeg").is_some() && yolda_ara("ffprobe").is_some()
}

fn surum(ad: &str) -> Vec<u32> {
    ad.trim_start_matches('v')
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

/// nvm klasöründeki en yeni Node. Masaüstünden açılan uygulamanın PATH'inde olmaz.
fn nvm_node(kok: &Path) -> Option<PathBuf> {
    std::fs::read_dir(kok)
        .ok()?
        .flatten()
        .filter(|g| g.path().join("bin/node").is_file())
        .max_by_key(|g| surum(&g.file_name().to_string_lossy()))
        .map(|g| g.path().join("bin/node"))
}

/// Programın kendi bildirdiği sürüm: "v22.1.0", "deno 2.1.4 (stable…)", "1.2.0".
fn program_surumu(yol: &Path) -> Option<Vec<u32>> {
    let c = Command::new(yol).arg("--version").output().ok()?;
    let metin = String::from_utf8_lossy(&c.stdout);
    let s = metin.split_whitespace().find(|p| {
        p.trim_start_matches('v')
            .starts_with(|c: char| c.is_ascii_digit())
    })?;
    c.status.success().then(|| surum(s))
}

/// YouTube'un indirme adresleri için gereken JavaScript çalıştırıcıları: `ad:yol`.
///
/// Motor eski sürümleri sessizce yok sayar; o zaman YouTube indirmelerin bir
/// bölümünü 403 ile geri çevirir. Masaüstünün PATH'inde çoğu kez dağıtımın eski
/// Node'u bulunur. Bu yüzden her türün en yenisi seçilir, hangisinin
/// kullanılabildiğine motor karar verir.
fn js_calistiricilar(yollar: &[PathBuf], ev: &Path) -> Vec<String> {
    let kendi_yeri = |ad: &str| match ad {
        "deno" => Some(ev.join(".deno/bin/deno")),
        "node" => nvm_node(&ev.join(".nvm/versions/node")),
        _ => Some(ev.join(".bun/bin/bun")),
    };
    ["deno", "node", "bun"]
        .into_iter()
        .filter_map(|ad| {
            let mut adaylar: Vec<PathBuf> = yollar
                .iter()
                .map(|k| k.join(ad))
                .chain(kendi_yeri(ad))
                .filter(|y| y.is_file())
                .collect();
            // /bin ile /usr/bin gibi aynı yere çıkanlar bir kez denenir.
            let mut gorulen = HashSet::new();
            adaylar.retain(|y| gorulen.insert(y.canonicalize().ok()));
            let (_, yol) = adaylar
                .into_iter()
                .filter_map(|y| Some((program_surumu(&y)?, y)))
                .max_by(|a, b| a.0.cmp(&b.0))?;
            Some(format!("{ad}:{}", yol.display()))
        })
        .collect()
}

/// Her çağrıda ortak olan seçeneklerle motor komutu.
pub fn komut(motor: &Path, tarayici: Option<&str>) -> Command {
    let mut k = Command::new(motor);
    k.args([
        "--ignore-config",
        "--color",
        "no_color",
        "--encoding",
        "utf-8",
        "--socket-timeout",
        "20",
    ]);
    let yollar: Vec<_> = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect())
        .unwrap_or_default();
    for js in js_calistiricilar(&yollar, &ev()) {
        k.args(["--js-runtimes", &js]);
    }
    if let Some(t) = tarayici {
        k.args(["--cookies-from-browser", t]);
    }
    k
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn program(yol: PathBuf, betik: &str) -> PathBuf {
        std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
        std::fs::write(&yol, format!("#!/bin/sh\n{betik}")).unwrap();
        std::fs::set_permissions(&yol, std::fs::Permissions::from_mode(0o755)).unwrap();
        yol
    }

    /// Masaüstünün PATH'indeki eski Node, nvm'deki yenisini gölgelememeli:
    /// motor eskisini kullanamaz ve YouTube indirmeleri ara sıra 403 verir.
    #[test]
    fn eski_sistem_node_u_yenisini_golgelemez() {
        let k = tempfile::tempdir().unwrap();
        let sistem = k.path().join("usr/bin");
        program(sistem.join("node"), "echo v18.19.1");
        let yeni = program(
            k.path().join(".nvm/versions/node/v22.22.3/bin/node"),
            "echo v22.22.3",
        );
        let deno = program(sistem.join("deno"), "echo 'deno 2.1.4 (stable)'");
        program(k.path().join(".bun/bin/bun"), "exit 1");
        assert_eq!(
            js_calistiricilar(&[sistem], k.path()),
            [
                format!("deno:{}", deno.display()),
                format!("node:{}", yeni.display())
            ]
        );
    }

    #[test]
    fn en_yeni_node_secilir() {
        let k = tempfile::tempdir().unwrap();
        for s in ["v9.1.0", "v22.3.0", "v22.12.1"] {
            let b = k.path().join(s).join("bin");
            std::fs::create_dir_all(&b).unwrap();
            std::fs::write(b.join("node"), "").unwrap();
        }
        std::fs::create_dir_all(k.path().join("v30.0.0")).unwrap();
        assert!(nvm_node(k.path()).unwrap().ends_with("v22.12.1/bin/node"));
    }
}
