//! Küçük resimleri arka planda getirir ve diskte saklar.

use crate::indirici;
use gtk::{gdk, glib};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

type Gorev = Box<dyn FnOnce() + Send>;

/// Uzun listeler yüzlerce süreç açmasın diye dört işçiyle sınırlı.
fn havuz() -> &'static async_channel::Sender<Gorev> {
    static HAVUZ: OnceLock<async_channel::Sender<Gorev>> = OnceLock::new();
    HAVUZ.get_or_init(|| {
        let (gonder, al) = async_channel::unbounded::<Gorev>();
        for _ in 0..4 {
            let al = al.clone();
            std::thread::spawn(move || {
                while let Ok(g) = al.recv_blocking() {
                    g();
                }
            });
        }
        gonder
    })
}

/// Kaydın saklanan küçük resmi.
pub fn onbellek_yolu(id: u64) -> PathBuf {
    glib::user_cache_dir()
        .join("heybe")
        .join(format!("{id}.png"))
}

fn sakla(yol: &Path, png: &[u8]) {
    if let Some(k) = yol.parent() {
        let _ = std::fs::create_dir_all(k);
    }
    let _ = std::fs::write(yol, png);
}

/// Küçük resmi hiç gelmemiş kayda, inen dosyadan resim çıkarır.
pub fn dosyadan_sakla(id: u64, dosya: &Path) {
    let yol = onbellek_yolu(id);
    if !yol.exists()
        && let Some(png) = indirici::dosyadan_resim(dosya)
    {
        sakla(&yol, &png);
    }
}

/// Resmi önbellekten veya adresten getirir; bulunamazsa `geldi` çağrılmaz.
pub fn getir(
    url: Option<String>,
    onbellek: Option<PathBuf>,
    geldi: impl FnOnce(gdk::Texture) + 'static,
) {
    let (gonder, al) = async_channel::bounded(1);
    let gorev = move || {
        let kayitli = onbellek.as_ref().and_then(|y| std::fs::read(y).ok());
        let png = kayitli.or_else(|| {
            let png = indirici::kucuk_resim(&url?)?;
            if let Some(yol) = &onbellek {
                sakla(yol, &png);
            }
            Some(png)
        });
        if let Some(png) = png {
            let _ = gonder.send_blocking(png);
        }
    };
    let _ = havuz().try_send(Box::new(gorev));
    glib::spawn_future_local(async move {
        if let Ok(png) = al.recv().await
            && let Ok(doku) = gdk::Texture::from_bytes(&glib::Bytes::from_owned(png))
        {
            geldi(doku);
        }
    });
}
