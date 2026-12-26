# Heybe

Zorin OS ve diğer GNOME masaüstleri için video ve ses indirici. YouTube, Instagram, TikTok, X, Facebook ve [yt-dlp](https://github.com/yt-dlp/yt-dlp)'nin desteklediği diğer sitelerle çalışır. Rust ve GTK4 ile yazıldı. Arayüzü Türkçe ve İngilizcedir. *(English below.)*

![Heybe](docs/ekran.png)

## Özellikler

- MP4 veya MKV video; bağlantıda bulunan bütün çözünürlükler ve yaklaşık boyutları
- MP3 (128–320 kbps), M4A, Opus veya WAV ses; kapak resmi dosyaya eklenir (WAV dışında)
- Birden çok bağlantı, oynatma listesi ve albüm; istediklerini seçersin
- Kesit alma: yalnızca verdiğin aralık iner
- Boyuta sığdırma: videoyu 10, 16, 25, 50 veya 100 MB sınırına küçültür
- Altyazıyı videoya ekleme
- YouTube'da videonun içindeki reklam bölümlerini çıkarma (SponsorBlock)
- Durdurma, sürdürme, yeniden deneme; liste uygulama kapanınca da kalır
- Panodaki bağlantıyı önerme ve sürükle bırak

## Kurulum

Rust, `ffmpeg` ve GTK geliştirme paketleri gerekir:

```bash
sudo apt install ffmpeg curl build-essential libgtk-4-dev libadwaita-1-dev
```

```bash
./kur.sh
```

Betik yalnızca senin kullanıcına kurar. yt-dlp'yi GitHub sürümlerinden indirir ve özetini doğrular. YouTube'un bütün çözünürlükleri için Deno, Node.js veya Bun da kurulu olmalıdır. Kaldırmak için `./kaldir.sh`.

## Bilinmesi gerekenler

- Bir site bozulursa önce Ayarlar'dan indirme motorunu güncelle.
- Giriş isteyen videolar için Ayarlar'dan bir tarayıcı seçebilirsin. O tarayıcının çerezleri okunur ve bağlantının sitesine gönderilir. Varsayılan olarak kapalıdır.
- Kopya korumalı (DRM) ve canlı yayınlar indirilmez.
- Yalnızca indirme hakkın olan içeriği indir; sitelerin kuralları ve telif hakkı geçerlidir.

## Geliştirme

```bash
cargo test
```

Gerçek sitelerden indiren testler:

```bash
HEYBE_MOTOR=~/.local/share/heybe/yt-dlp cargo test --test gercek_siteler -- --ignored
```

---

# Heybe (English)

A video and audio downloader for Zorin OS and other GNOME desktops. It works with YouTube, Instagram, TikTok, X, Facebook and the other sites supported by yt-dlp. Written in Rust and GTK4, with a Turkish and English interface.

- MP4 or MKV video in every available resolution, with approximate sizes
- MP3, M4A, Opus or WAV audio
- Several links, playlists and albums at once
- Clips, embedded subtitles, sponsor segment removal
- Fit to size: shrinks a video to 10, 16, 25, 50 or 100 MB
- Pause, resume and retry; the list survives a restart

Install the packages above, then run `./kur.sh`. Run `./kaldir.sh` to uninstall. For YouTube's full list of resolutions you also need Deno, Node.js or Bun. If a site stops working, update the engine in Settings. DRM-protected and live streams aren't supported. Only download content you have the right to download.

## Lisans / License

MIT
