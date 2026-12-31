//! İndirme motorunun hata çıktısını anlaşılır türlere ayırır.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HataTuru {
    GirisGerek,
    Engelli,
    Bulunamadi,
    VideoYok,
    Desteklenmiyor,
    Korumali,
    Canli,
    Ag,
    Disk,
    CokUzun,
    MotorYok,
    /// Site isteği geri çevirdi; aynı istek az sonra çoğu kez geçer.
    SiteHatasi,
    /// Site bu ağdan çok istek aldığını söylüyor; hemen denemek işi uzatır.
    CokIstek,
    /// Motor sitenin yeni hâlini okuyamıyor.
    MotorEski,
    Diger,
}

impl HataTuru {
    /// Hiçbir şey değişmeden az sonra geçebilecek hata mı?
    pub fn gecici(self) -> bool {
        matches!(self, Self::Ag | Self::SiteHatasi)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hata {
    pub tur: HataTuru,
    /// Motorun özgün iletisi.
    pub ayrinti: String,
}

impl Hata {
    pub fn yeni(tur: HataTuru, ayrinti: impl Into<String>) -> Self {
        Self {
            tur,
            ayrinti: ayrinti.into(),
        }
    }
}

impl From<std::io::Error> for Hata {
    fn from(h: std::io::Error) -> Self {
        let tur = match h.kind() {
            std::io::ErrorKind::StorageFull => HataTuru::Disk,
            _ => HataTuru::Diger,
        };
        Self::yeni(tur, h.to_string())
    }
}

/// Sıra önemlidir: özgül kalıplar geneldekilerden önce gelir.
const KALIPLAR: &[(HataTuru, &[&str])] = &[
    (HataTuru::Disk, &["no space left"]),
    (HataTuru::Korumali, &["drm"]),
    (
        HataTuru::Engelli,
        &[
            "ip address is blocked",
            "in your country",
            "geo restrict",
            "geo-restrict",
            "from your location",
        ],
    ),
    (
        HataTuru::GirisGerek,
        &[
            "logged-in",
            "logged in",
            "log in",
            "login",
            "sign in",
            "--cookies",
            "private",
            "confirm your age",
            "empty media response",
        ],
    ),
    (
        HataTuru::VideoYok,
        &[
            "no video could be found",
            "there is no video",
            "no video formats",
        ],
    ),
    (
        HataTuru::Desteklenmiyor,
        &["unsupported url", "is not a valid url"],
    ),
    (
        HataTuru::Ag,
        &[
            "name resolution",
            "name or service not known",
            "failed to resolve",
            "timed out",
            "network is unreachable",
            "connection refused",
            "connection reset",
            "connection aborted",
            "remote end closed",
            "unexpected_eof",
            "incompleteread",
            "more expected",
        ],
    ),
    (
        HataTuru::CokIstek,
        &["http error 429", "too many requests", "rate-limited"],
    ),
    (
        HataTuru::SiteHatasi,
        &[
            "http error 403",
            "http error 5",
            "did not get any data blocks",
        ],
    ),
    (
        HataTuru::Bulunamadi,
        &[
            "unavailable",
            "not available",
            "removed",
            "does not exist",
            "http error 404",
            "http error 410",
            "terminated",
        ],
    ),
    (
        HataTuru::MotorEski,
        &["unable to extract", "please report this issue"],
    ),
];

/// Motorun standart hata çıktısından hatayı çıkarır.
pub fn siniflandir(cikti: &str) -> Hata {
    let satir = cikti
        .lines()
        .rfind(|s| s.starts_with("ERROR:"))
        .or_else(|| cikti.lines().rfind(|s| !s.trim().is_empty()))
        .unwrap_or("")
        .trim();
    let ayrinti = satir.strip_prefix("ERROR:").unwrap_or(satir).trim();
    let kucuk = ayrinti.to_lowercase();
    let tur = KALIPLAR
        .iter()
        .find(|(_, kaliplar)| kaliplar.iter().any(|k| kucuk.contains(k)))
        .map_or(HataTuru::Diger, |(tur, _)| *tur);
    Hata::yeni(tur, ayrinti)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn gercek_iletileri_siniflandirir() {
        let ornekler = [
            (
                "ERROR: [vimeo] 1: The web client only works when logged-in. Use --cookies",
                HataTuru::GirisGerek,
            ),
            (
                "ERROR: [TikTok] 1: Your IP address is blocked from accessing this post",
                HataTuru::Engelli,
            ),
            (
                "ERROR: [twitter] 1: No video could be found in this tweet",
                HataTuru::VideoYok,
            ),
            (
                "ERROR: [youtube] a: Video unavailable",
                HataTuru::Bulunamadi,
            ),
            (
                "ERROR: Unsupported URL: https://example.com",
                HataTuru::Desteklenmiyor,
            ),
            (
                "ERROR: x: Unable to download webpage: Failed to resolve 'a.b' (caused by)",
                HataTuru::Ag,
            ),
            (
                "ERROR: unable to download video data: HTTP Error 403: Forbidden",
                HataTuru::SiteHatasi,
            ),
            (
                "ERROR: x: HTTP Error 503: Service Unavailable",
                HataTuru::SiteHatasi,
            ),
            (
                "ERROR: x: HTTP Error 429: Too Many Requests",
                HataTuru::CokIstek,
            ),
            (
                "ERROR: ('Connection aborted.', RemoteDisconnected('Remote end closed connection without response'))",
                HataTuru::Ag,
            ),
            (
                "ERROR: [x] 1: Unable to extract title; please report this issue on  https://github.com/yt-dlp/yt-dlp/issues . Confirm you are on the latest version using  yt-dlp -U",
                HataTuru::MotorEski,
            ),
            ("ERROR: bambaşka", HataTuru::Diger),
        ];
        for (ileti, tur) in ornekler {
            assert_eq!(siniflandir(ileti).tur, tur, "{ileti}");
        }
    }

    #[test]
    fn yalnizca_kendiliginden_gecebilecek_hatalar_gecicidir() {
        use HataTuru::*;
        assert!(SiteHatasi.gecici() && Ag.gecici());
        for tur in [
            GirisGerek, Engelli, Bulunamadi, VideoYok, Korumali, Disk, CokIstek, MotorEski, Diger,
        ] {
            assert!(!tur.gecici(), "{tur:?}");
        }
    }

    #[test]
    fn uyarilari_atlar() {
        let h = siniflandir("WARNING: login\nERROR: [a] Video unavailable\nWARNING: son\n");
        assert_eq!(h, Hata::yeni(HataTuru::Bulunamadi, "[a] Video unavailable"));
        assert_eq!(siniflandir("").tur, HataTuru::Diger);
    }
}
