<div align="center">

<img src="simge/io.heybe.Heybe.svg" width="112" alt="Heybe ikonu">

# Heybe

**Zorin OS ve diğer GNOME masaüstleri için video ve ses indirici.**

Bağlantıyı yapıştır, kaliteyi seç, indir. Rust, GTK4 ve libadwaita ile yazıldı.

[English](README.md) | Türkçe

<img src="docs/ekran.png" width="640" alt="Heybe penceresi: yapıştırılmış bağlantı, videonun başlığı ve resmi, kalite ve biçim seçenekleri">

</div>

YouTube, Instagram, TikTok, X, Facebook ve
[yt-dlp](https://github.com/yt-dlp/yt-dlp)'nin desteklediği diğer sitelerle çalışır.

## Özellikler

- **Video:** MP4 veya MKV. Bağlantıda bulunan bütün çözünürlükler, yaklaşık boyutlarıyla.
- **Ses:** MP3 (128–320 kbps), M4A, Opus veya WAV. Kapak resmi dosyaya eklenir (WAV dışında).
- **Birden çok bağlantı, oynatma listesi ve albüm.** İstediklerini seçersin.
- **Kesit alma:** yalnızca verdiğin aralık iner.
- **Boyuta sığdırma:** videoyu paylaşmak için 10, 16, 25, 50 veya 100 MB sınırına küçültür.
- **Altyazıyı** videoya ekler.
- YouTube videolarının içindeki **reklam bölümlerini** çıkarabilir (SponsorBlock).
- **Durdurma, sürdürme, yeniden deneme.** Liste uygulama kapanınca da kalır.
- Panodaki bağlantıyı önerir, sürükle bırakı destekler.
- **Türkçe ve İngilizce** arayüz. Sistem dilini izler, Ayarlar'dan değiştirebilirsin.

## Gerekenler

| | |
|---|---|
| Kitaplıklar | GTK 4.14 veya yenisi, libadwaita 1.5 veya yenisi |
| Araçlar | `ffmpeg`, `curl` |
| Derleme araçları | Rust 1.92 veya yenisi, C derleyicisi |
| İşlemci | x86_64 veya aarch64 |
| İsteğe bağlı | YouTube'un bütün çözünürlükleri için Deno, Node.js veya Bun |

## Kurulum

**Kolay yol:** [Farika](https://github.com/FarukSavur/farika)'yı kur, Heybe kartındaki *Kur* düğmesine
tıkla. Güncellemeleri de o yapar, derleme gerekmez.

### Kaynaktan derleme

1. Paketleri kur:

   ```bash
   sudo apt install git ffmpeg curl build-essential pkg-config libgtk-4-dev libadwaita-1-dev
   ```

2. Rust yoksa [rustup.rs](https://rustup.rs) üzerinden kur.

3. Heybe'yi derle ve kur. Burada `sudo` kullanma, yalnızca senin kullanıcın için kurulur:

   ```bash
   git clone https://github.com/FarukSavur/heybe.git
   cd heybe
   ./kur.sh
   ```

Sonra uygulama menüsünden Heybe'yi aç. Kurulum betiği yt-dlp'yi de GitHub
sürümlerinden indirir ve özetini doğrular.

### Güncelleme

```bash
git pull
./kur.sh
```

### Kaldırma

```bash
./kaldir.sh
```

İndirdiklerin, listen ve ayarların kalır.

## Bilinmesi gerekenler

- **Bir site bozulursa** önce Ayarlar'dan indirme motorunu güncelle.
- **Giriş isteyen videolar** için Ayarlar'dan bir tarayıcı seçebilirsin. O tarayıcının
  çerezleri okunur ve bağlantının sitesine gönderilir. Varsayılan olarak kapalıdır.
- Kopya korumalı (DRM) videolar ve canlı yayınlar indirilmez.
- Dosyalar, indirilenler klasöründeki `Heybe` klasörüne kaydedilir. Ayarlar'dan
  değiştirebilirsin.

> [!IMPORTANT]
> Yalnızca indirme hakkın olan içeriği indir. Telif hakkı ve sitelerin kuralları geçerlidir.

## Geliştirme

```bash
cargo test
```

Şu testler gerçek sitelerden indirir:

```bash
HEYBE_MOTOR=~/.local/share/heybe/yt-dlp cargo test --test gercek_siteler -- --ignored
```

Arayüz metinleri `src/dil.rs` içinde, Türkçesi ve İngilizcesi yan yana durur. Hata
bildirimleri ve katkılar için
[issue sayfasını](https://github.com/FarukSavur/heybe/issues) kullanabilirsin.

## Lisans

[MIT](LICENSE)
