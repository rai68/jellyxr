#!/bin/sh
# Download and install the latest JellyXR release on a Steam Frame (or another ARM64 Linux with
# GTK 4.12+). Everything goes into your home folder; no root, nothing system-wide.
#
#   curl -fsSL https://raw.githubusercontent.com/rai68/jellyxr/main/scripts/get-jellyxr.sh | sh
#
# Options (after "sh -s --" when piping):
#   --version X.Y.Z   install that release instead of the latest
#   --no-mpv          don't install mpv from Flathub
#   --uninstall       remove JellyXR (keeps your sign-in and settings)
#
# JELLYXR_TARBALL=/path/to/jellyxr-…tar.gz installs a local package instead of downloading.
set -eu
REPO="rai68/jellyxr"
VERSION=""
WITH_MPV=1
UNINSTALL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2#v}"; shift 2 ;;
    --no-mpv) WITH_MPV=0; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    *) echo "get-jellyxr: unknown option $1" >&2; exit 2 ;;
  esac
done

say() { printf '\033[1mjellyxr:\033[0m %s\n' "$*"; }
die() { printf 'jellyxr: %s\n' "$*" >&2; exit 1; }

if [ "$UNINSTALL" = 1 ]; then
  PREFIX="${PREFIX:-$HOME/.local}"
  rm -f "$PREFIX/bin/jellyxr" "$PREFIX/share/applications/jellyxr.desktop" \
        "$PREFIX/share/applications/jellyxr-player.desktop" \
        "$PREFIX/share/icons/hicolor/scalable/apps/io.github.jellyxr.svg" \
        "$PREFIX/share/icons/hicolor/256x256/apps/io.github.jellyxr.png" \
        "$PREFIX/share/icons/hicolor/64x64/apps/io.github.jellyxr.png"
  say "removed. Your sign-in and settings are still in ~/.config/jellyxr."
  exit 0
fi

ARCH=$(uname -m)
[ "$ARCH" = aarch64 ] || die "releases are built for ARM64 (aarch64) only; this is $ARCH. Build from source instead: see DEVELOPMENT.md"
command -v sha256sum >/dev/null || die "sha256sum is missing"

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

if [ -n "${JELLYXR_TARBALL:-}" ]; then
  TAR="$JELLYXR_TARBALL"
  say "installing local package $TAR"
else
  command -v curl >/dev/null || die "curl is missing"
  if [ -z "$VERSION" ]; then
    VERSION=$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
      | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -1)
    [ -n "$VERSION" ] || die "could not find the latest release of $REPO"
  fi
  NAME="jellyxr-$VERSION-linux-$ARCH.tar.gz"
  URL="https://github.com/$REPO/releases/download/v$VERSION/$NAME"
  say "downloading JellyXR $VERSION"
  curl -fL --progress-bar -o "$TMP/$NAME" "$URL" || die "download failed: $URL"
  curl -fsSL -o "$TMP/$NAME.sha256" "$URL.sha256" || die "checksum download failed"
  (cd "$TMP" && sha256sum -c "$NAME.sha256" >/dev/null) || die "checksum mismatch: the download is damaged"
  say "checksum OK"
  TAR="$TMP/$NAME"
fi

mkdir -p "$TMP/x"
tar -xzf "$TAR" -C "$TMP/x"
DIR=$(find "$TMP/x" -mindepth 1 -maxdepth 1 -type d -name 'jellyxr-*' | head -1)
[ -n "$DIR" ] && [ -x "$DIR/install.sh" ] || die "the package has no install.sh"
sh "$DIR/install.sh"

if [ "$WITH_MPV" = 1 ] && command -v flatpak >/dev/null; then
  if flatpak info --user io.mpv.Mpv >/dev/null 2>&1 || flatpak info io.mpv.Mpv >/dev/null 2>&1; then
    say "mpv is already installed"
  else
    say "installing mpv from Flathub for your user (JellyXR plays video through it)"
    flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
    flatpak install --user -y --noninteractive flathub io.mpv.Mpv
  fi
fi

say "done. Open JellyXR from your app menu, or run ${PREFIX:-$HOME/.local}/bin/jellyxr"
