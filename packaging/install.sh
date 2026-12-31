#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="${HOME}/.local/bin"
SYSTEMD_DIR="${HOME}/.config/systemd/user"
APPS_DIR="${HOME}/.local/share/applications"
ICONS_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

cargo build --release --workspace
install -Dm755 target/release/pixelperch "${BIN_DIR}/pixelperch"
install -Dm755 target/release/pixelperch-settings "${BIN_DIR}/pixelperch-settings"
install -Dm644 packaging/pixelperch.service "${SYSTEMD_DIR}/pixelperch.service"
install -Dm644 packaging/com.pixelperch.settings.desktop "${APPS_DIR}/com.pixelperch.settings.desktop"
install -Dm644 assets/logo.png "${ICONS_DIR}/com.pixelperch.settings.png"

echo "Installed to ${BIN_DIR}/pixelperch and ${BIN_DIR}/pixelperch-settings"
echo "Run now: ${BIN_DIR}/pixelperch"
echo "Or enable systemd service: systemctl --user enable --now pixelperch"
