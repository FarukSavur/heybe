<div align="center">

<img src="simge/io.heybe.Heybe.svg" width="112" alt="Heybe icon">

# Heybe

**Video and audio downloader for Zorin OS and other GNOME desktops.**

Paste a link, pick a quality, download. Built with Rust, GTK4 and libadwaita.

English | [Türkçe](README.tr.md)

<img src="docs/ekran-en.png" width="640" alt="The Heybe window: a pasted link, the video's title and thumbnail, and the quality and format options">

</div>

Works with YouTube, Instagram, TikTok, X, Facebook and the other sites supported
by [yt-dlp](https://github.com/yt-dlp/yt-dlp). *Heybe* is Turkish for "saddlebag".

## Features

- **Video** as MP4 or MKV, in every resolution the link offers, with approximate sizes.
- **Audio** as MP3 (128–320 kbps), M4A, Opus or WAV. Cover art is embedded, except in WAV.
- **Several links, playlists and albums** at once. You choose which items to download.
- **Clips**: downloads only the time range you give.
- **Fit to size**: shrinks a video to 10, 16, 25, 50 or 100 MB for sharing.
- **Subtitles** embedded in the video.
- **Sponsor segments** inside YouTube videos can be removed (SponsorBlock).
- **Pause, resume and retry**. The list survives a restart.
- Suggests links from your clipboard and accepts drag and drop.
- **Turkish and English** interface. It follows your system language, and you can
  change it in Settings.

## Requirements

| | |
|---|---|
| Libraries | GTK 4.14 or newer, libadwaita 1.5 or newer |
| Tools | `ffmpeg`, `curl` |
| Build tools | Rust 1.92 or newer, a C compiler |
| Processor | x86_64 or aarch64 |
| Optional | Deno, Node.js or Bun, for YouTube's full list of resolutions |

## Install

**The easy way:** install [Farika](https://github.com/FarukSavur/farika), then click *Install*
next to Heybe. It also keeps Heybe up to date. No compiling needed.

### Build from source

1. Install the packages:

   ```bash
   sudo apt install git ffmpeg curl build-essential pkg-config libgtk-4-dev libadwaita-1-dev
   ```

2. Install Rust from [rustup.rs](https://rustup.rs) if you do not have it.

3. Build and install Heybe. Do not use `sudo` here, it installs for your user only:

   ```bash
   git clone https://github.com/FarukSavur/heybe.git
   cd heybe
   ./kur.sh
   ```

Then open Heybe from the app menu. The installer also downloads yt-dlp from its
GitHub releases and verifies its checksum.

### Update

```bash
git pull
./kur.sh
```

### Uninstall

```bash
./kaldir.sh
```

Your downloads, list and settings are kept.

## Good to know

- **A site stopped working?** Update the download engine in Settings first.
- **Videos that need a login:** you can choose a browser in Settings. Its cookies
  are then read and sent to the link's site. This is off by default.
- DRM-protected videos and live streams are not supported.
- Files are saved to a `Heybe` folder inside your downloads folder. You can change
  this in Settings.

> [!IMPORTANT]
> Only download content you have the right to download. Copyright law and each
> site's terms apply.

## Development

```bash
cargo test
```

These tests download from real sites:

```bash
HEYBE_MOTOR=~/.local/share/heybe/yt-dlp cargo test --test gercek_siteler -- --ignored
```

Interface texts live in `src/dil.rs`, with Turkish and English side by side. The
code and its comments are in Turkish. Bug reports and pull requests are welcome in
the [issue tracker](https://github.com/FarukSavur/heybe/issues).

## License

[MIT](LICENSE)
