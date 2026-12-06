#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${1:-$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n 1)}"
VERSION="${VERSION#v}"
OUT_DIR="$ROOT_DIR/dist"
mkdir -p "$OUT_DIR"

BIN_APP="$ROOT_DIR/target/release/dictator-desktop"
BIN_CLI="$ROOT_DIR/target/release/dictator"
ICON_PNG="$ROOT_DIR/packaging/assets/dictator-desktop.png"
DESKTOP_FILE="$ROOT_DIR/packaging/linux/dictator-desktop.desktop"

test -x "$BIN_APP" || { echo "missing $BIN_APP (run cargo build --release --workspace first)"; exit 1; }
test -x "$BIN_CLI" || { echo "missing $BIN_CLI"; exit 1; }

TAR_STAGE="$OUT_DIR/stage-tar"
rm -rf "$TAR_STAGE"
PKG_TAR_NAME="dictator-desktop-v${VERSION}-linux-x86_64"
PKG_DIR="$TAR_STAGE/$PKG_TAR_NAME"
mkdir -p "$PKG_DIR"
install -m 755 "$BIN_APP" "$PKG_DIR/dictator-desktop"
install -m 755 "$BIN_CLI" "$PKG_DIR/dictator"
install -m 644 "$DESKTOP_FILE" "$PKG_DIR/dictator-desktop.desktop"
install -m 644 "$ICON_PNG" "$PKG_DIR/dictator-desktop.png"
install -m 644 "$ROOT_DIR/LICENSE" "$PKG_DIR/LICENSE"
install -m 644 "$ROOT_DIR/README.md" "$PKG_DIR/README.md"

cat > "$PKG_DIR/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX_BIN="${HOME}/.local/bin"
PREFIX_APPS="${HOME}/.local/share/applications"
PREFIX_ICON="${HOME}/.local/share/icons/hicolor/256x256/apps"
mkdir -p "$PREFIX_BIN" "$PREFIX_APPS" "$PREFIX_ICON"
install -m 755 "$HERE/dictator-desktop" "$PREFIX_BIN/dictator-desktop"
install -m 755 "$HERE/dictator" "$PREFIX_BIN/dictator"
install -m 644 "$HERE/dictator-desktop.png" "$PREFIX_ICON/dictator-desktop.png"
sed "s|^Exec=.*|Exec=$PREFIX_BIN/dictator-desktop|" "$HERE/dictator-desktop.desktop" > "$PREFIX_APPS/dictator-desktop.desktop"
chmod 644 "$PREFIX_APPS/dictator-desktop.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$PREFIX_APPS" || true
echo "Installed dictator-desktop and dictator into $PREFIX_BIN"
EOF
chmod 755 "$PKG_DIR/install.sh"

tar -C "$TAR_STAGE" -czf "$OUT_DIR/${PKG_TAR_NAME}.tar.gz" "$PKG_TAR_NAME"
rm -rf "$TAR_STAGE"
echo "Created $OUT_DIR/${PKG_TAR_NAME}.tar.gz"

if command -v dpkg-deb >/dev/null 2>&1; then
    DEB_STAGE="$OUT_DIR/stage-deb"
    rm -rf "$DEB_STAGE"
    mkdir -p "$DEB_STAGE/DEBIAN"
    mkdir -p "$DEB_STAGE/usr/bin"
    mkdir -p "$DEB_STAGE/usr/share/applications"
    mkdir -p "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps"
    mkdir -p "$DEB_STAGE/usr/share/doc/dictator-desktop"

    install -m 755 "$BIN_APP" "$DEB_STAGE/usr/bin/dictator-desktop"
    install -m 755 "$BIN_CLI" "$DEB_STAGE/usr/bin/dictator"
    install -m 644 "$DESKTOP_FILE" "$DEB_STAGE/usr/share/applications/dictator-desktop.desktop"
    install -m 644 "$ICON_PNG" "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps/dictator-desktop.png"
    install -m 644 "$ROOT_DIR/LICENSE" "$DEB_STAGE/usr/share/doc/dictator-desktop/copyright"

    cat > "$DEB_STAGE/DEBIAN/control" <<EOF
Package: dictator-desktop
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Arean-Max <arean-max@users.noreply.github.com>
Depends: libc6 (>= 2.31), libgl1, libx11-6
Recommends: pulseaudio-utils, wl-clipboard | xclip, bubblewrap
Description: Local-first AI assistant, voice dictation, and sandbox desktop app
 Lightweight native Rust desktop client with offline Whisper voice dictation,
 SecretVault credential encryption, localhost LLM proxy, Telegram remote bot,
 SQLite memory, and isolated sandbox execution.
EOF
    chmod 644 "$DEB_STAGE/DEBIAN/control"

    DEB_OUT="$OUT_DIR/dictator-desktop_${VERSION}_amd64.deb"
    dpkg-deb --build --root-owner-group "$DEB_STAGE" "$DEB_OUT"
    rm -rf "$DEB_STAGE"
    echo "Created $DEB_OUT"
fi
