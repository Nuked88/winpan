#!/usr/bin/env bash
# Builds every download format from a binary already compiled with
#   cargo zigbuild --release --target <arch>-unknown-linux-gnu.2.28
# Usage: packaging/build-packages.sh x86_64|aarch64 [appimagetool] [runtime-file]
# Output goes to dist/.
set -euo pipefail

ARCH=${1:?usage: build-packages.sh x86_64|aarch64 [appimagetool] [runtime-file]}
APPIMAGETOOL=${2:-appimagetool}
RUNTIME=${3:-}
TRIPLE="$ARCH-unknown-linux-gnu"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
BIN="target/$TRIPLE/release/winpan"
OUT=dist
mkdir -p "$OUT"

[ -x "$BIN" ] || { echo "missing $BIN: build it first" >&2; exit 1; }
# (The release profile strips the binary already.)
# The binary must not need a newer glibc than 2.28 (readelf reads any architecture).
MAX=$(readelf --dyn-syms -W "$BIN" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)
echo "glibc requirement: $MAX"
[ "$(printf '%s\nGLIBC_2.28\n' "$MAX" | sort -V | tail -1)" = "GLIBC_2.28" ]

# 1. Single executable, and the same in a tarball with icon and menu entry.
cp "$BIN" "$OUT/winpan-$VERSION-$ARCH-linux"
TARDIR="winpan-$VERSION-$ARCH-linux"
rm -rf "/tmp/$TARDIR" && mkdir -p "/tmp/$TARDIR"
cp "$BIN" assets/winpan.desktop assets/winpan.svg README.md "/tmp/$TARDIR/"
[ -f LICENSE ] && cp LICENSE "/tmp/$TARDIR/"
tar -C /tmp -czf "$OUT/$TARDIR.tar.gz" "$TARDIR"

# 2. Debian / Ubuntu / Mint package.
cargo deb --no-build --no-strip --target "$TRIPLE" --output "$OUT/"

# 3. Fedora / openSUSE / RHEL package.
cargo generate-rpm --target "$TRIPLE" --output "$OUT/"

# 4. AppImage: runs on double-click, nothing to install.
APPDIR=$(mktemp -d)/WinPan.AppDir
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/scalable/apps"
cp "$BIN" "$APPDIR/usr/bin/winpan"
cp assets/winpan.desktop "$APPDIR/winpan.desktop"
cp assets/winpan.desktop "$APPDIR/usr/share/applications/"
cp assets/winpan.svg "$APPDIR/winpan.svg"
cp assets/winpan.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/winpan" "$@"
RUN
chmod +x "$APPDIR/AppRun"
RUNTIME_ARG=()
[ -n "$RUNTIME" ] && RUNTIME_ARG=(--runtime-file "$RUNTIME")
ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" --no-appstream "${RUNTIME_ARG[@]}" \
  "$APPDIR" "$OUT/WinPan-$VERSION-$ARCH.AppImage"

ls -la "$OUT"
