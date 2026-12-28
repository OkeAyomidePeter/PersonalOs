#!/usr/bin/env sh
set -eu

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BINARY="$REPO_ROOT/target/release/personal-os"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$REPO_ROOT/Cargo.toml" | head -n 1)"
ARCH="$(dpkg --print-architecture)"
OUT_DIR="$REPO_ROOT/dist"
PKG_NAME="personal-os_${VERSION}_${ARCH}"
STAGE="$OUT_DIR/$PKG_NAME"
DEB_PATH="$OUT_DIR/${PKG_NAME}.deb"

if [ ! -x "$BINARY" ]; then
    echo "Release binary not found: $BINARY" >&2
    echo "Run: cargo build --release --offline" >&2
    exit 1
fi

rm -rf "$STAGE" "$DEB_PATH"
mkdir -p \
    "$STAGE/DEBIAN" \
    "$STAGE/usr/bin" \
    "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/icons/hicolor/256x256/apps" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps" \
    "$STAGE/usr/share/doc/personal-os"

install -m 0755 "$BINARY" "$STAGE/usr/bin/personal-os"
install -m 0644 "$REPO_ROOT/assets/desktop/personal-os.desktop" \
    "$STAGE/usr/share/applications/personal-os.desktop"
install -m 0644 "$REPO_ROOT/assets/icons/personal-os.png" \
    "$STAGE/usr/share/icons/hicolor/256x256/apps/personal-os.png"
install -m 0644 "$REPO_ROOT/assets/icons/personal-os.svg" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps/personal-os.svg"
install -m 0644 "$REPO_ROOT/assets/fonts/Atkinson_Hyperlegible/OFL.txt" \
    "$STAGE/usr/share/doc/personal-os/OFL-Atkinson-Hyperlegible.txt"
install -m 0644 "$REPO_ROOT/assets/fonts/Atkinson_Hyperlegible,Pixelify_Sans/Pixelify_Sans/OFL.txt" \
    "$STAGE/usr/share/doc/personal-os/OFL-Pixelify-Sans.txt"

INSTALLED_SIZE="$(du -sk "$STAGE/usr" | cut -f1)"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: personal-os
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_SIZE}
Maintainer: OkeAyomidePeter
Depends: libc6, libgcc-s1, libx11-6, libxcb1, libxkbcommon0, libwayland-client0, libgl1, xdg-desktop-portal
Description: A private, local-first personal development instrument
 Local SQLite-backed desktop application for tracking attributes, skills,
 knowledge, methods, assessments, projects, engagement sessions, and
 encrypted backups. User data lives in ~/.personal_os and is preserved
 on upgrade and uninstall.
EOF

dpkg-deb --build --root-owner-group "$STAGE" "$DEB_PATH"
rm -rf "$STAGE"
echo "Built: $DEB_PATH"
