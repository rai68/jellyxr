#!/bin/sh
# Install JellyXR for the current user (no root needed).
#
#   ./install.sh               from the source tree: build with cargo, then install
#                              from a release package: install the included binary
#   ./install.sh --uninstall   remove the app, its menu entries and icons
#                              (keeps your sign-in, settings and poster cache)
#
# PREFIX (default ~/.local) changes where it goes.
set -eu
cd "$(dirname "$0")"
PREFIX="${PREFIX:-$HOME/.local}"
BINDIR="$PREFIX/bin"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons/hicolor"

refresh() {
  command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -f -t "$ICONS" 2>/dev/null || true
}

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$BINDIR/jellyxr" "$APPS/jellyxr.desktop" "$APPS/jellyxr-player.desktop" \
        "$ICONS/scalable/apps/io.github.jellyxr.svg" "$ICONS/256x256/apps/io.github.jellyxr.png" \
        "$ICONS/64x64/apps/io.github.jellyxr.png"
  refresh
  echo "JellyXR removed. Your sign-in and settings are still in ~/.config/jellyxr (delete it to forget them)."
  exit 0
fi

if [ -f Cargo.toml ]; then
  [ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"
  cargo build --release
  BIN=target/release/jellyxr
elif [ -x ./jellyxr ]; then
  BIN=./jellyxr    # release package: prebuilt binary
else
  echo "install.sh: no Cargo.toml and no prebuilt ./jellyxr here" >&2
  exit 1
fi

install -Dm755 "$BIN" "$BINDIR/jellyxr"
install -Dm644 data/io.github.jellyxr.svg "$ICONS/scalable/apps/io.github.jellyxr.svg"
install -Dm644 data/io.github.jellyxr.png "$ICONS/256x256/apps/io.github.jellyxr.png"
install -Dm644 data/io.github.jellyxr-64.png "$ICONS/64x64/apps/io.github.jellyxr.png"
mkdir -p "$APPS"
sed "s|@BINDIR@|$BINDIR|" data/jellyxr.desktop.in > "$APPS/jellyxr.desktop"
sed "s|@BINDIR@|$BINDIR|" data/jellyxr-player.desktop.in > "$APPS/jellyxr-player.desktop"
chmod 644 "$APPS/jellyxr.desktop" "$APPS/jellyxr-player.desktop"
refresh

if ! flatpak info --user io.mpv.Mpv >/dev/null 2>&1 && ! flatpak info io.mpv.Mpv >/dev/null 2>&1; then
  echo "Note: playback needs mpv from Flathub:  flatpak install --user flathub io.mpv.Mpv"
fi
echo "Installed $BINDIR/jellyxr and $APPS/jellyxr.desktop"
