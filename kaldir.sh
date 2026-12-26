#!/usr/bin/env bash
# Heybe'yi ve indirme motorunu kaldırır. İndirilen dosyalara, listeye ve ayarlara dokunmaz.
set -euo pipefail

# İletileri sistem dilinde yazar: ileti "Türkçe" "English"
ileti() {
    case "${LANGUAGE:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" in
    tr | tr_* | tr:*) echo "$1" ;;
    *) echo "$2" ;;
    esac
}

veri="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -f "$HOME/.local/bin/heybe" "$veri/heybe/yt-dlp" \
    "$veri/applications/io.heybe.Heybe.desktop" \
    "$veri/icons/hicolor/scalable/apps/io.heybe.Heybe.svg"

ileti "Kaldırıldı. İndirdiklerin ve listen duruyor." "Removed. Your downloads and list are kept."
