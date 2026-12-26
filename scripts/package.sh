#!/bin/sh
# Build a release package: dist/jellyxr-<version>-linux-<arch>.tar.gz and a .sha256 next to it.
# Used by .github/workflows/ci.yml; also runs locally (needs the same build tools as install.sh).
#
#   scripts/package.sh            build with cargo, then package
#   scripts/package.sh --no-build package the existing target/release/jellyxr
set -eu
cd "$(dirname "$0")/.."
[ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=$(uname -m)
NAME="jellyxr-$VERSION-linux-$ARCH"

[ "${1:-}" = "--no-build" ] || cargo build --release --locked

rm -rf "dist/$NAME" "dist/$NAME.tar.gz" "dist/$NAME.tar.gz.sha256"
mkdir -p "dist/$NAME/data"
install -m755 target/release/jellyxr install.sh "dist/$NAME/"
install -m644 LICENSE README.md "dist/$NAME/"
install -m644 data/io.github.jellyxr.svg data/io.github.jellyxr.png data/io.github.jellyxr-64.png \
    data/jellyxr.desktop.in data/jellyxr-player.desktop.in "dist/$NAME/data/"

# reproducible-ish: fixed owner and file order
tar -C dist --owner=0 --group=0 --numeric-owner --sort=name -czf "dist/$NAME.tar.gz" "$NAME"
(cd dist && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
rm -rf "dist/$NAME"
echo "dist/$NAME.tar.gz"
