//! Arayüz metinleri. Dil sistemden veya ayardan gelir, çalışırken değişebilir.

use crate::hata::HataTuru;
use gtk::glib;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dil {
    Turkce,
    Ingilizce,
}

static INGILIZCE_SECILI: AtomicBool = AtomicBool::new(false);

fn dil_sec(diller: impl IntoIterator<Item = impl AsRef<str>>) -> Dil {
    let ilk = diller.into_iter().next();
    let kod = ilk.as_ref().map(|d| d.as_ref()).unwrap_or("");
    match kod.split(['_', '.', '@', '-']).next() {
        Some("tr") => Dil::Turkce,
        _ => Dil::Ingilizce,
    }
}

/// Dili ayarlar; None sistem dilidir.
pub fn ayarla(dil: Option<Dil>) {
    let dil = dil.unwrap_or_else(|| dil_sec(glib::language_names()));
    INGILIZCE_SECILI.store(dil == Dil::Ingilizce, Ordering::Relaxed);
}

pub fn metin() -> &'static Metinler {
    if INGILIZCE_SECILI.load(Ordering::Relaxed) {
        &INGILIZCE
    } else {
        &TURKCE
    }
}

macro_rules! metinler {
    ($($ad:ident: $tr:expr, $en:expr;)*
     @islev $($fad:ident($($tip:ty),*): $ftr:expr, $fen:expr;)*) => {
        /// Bir dilin bütün metinleri. Her satırda önce Türkçe, sonra İngilizce.
        pub struct Metinler {
            $(pub $ad: &'static str,)*
            $(pub $fad: fn($($tip),*) -> String,)*
        }
        static TURKCE: Metinler = Metinler { $($ad: $tr,)* $($fad: $ftr,)* };
        static INGILIZCE: Metinler = Metinler { $($ad: $en,)* $($fad: $fen,)* };
        #[cfg(test)]
        const CIFTLER: &[(&str, &str)] = &[$(($tr, $en),)*];
    };
}

metinler! {
    baglanti_yapistir: "Video bağlantısını yapıştır", "Paste a video link";
    yapistir: "Panodan yapıştır", "Paste from clipboard";
    getir: "Getir", "Fetch";
    vazgec: "Vazgeç", "Cancel";
    kapat: "Kapat", "Close";
    araniyor: "Video bilgisi alınıyor…", "Getting video details…";
    panoda_var: "Panoda bağlantı var", "Link in your clipboard";
    baglanti_degil: "Bu bir bağlantıya benzemiyor", "That doesn’t look like a link";
    video: "Video", "Video";
    ses: "Ses", "Audio";
    kalite: "Kalite", "Quality";
    en_iyi: "En iyi", "Best";
    bicim: "Biçim", "Format";
    mp4_aciklama: "MP4 (en uyumlu)", "MP4 (most compatible)";
    mkv_aciklama: "MKV (en iyi görüntü)", "MKV (best picture)";
    ses_kalitesi: "Ses kalitesi", "Audio quality";
    daha_fazla: "Daha fazla seçenek", "More options";
    kesit_basi: "Başlangıç (örnek 1:20)", "Start (e.g. 1:20)";
    kesit_sonu: "Bitiş (örnek 2:45)", "End (e.g. 2:45)";
    altyazi: "Altyazı", "Subtitles";
    altyazi_yok: "Ekleme", "None";
    otomatik: "otomatik", "automatic";
    sponsor: "Reklam bölümlerini çıkar", "Remove sponsor segments";
    sponsor_alt: "Videonun içindeki tanıtımları keser (SponsorBlock)", "Cuts promotions inside the video (SponsorBlock)";
    sigdir: "Boyuta sığdır", "Fit to size";
    sigdir_alt: "Paylaşmak için videoyu küçültür", "Shrinks the video for sharing";
    sigdir_yok: "Kapalı", "Off";
    tumunu_sec: "Tümünü seç", "Select all";
    indir: "İndir", "Download";
    tum_liste: "Tüm listeyi getir", "Fetch the whole playlist";
    indirilenler: "İndirilenler", "Downloads";
    bitenleri_temizle: "Bitenleri temizle", "Clear finished";
    bitenleri_temizle_ipucu: "Listeden kaldırır, dosyaları silmez", "Removes them from the list and keeps the files";
    bos_baslik: "Heyben boş", "Your bag is empty";
    bos_aciklama: "YouTube, Instagram, TikTok, X, Facebook ve yüzlerce siteden bağlantı yapıştır veya buraya sürükle.", "Paste or drop a link from YouTube, Instagram, TikTok, X, Facebook and hundreds of other sites.";
    bekliyor: "Sırada", "Waiting";
    baslatiliyor: "Başlatılıyor…", "Starting…";
    isleniyor: "Dosya hazırlanıyor…", "Preparing the file…";
    durduruldu: "Durduruldu", "Paused";
    dosya_yok: "Dosya taşınmış veya silinmiş", "The file was moved or deleted";
    durdur: "Durdur", "Pause";
    surdur: "Sürdür", "Resume";
    yeniden_dene: "Yeniden dene", "Try again";
    ac: "Aç", "Open";
    klasorde_goster: "Klasörde göster", "Show in folder";
    listeden_kaldir: "Listeden kaldır", "Remove from list";
    baglantiyi_kopyala: "Bağlantıyı kopyala", "Copy link";
    kopyalandi: "Bağlantı kopyalandı", "Link copied";
    ayrinti: "Ayrıntı", "Details";
    klasoru_ac: "İndirme klasörünü aç", "Open the download folder";
    acilamadi: "Açılamadı", "Couldn’t open it";
    klasor_hatasi: "Klasöre yazılamıyor", "Can’t write to the folder";
    ayarlar: "Ayarlar", "Settings";
    dil: "Dil", "Language";
    sistem_dili: "Sistem dili", "System language";
    genel: "Genel", "General";
    klasor: "İndirme klasörü", "Download folder";
    klasor_sec: "Klasör seç", "Choose a folder";
    esanli: "Aynı anda indirme", "Downloads at a time";
    hiz_siniri: "Hız sınırı (MB/sn)", "Speed limit (MB/s)";
    hiz_siniri_alt: "0 sınırsız demektir, her indirmeye ayrı uygulanır", "0 means no limit; applies to each download";
    pano_izle: "Panodaki bağlantıyı öner", "Suggest links from the clipboard";
    pano_izle_alt: "Pencereye geçtiğinde panoya bakar", "Checks the clipboard when you switch to the window";
    bildirim: "Bitince bildir", "Notify when finished";
    giris: "Giriş isteyen videolar", "Videos that need a login";
    tarayici: "Tarayıcı oturumunu kullan", "Use a browser session";
    tarayici_alt: "Seçersen o tarayıcıdaki çerezler okunur ve bağlantının sitesine gönderilir", "If you choose one, its cookies are read and sent to the link’s site";
    tarayici_yok: "Kullanma", "Don’t use";
    motor: "İndirme motoru", "Download engine";
    motor_alt: "Siteler değişince indirme bozulabilir. Güncellemek çoğu zaman düzeltir.", "Downloads can break when sites change. Updating usually fixes it.";
    guncelle: "Güncelle", "Update";
    guncelleniyor: "Güncelleniyor…", "Updating…";
    motor_guncel: "Motor güncel", "The engine is up to date";
    motor_guncellenemedi: "Motor güncellenemedi", "Couldn’t update the engine";
    motor_mesgul: "Önce süren indirmeleri bitir veya durdur", "Finish or pause running downloads first";
    motor_eksik: "İndirme motoru yok. ./kur.sh betiğini çalıştır.", "The download engine is missing. Run ./kur.sh.";
    ffmpeg_eksik: "ffmpeg yok. Kurmak için: sudo apt install ffmpeg", "ffmpeg is missing. To install it: sudo apt install ffmpeg";
    cikis_baslik: "İndirmeler sürüyor", "Downloads are still running";
    cikis_aciklama: "Şimdi kapatırsan durur. Sonra kaldığı yerden sürdürebilirsin.", "They’ll pause if you quit now. You can resume them later.";
    cik: "Kapat", "Quit";
    bitti_bildirim: "İndirildi", "Downloaded";
    hata_bildirim: "İndirilemedi", "Download failed";
    kullanim: "Kullanım: heybe [BAĞLANTI…]", "Usage: heybe [LINK…]";
    @islev
    n_baglanti(usize): |n| format!("{n} bağlantı"), |n| format!("{n} links");
    n_secili(usize, usize): |n, t| format!("{t} videodan {n} seçili"), |n, t| format!("{n} of {t} videos selected");
    n_indir(usize): |n| format!("{n} videoyu indir"), |n| format!("Download {n} {}", if n == 1 { "video" } else { "videos" });
    n_indir_ses(usize): |n| format!("{n} sesi indir"), |n| format!("Download {n} audio {}", if n == 1 { "file" } else { "files" });
    kalan(String): |s| format!("{s} kaldı"), |s| format!("{s} left");
    hiz(String): |s| format!("{s}/sn"), |s| format!("{s}/s");
    kucultuluyor(u32): |y| format!("Küçültülüyor · %{y}"), |y| format!("Shrinking · {y}%");
    yuzde(u32): |y| format!("%{y}"), |y| format!("{y}%");
    motor_yeni(String): |s| format!("Motor {s} sürümünde"), |s| format!("The engine is at version {s}");
}

impl Metinler {
    pub fn hata(&self, tur: HataTuru) -> &'static str {
        use HataTuru::*;
        let (tr, en) = match tur {
            GirisGerek => (
                "Bu video giriş istiyor. Ayarlar’dan tarayıcı oturumunu seçebilirsin.",
                "This video needs a login. You can choose a browser session in Settings.",
            ),
            Engelli => (
                "Site bu videoyu bulunduğun yere veya ağına kapatmış.",
                "The site blocks this video for your location or network.",
            ),
            Bulunamadi => (
                "Video kaldırılmış veya erişime kapalı.",
                "The video was removed or isn’t available.",
            ),
            VideoYok => ("Bu bağlantıda video yok.", "There’s no video at this link."),
            Desteklenmiyor => ("Bu site desteklenmiyor.", "This site isn’t supported."),
            Korumali => (
                "Bu video kopya korumalı, indirilemez.",
                "This video is copy-protected and can’t be downloaded.",
            ),
            Canli => (
                "Canlı veya henüz başlamamış yayın indirilemez.",
                "Live and upcoming streams can’t be downloaded.",
            ),
            Ag => (
                "Siteye ulaşılamadı. İnternet bağlantını denetle.",
                "Couldn’t reach the site. Check your internet connection.",
            ),
            Disk => ("Diskte yer kalmadı.", "The disk is full."),
            CokUzun => (
                "Video bu boyuta sığmayacak kadar uzun. Daha büyük bir sınır seç veya kesit al.",
                "The video is too long for this size. Choose a larger limit or download a clip.",
            ),
            MotorYok => (self.motor_eksik, self.motor_eksik),
            SiteHatasi => (
                "Site indirmeyi geri çevirdi. Biraz sonra yeniden dene.",
                "The site refused the download. Try again in a little while.",
            ),
            CokIstek => (
                "Site bu ağdan çok istek almış. Bir süre bekleyip yeniden dene.",
                "The site got too many requests from your network. Wait a while, then try again.",
            ),
            MotorEski => (
                "Site değişmiş görünüyor. Ayarlar’dan motoru güncellemeyi dene.",
                "The site seems to have changed. Try updating the engine in Settings.",
            ),
            Diger => (
                "Beklenmeyen bir sorun çıktı, indirilemedi.",
                "Something unexpected went wrong. It wasn’t downloaded.",
            ),
        };
        if std::ptr::eq(self, &INGILIZCE) {
            en
        } else {
            tr
        }
    }

    /// Altyazı dil kodunun okunur adı.
    pub fn dil_adi(&self, kod: &str) -> String {
        let (sade, otomatik) = match kod.strip_suffix("-orig") {
            Some(s) => (s, true),
            None => (kod, false),
        };
        const ADLAR: &[(&str, &str, &str)] = &[
            ("tr", "Türkçe", "Turkish"),
            ("en", "İngilizce", "English"),
            ("de", "Almanca", "German"),
            ("fr", "Fransızca", "French"),
            ("es", "İspanyolca", "Spanish"),
            ("it", "İtalyanca", "Italian"),
            ("pt", "Portekizce", "Portuguese"),
            ("ru", "Rusça", "Russian"),
            ("ar", "Arapça", "Arabic"),
            ("ja", "Japonca", "Japanese"),
            ("ko", "Korece", "Korean"),
            ("zh", "Çince", "Chinese"),
            ("az", "Azerbaycanca", "Azerbaijani"),
        ];
        let (ana, bolge) = sade.split_once('-').unwrap_or((sade, ""));
        let mut ad = match ADLAR.iter().find(|(k, ..)| *k == ana) {
            Some((_, tr, en)) => {
                let ad = if std::ptr::eq(self, &INGILIZCE) {
                    en
                } else {
                    tr
                };
                match bolge {
                    "" => ad.to_string(),
                    b => format!("{ad} ({b})"),
                }
            }
            None => sade.to_owned(),
        };
        if otomatik {
            ad = format!("{ad} ({})", self.otomatik);
        }
        ad
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn dil_secimi() {
        assert_eq!(dil_sec(["tr_TR.UTF-8", "en"]), Dil::Turkce);
        assert_eq!(dil_sec(["en_US", "tr"]), Dil::Ingilizce);
        assert_eq!(dil_sec(["trv_TW"]), Dil::Ingilizce);
        assert_eq!(dil_sec(Vec::<String>::new()), Dil::Ingilizce);
    }

    #[test]
    fn hicbir_metin_bos_degil() {
        assert!(
            CIFTLER
                .iter()
                .all(|(tr, en)| !tr.is_empty() && !en.is_empty())
        );
        // İngilizcede Türkçeye özgü harf kalmamalı.
        for (_, en) in CIFTLER {
            assert!(!en.contains(['ı', 'ğ', 'ş', 'İ', 'ç', 'ö', 'ü']), "{en}");
        }
    }

    #[test]
    fn ingilizce_tekil_ve_cogul() {
        assert_eq!((INGILIZCE.n_indir)(1), "Download 1 video");
        assert_eq!((INGILIZCE.n_indir)(3), "Download 3 videos");
        assert_eq!((INGILIZCE.n_indir_ses)(1), "Download 1 audio file");
        assert_eq!((INGILIZCE.n_indir_ses)(0), "Download 0 audio files");
    }

    #[test]
    fn motor_guncellemesi_yalnizca_ise_yarayacaksa_onerilir() {
        assert!(TURKCE.hata(HataTuru::MotorEski).contains("güncelle"));
        for tur in [HataTuru::Diger, HataTuru::SiteHatasi, HataTuru::Ag] {
            assert!(!TURKCE.hata(tur).contains("motor"), "{tur:?}");
            assert!(!INGILIZCE.hata(tur).contains("engine"), "{tur:?}");
        }
    }

    #[test]
    fn altyazi_adlari() {
        assert_eq!(TURKCE.dil_adi("tr"), "Türkçe");
        assert_eq!(INGILIZCE.dil_adi("en-orig"), "English (automatic)");
        assert_eq!(TURKCE.dil_adi("en-GB"), "İngilizce (GB)");
        assert_eq!(TURKCE.dil_adi("xx"), "xx");
    }
}
