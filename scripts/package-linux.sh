#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target="${1:-x86_64-unknown-linux-gnu}"
if [[ "$target" != x86_64-unknown-linux-gnu ]]; then
    echo "Unsupported Linux target: $target" >&2
    exit 1
fi

stage="dist/linux/FluoDex"
archive="dist/FluoDex-Linux-x64.tar.gz"
binary="${CARGO_TARGET_DIR:-target}/$target/release/fluodex"

test -x "$binary"
rm -rf "$stage"
mkdir -p "$stage/licenses"
install -m 755 "$binary" "$stage/FluoDex"
cp assets/app.png "$stage/"
cp assets/MAP_DATA_ATTRIBUTION.md assets/NATURAL_EARTH_LICENSE.txt LICENSE "$stage/"
cp assets/licenses/* "$stage/licenses/"

cat > "$stage/README-Linux.txt" <<'README'
FluoDex — Linux x64

Extract the entire archive, open a terminal in the FluoDex directory and run:
    ./FluoDex

This native x86-64 executable is built on Ubuntu 22.04 and intended for
compatible 64-bit Linux desktop systems with glibc 2.35 or newer.
It is not a statically linked binary, AppImage or system-wide installer.

The application uses a graphical desktop session (X11 or Wayland), OpenGL,
XKB, and desktop file dialogs. If your Ubuntu/Debian installation is
missing runtime packages, install the appropriate packages, for example:
    sudo apt install libgl1 libegl1 libxkbcommon0 libxkbcommon-x11-0 xdg-desktop-portal

The desktop portal also needs a backend for your desktop environment.
Keep collection data and photos outside this extracted app directory.
README

tar -czf "$archive" -C dist/linux FluoDex
test -s "$archive"
tar -tzf "$archive"
