#!/usr/bin/env bash
# Magic Notch installer. No sudo, SHA256 + codesign verified, HTTPS only.
#   Install:   curl -fsSL https://raw.githubusercontent.com/phumagic/magic-notch/main/install.sh | bash
#   Uninstall: curl -fsSL https://raw.githubusercontent.com/phumagic/magic-notch/main/install.sh | bash -s -- --uninstall
set -euo pipefail

REPO="phumagic/magic-notch"
APP_NAME="Magic Notch"
APP="$APP_NAME.app"
ASSET="magic-notch_universal.app.tar.gz"
BUNDLE_ID="com.phumagic.magicnotch"
BASE="https://github.com/$REPO/releases/latest/download"

info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

if [[ "$(uname)" == "Linux" ]]; then
  [[ "$(uname -m)" == "x86_64" ]] || die "Chỉ hỗ trợ x86_64 / x86_64 only."
  BIN_DIR="$HOME/.local/bin"; BIN="$BIN_DIR/magic-notch.AppImage"
  DESKTOP="$HOME/.local/share/applications/magic-notch.desktop"
  ICON="$HOME/.local/share/icons/hicolor/128x128/apps/magic-notch.png"
  if [[ "${1:-}" == "--uninstall" ]]; then
    info "Gỡ cài đặt $APP_NAME"
    pkill -f magic-notch.AppImage >/dev/null 2>&1 || true
    rm -f "$BIN" "$DESKTOP" "$ICON" "$HOME/.config/autostart/$APP_NAME.desktop"
    rm -rf "$HOME/.local/share/$BUNDLE_ID" "$HOME/.config/$BUNDLE_ID" "$HOME/.cache/$BUNDLE_ID"
    info "Đã xóa ứng dụng và dữ liệu."
    exit 0
  fi
  TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
  LASSET="magic-notch_amd64.AppImage"
  info "Tải $LASSET"
  curl -fL --progress-bar "$BASE/$LASSET" -o "$TMP/app"
  curl -fsSL "$BASE/SHA256SUMS" -o "$TMP/SHA256SUMS"
  info "Kiểm tra SHA256"
  (cd "$TMP" && grep " $LASSET\$" SHA256SUMS | sed "s# $LASSET\$# app#" | sha256sum -c -)
  mkdir -p "$BIN_DIR" "$(dirname "$DESKTOP")" "$(dirname "$ICON")"
  pkill -f magic-notch.AppImage >/dev/null 2>&1 || true
  install -m 755 "$TMP/app" "$BIN"
  curl -fsSL "https://raw.githubusercontent.com/$REPO/main/src-tauri/icons/128x128.png" -o "$ICON" || true
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s\nIcon=magic-notch\nCategories=Utility;\nTerminal=false\n' "$APP_NAME" "$BIN" > "$DESKTOP"
  info "Đã cài vào $BIN (cần libfuse2 để chạy AppImage; GNOME cần AppIndicator extension để thấy tray)"
  nohup "$BIN" >/dev/null 2>&1 &
  exit 0
fi

[[ "$(uname)" == "Darwin" ]] || die "Chỉ hỗ trợ macOS và Linux (Windows: install.ps1) / macOS and Linux only."
major="$(sw_vers -productVersion | cut -d. -f1)"
[[ "$major" -ge 14 ]] || die "Cần macOS 14 trở lên / requires macOS 14+."

quit_app() { osascript -e "quit app \"$APP_NAME\"" >/dev/null 2>&1 || true; sleep 1; }

if [[ "${1:-}" == "--uninstall" ]]; then
  info "Gỡ cài đặt $APP_NAME"
  info "Lưu ý: nếu đã cài hook Claude Code, hãy bấm 'Gỡ hook' trong Cài đặt → Module → Dev trước khi gỡ app."
  quit_app
  LSR=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
  for d in /Applications "$HOME/Applications"; do
    if [[ -d "$d/$APP" ]]; then
      "$LSR" -u "$d/$APP" >/dev/null 2>&1 || true
      rm -rf "$d/$APP" || die "Không xóa được $d/$APP (thiếu quyền?). Thử: sudo rm -rf \"$d/$APP\""
      info "Đã xóa $d/$APP"
    fi
  done
  rm -f "$HOME/Library/LaunchAgents/$APP_NAME.plist"
  data=("$HOME/Library/Application Support/$BUNDLE_ID" "$HOME/Library/Logs/$BUNDLE_ID" "$HOME/Library/Caches/$BUNDLE_ID" "$HOME/Library/Preferences/$BUNDLE_ID.plist" "$HOME/Library/WebKit/$BUNDLE_ID" "$HOME/Library/HTTPStorages/$BUNDLE_ID")
  rm -rf "${data[@]}"
  # Refresh Launchpad so no stale icon is left behind.
  killall Dock >/dev/null 2>&1 || true
  info "Đã xóa dữ liệu và LaunchAgent."
  exit 0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

info "Tải $ASSET"
curl -fL --progress-bar "$BASE/$ASSET" -o "$TMP/app.tar.gz"
curl -fsSL "$BASE/SHA256SUMS" -o "$TMP/SHA256SUMS"

info "Kiểm tra SHA256"
(cd "$TMP" && grep " $ASSET\$" SHA256SUMS | sed "s# $ASSET\$# app.tar.gz#" | shasum -a 256 -c -)

tar -xzf "$TMP/app.tar.gz" -C "$TMP"
[[ -d "$TMP/$APP" ]] || die "Không tìm thấy $APP trong gói tải về."

info "Kiểm tra chữ ký"
codesign --verify --deep --strict "$TMP/$APP" || die "Chữ ký không hợp lệ."
xattr -dr com.apple.quarantine "$TMP/$APP" 2>/dev/null || true

quit_app
DEST="${INSTALL_DIR:-/Applications}"
[[ -w "$DEST" ]] || DEST="$HOME/Applications"
mkdir -p "$DEST"
STAGE="$DEST/.$APP.new"
rm -rf "$STAGE"
mv "$TMP/$APP" "$STAGE"
rm -rf "$DEST/$APP"
mv "$STAGE" "$DEST/$APP"
info "Đã cài vào $DEST/$APP"
open "$DEST/$APP"
