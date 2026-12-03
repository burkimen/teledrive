#!/usr/bin/env sh
# TeleDrive installer for Linux and macOS (binary release placeholder).
# Usage: curl -fsSL https://raw.githubusercontent.com/burkimen/teledrive/main/scripts/install/install.sh | sh
set -eu

REPO="burkimen/teledrive"
TARGET="${HOME}/.local/bin"
mkdir -p "$TARGET"

echo "TeleDrive kuruluyor..."
ASSET="TeleDrive-linux"
if [ "$(uname -s)" = "Darwin" ]; then ASSET="TeleDrive-macos"; fi

URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
if ! curl -fsSL "$URL" -o "${TARGET}/teledrive"; then
  echo "Bu platform için hazır ikili bulunamadı." >&2
  exit 1
fi
chmod +x "${TARGET}/teledrive"
echo "Kuruldu: ${TARGET}/teledrive"
