#!/bin/sh
# Build JellyXR and install it for the current user (no root needed).
set -eu
cd "$(dirname "$0")"
PREFIX="${PREFIX:-$HOME/.local}"
BINDIR="$PREFIX/bin"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons/hicolor"

[ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"
cargo build --release

install -Dm755 target/release/jellyxr "$BINDIR/jellyxr"
install -Dm644 data/io.github.jellyxr.svg "$ICONS/scalable/apps/io.github.jellyxr.svg"
install -Dm644 data/io.github.jellyxr.png "$ICONS/256x256/apps/io.github.jellyxr.png"
install -Dm644 data/io.github.jellyxr-64.png "$ICONS/64x64/apps/io.github.jellyxr.png"
mkdir -p "$APPS"
sed "s|@BINDIR@|$BINDIR|" data/jellyxr.desktop.in > "$APPS/jellyxr.desktop"
sed "s|@BINDIR@|$BINDIR|" data/jellyxr-player.desktop.in > "$APPS/jellyxr-player.desktop"
chmod 644 "$APPS/jellyxr.desktop" "$APPS/jellyxr-player.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -f -t "$ICONS" 2>/dev/null || true

if ! flatpak info --user io.mpv.Mpv >/dev/null 2>&1 && ! flatpak info io.mpv.Mpv >/dev/null 2>&1; then
  echo "Note: playback needs mpv from Flathub:  flatpak install --user flathub io.mpv.Mpv"
fi
echo "Installed $BINDIR/jellyxr and $APPS/jellyxr.desktop"
