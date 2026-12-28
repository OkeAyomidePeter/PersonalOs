#!/usr/bin/env sh
set -eu

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$REPO_ROOT/dist"
APT_DIR="$DIST_DIR/apt-repo"
ARCH="${APT_ARCH:-$(dpkg --print-architecture)}"
KEY_ID="${GPG_KEY_ID:-}"

if [ -z "$KEY_ID" ]; then
    echo "Set GPG_KEY_ID to your GPG key ID or email (see: gpg --list-secret-keys)." >&2
    exit 1
fi

set -- "$DIST_DIR"/*.deb
if [ ! -f "$1" ]; then
    echo "No .deb packages found in $DIST_DIR. Run ./scripts/build-deb.sh first." >&2
    exit 1
fi

BIN_REL="dists/stable/main/binary-${ARCH}"
rm -rf "$APT_DIR"
mkdir -p "$APT_DIR/pool/main" "$APT_DIR/$BIN_REL"

for deb in "$DIST_DIR"/*.deb; do
    cp -f "$deb" "$APT_DIR/pool/main/"
done

(
    cd "$APT_DIR"
    dpkg-scanpackages --arch "$ARCH" pool/main > "$BIN_REL/Packages"
    gzip -9c "$BIN_REL/Packages" > "$BIN_REL/Packages.gz"

    apt-ftparchive \
        -o "APT::FTPArchive::Release::Origin=Personal OS" \
        -o "APT::FTPArchive::Release::Label=Personal OS" \
        -o "APT::FTPArchive::Release::Suite=stable" \
        -o "APT::FTPArchive::Release::Codename=stable" \
        -o "APT::FTPArchive::Release::Architectures=$ARCH" \
        -o "APT::FTPArchive::Release::Components=main" \
        release dists/stable > dists/stable/Release

    gpg --batch --yes --default-key "$KEY_ID" --armor --detach-sign \
        -o dists/stable/Release.gpg dists/stable/Release
    gpg --batch --yes --default-key "$KEY_ID" --clearsign \
        -o dists/stable/InRelease dists/stable/Release
    gpg --batch --yes --export "$KEY_ID" > personal-os.gpg
)

echo "Built signed APT repository in: $APT_DIR"
