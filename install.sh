#!/bin/sh
# Installs or updates Desktop Cat on macOS, Linux, and Chromebook Linux (Crostini).
# Usage: curl -fsSL https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.sh | sh
set -eu

REPO="Wenzlhumer-Oberhumer/DesktopCat"
API_URL="https://api.github.com/repos/$REPO/releases/latest"

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64) ARCH="x86_64" ;;
    arm64|aarch64) ARCH="aarch64" ;;
    *) echo "Nicht unterstützte Architektur: $ARCH" >&2; exit 1 ;;
esac

echo "Suche neueste Desktop Cat Version..."
JSON="$(curl -fsSL -H "Accept: application/vnd.github+json" "$API_URL")"
TAG="$(printf '%s' "$JSON" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
if [ -z "$TAG" ]; then
    echo "Konnte Release-Tag nicht ermitteln." >&2
    exit 1
fi
VER="${TAG#v}"

case "$OS" in
    Darwin)
        ASSET="DesktopCat-macOS-${VER}.dmg"
        ;;
    Linux)
        ASSET="DesktopCat-Linux-${ARCH}-${VER}.tar.gz"
        ;;
    *)
        echo "Nicht unterstütztes Betriebssystem: $OS" >&2
        exit 1
        ;;
esac

BASE="https://github.com/$REPO/releases/download/$TAG"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Lade $ASSET..."
curl -fsSL "$BASE/$ASSET" -o "$TMP/$ASSET"
curl -fsSL "$BASE/$ASSET.sha256" -o "$TMP/$ASSET.sha256"

EXPECTED="$(cut -d ' ' -f 1 "$TMP/$ASSET.sha256" | tr -d '\r\n')"
if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "$TMP/$ASSET" | cut -d ' ' -f 1)"
else
    ACTUAL="$(shasum -a 256 "$TMP/$ASSET" | cut -d ' ' -f 1)"
fi
if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "SHA-256-Prüfung fehlgeschlagen! Abbruch." >&2
    exit 1
fi

if [ "$OS" = "Darwin" ]; then
    MNT="$(mktemp -d)"
    hdiutil attach "$TMP/$ASSET" -nobrowse -quiet -mountpoint "$MNT"
    DEST="/Applications"
    if [ ! -w "$DEST" ]; then
        DEST="$HOME/Applications"
        mkdir -p "$DEST"
    fi
    rm -rf "$DEST/Desktop Cat.app"
    cp -R "$MNT/Desktop Cat.app" "$DEST/"
    hdiutil detach "$MNT" -quiet || true
    rmdir "$MNT" || true
    echo "Desktop Cat $VER wurde nach $DEST/Desktop Cat.app installiert!"
    echo "Deine Einstellungen in ~/Library/Application Support/DesktopCat bleiben erhalten."
else
    APP_DIR="$HOME/.local/share/desktopcat-bin"
    BIN_DIR="$HOME/.local/bin"
    DESKTOP_DIR="$HOME/.local/share/applications"
    mkdir -p "$APP_DIR" "$BIN_DIR" "$DESKTOP_DIR"
    tar -xzf "$TMP/$ASSET" -C "$APP_DIR"
    chmod +x "$APP_DIR/DesktopCat"
    ln -sf "$APP_DIR/DesktopCat" "$BIN_DIR/desktopcat"
    cat > "$DESKTOP_DIR/desktopcat.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Desktop Cat
Comment=Dein virtuelles Desktop-Haustier mit Saison-Welt
Exec=$APP_DIR/DesktopCat
Terminal=false
Categories=Game;Utility;
EOF
    echo "Desktop Cat $VER wurde nach $APP_DIR installiert!"
    echo "Starten mit: desktopcat (oder über den App-Launcher)."
    echo "Deine Einstellungen in ~/.local/share/desktop-cat bleiben erhalten."
fi
