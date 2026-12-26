//! Metinden bağlantı ayıklama ve platform tanıma.

/// Metindeki http(s) bağlantılarını sırayla ve yinelemeden verir.
pub fn ayikla(metin: &str) -> Vec<String> {
    let mut sonuc: Vec<String> = Vec::new();
    for parca in metin.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"')) {
        let Some(bas) = parca.find("https://").or_else(|| parca.find("http://")) else {
            continue;
        };
        let url = parca[bas..].trim_end_matches(['.', ',', ';', ')', ']', '\'', '!']);
        if alan_adi(url).is_some_and(|a| a.contains('.')) && !sonuc.iter().any(|s| s == url) {
            sonuc.push(url.to_owned());
        }
    }
    sonuc
}

/// Kullanıcının kutuya yazdığını çözer: başında `https://` olmayan adresleri de kabul eder.
pub fn girdiden(metin: &str) -> Vec<String> {
    let bulunan = ayikla(metin);
    if !bulunan.is_empty() {
        return bulunan;
    }
    let metin = metin.trim();
    if metin.contains('/') && !metin.contains("://") && !metin.contains(char::is_whitespace) {
        return ayikla(&format!("https://{metin}"));
    }
    Vec::new()
}

/// Küçük harfli alan adı; kullanıcı bilgisi ve kapı numarası çıkarılmış.
pub fn alan_adi(url: &str) -> Option<String> {
    let kalan = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let yetki = kalan.split(['/', '?', '#']).next()?;
    let konak = yetki.rsplit('@').next()?.split(':').next()?;
    let konak = konak.to_ascii_lowercase();
    let konak = konak.strip_prefix("www.").unwrap_or(&konak);
    (!konak.is_empty()).then(|| konak.to_owned())
}

const PLATFORMLAR: &[(&str, &[&str])] = &[
    (
        "YouTube",
        &["youtube.com", "youtu.be", "youtube-nocookie.com"],
    ),
    ("Instagram", &["instagram.com"]),
    ("TikTok", &["tiktok.com"]),
    ("X", &["x.com", "twitter.com", "t.co"]),
    ("Facebook", &["facebook.com", "fb.watch"]),
    ("Dailymotion", &["dailymotion.com", "dai.ly"]),
    ("Vimeo", &["vimeo.com"]),
    ("Twitch", &["twitch.tv"]),
    ("SoundCloud", &["soundcloud.com"]),
    ("Reddit", &["reddit.com", "redd.it"]),
    ("Pinterest", &["pinterest.com", "pin.it"]),
];

fn konak_uyar(konak: &str, alan: &str) -> bool {
    konak == alan
        || konak
            .strip_suffix(alan)
            .is_some_and(|onek| onek.ends_with('.'))
}

/// Bilinen platformun adı.
pub fn bilinen_platform(url: &str) -> Option<&'static str> {
    let konak = alan_adi(url)?;
    PLATFORMLAR
        .iter()
        .find(|(_, alanlar)| alanlar.iter().any(|a| konak_uyar(&konak, a)))
        .map(|(ad, _)| *ad)
}

/// Platform adı; tanınmıyorsa alan adı.
pub fn platform(url: &str) -> String {
    bilinen_platform(url)
        .map(str::to_owned)
        .or_else(|| alan_adi(url))
        .unwrap_or_default()
}

/// Hem video hem liste gösteren YouTube bağlantısından listenin adresini çıkarır.
pub fn liste_adresi(url: &str) -> Option<String> {
    if bilinen_platform(url) != Some("YouTube") {
        return None;
    }
    let sorgu = url.split_once('?')?.1.split('#').next()?;
    let deger = |ad: &str| {
        sorgu
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(a, _)| *a == ad)
            .map(|(_, d)| d)
    };
    let tek_video = deger("v").is_some() || alan_adi(url)? == "youtu.be";
    let liste = deger("list")?;
    let gecerli = liste
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (tek_video && gecerli && !liste.is_empty())
        .then(|| format!("https://www.youtube.com/playlist?list={liste}"))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn metinden_baglantilari_ayiklar() {
        let m = "Şuna bak: https://youtu.be/abc, (https://x.com/a/status/1). \nhttps://youtu.be/abc ftp://a.b/c";
        assert_eq!(
            ayikla(m),
            ["https://youtu.be/abc", "https://x.com/a/status/1"]
        );
        assert!(ayikla("düz metin http:// https://yerel").is_empty());
    }

    #[test]
    fn onsuz_adresi_kabul_eder() {
        assert_eq!(girdiden(" youtu.be/abc "), ["https://youtu.be/abc"]);
        assert!(girdiden("merhaba dünya").is_empty());
        assert!(girdiden("file:///etc/passwd").is_empty());
        assert!(girdiden("--exec/foo").is_empty());
    }

    #[test]
    fn platformu_tanir() {
        assert_eq!(platform("https://m.youtube.com/watch?v=1"), "YouTube");
        assert_eq!(platform("https://vm.tiktok.com/x"), "TikTok");
        assert_eq!(platform("https://www.instagram.com/reel/1/"), "Instagram");
        assert_eq!(platform("https://netflix.com/x"), "netflix.com");
        assert_eq!(platform("https://x.com@kotu.org/a"), "kotu.org");
    }

    #[test]
    fn liste_adresini_bulur() {
        assert_eq!(
            liste_adresi("https://www.youtube.com/watch?v=a&list=PL1_x-").as_deref(),
            Some("https://www.youtube.com/playlist?list=PL1_x-")
        );
        assert!(liste_adresi("https://youtu.be/a?list=PL1").is_some());
        assert_eq!(
            liste_adresi("https://www.youtube.com/playlist?list=PL1"),
            None
        );
        assert_eq!(liste_adresi("https://vimeo.com/1?v=1&list=a"), None);
    }
}
