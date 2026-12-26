//! yt-dlp motorunun ve yardımcı programların yerini bulur.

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

/// YouTube'un tam biçim listesi için gereken JavaScript çalıştırıcısı: `ad:yol`.
pub fn js_calistirici() -> Option<String> {
    let ev = ev();
    let var = |y: PathBuf| y.is_file().then_some(y);
    let bul = |ad: &str| -> Option<PathBuf> {
        yolda_ara(ad).or_else(|| match ad {
            "deno" => var(ev.join(".deno/bin/deno")),
            "node" => nvm_node(&ev.join(".nvm/versions/node")),
            _ => var(ev.join(".bun/bin/bun")),
        })
    };
    ["deno", "node", "bun"]
        .into_iter()
        .find_map(|ad| bul(ad).map(|yol| format!("{ad}:{}", yol.display())))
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
    if let Some(js) = js_calistirici() {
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
