#!/usr/bin/env bash
# Heybe'yi yalnızca bu kullanıcı için kurar. Yeniden çalıştırmak güvenlidir.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

# İletileri sistem dilinde yazar: ileti "Türkçe" "English"
ileti() {
    case "${LANGUAGE:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" in
    tr | tr_* | tr:*) echo "$1" ;;
    *) echo "$2" ;;
    esac
}

program="$HOME/.local/bin/heybe"
veri="${XDG_DATA_HOME:-$HOME/.local/share}"
motor="$veri/heybe/yt-dlp"

if ! command -v ffmpeg >/dev/null || ! command -v ffprobe >/dev/null; then
    ileti "Önce ffmpeg gerekli: sudo apt install ffmpeg" "ffmpeg is required first: sudo apt install ffmpeg"
    exit 1
fi

if [ ! -x "$motor" ]; then
    case "$(uname -m)" in
    x86_64) dosya=yt-dlp_linux ;;
    aarch64) dosya=yt-dlp_linux_aarch64 ;;
    *)
        ileti "Bu işlemci için hazır yt-dlp yok." "There is no prebuilt yt-dlp for this processor."
        exit 1
        ;;
    esac
    ileti "İndirme motoru (yt-dlp) indiriliyor…" "Downloading the engine (yt-dlp)…"
    adres="https://github.com/yt-dlp/yt-dlp/releases/latest/download"
    gecici="$(mktemp -d)"
    trap 'rm -rf "$gecici"' EXIT
    curl -fsSL --retry 3 -o "$gecici/$dosya" "$adres/$dosya"
    curl -fsSL --retry 3 -o "$gecici/ozetler" "$adres/SHA2-256SUMS"
    # Dosya, yayımlanan özetle uyuşmuyorsa kurulum durur.
    (cd "$gecici" && grep " $dosya\$" ozetler | sha256sum -c --status -) || {
        ileti "İndirilen motor doğrulanamadı." "The downloaded engine failed verification."
        exit 1
    }
    install -D -m 755 "$gecici/$dosya" "$motor"
fi

surum="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
# Hazır paketten kurulurken derleme yapılmaz.
if [ -x hazir/heybe ]; then
    kaynak=hazir/heybe
else
    ileti "Derleniyor…" "Building…"
    cargo build --release --locked
    kaynak=target/release/heybe
fi

install -D -m 755 "$kaynak" "$program"
install -D -m 644 simge/io.heybe.Heybe.svg "$veri/icons/hicolor/scalable/apps/io.heybe.Heybe.svg"
# Masaüstü, klasörün tarihi değişince ikonları yeniden okur.
touch "$veri/icons/hicolor"

mkdir -p "$veri/applications"
cat >"$veri/applications/io.heybe.Heybe.desktop" <<MASAUSTU
[Desktop Entry]
Type=Application
Name=Heybe
GenericName=Video Downloader
GenericName[tr]=Video İndirici
Comment=Download video and audio from many sites
Comment[tr]=Birçok siteden video ve ses indir
Exec="$program" %U
Icon=io.heybe.Heybe
Categories=AudioVideo;GTK;
Keywords=video;download;youtube;instagram;tiktok;mp3;mp4;
Keywords[tr]=video;indir;youtube;instagram;tiktok;mp3;mp4;
StartupWMClass=io.heybe.Heybe
X-Farika-Version=$surum
MASAUSTU

ileti "Kuruldu. Uygulama menüsünden Heybe'yi aç." "Installed. Open Heybe from the app menu."
if pgrep -u "$UID" -x heybe >/dev/null; then
    ileti "Açık olan Heybe eski sürüm; kapatıp yeniden aç." "The running Heybe is the old version; close and reopen it."
fi
