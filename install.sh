#!/usr/bin/env bash
# Dynamic Island installer. No sudo, SHA256 + codesign verified, HTTPS only.
#   Install:   curl -fsSL https://raw.githubusercontent.com/phumagic/dynamic-island/main/install.sh | bash
#   Uninstall: curl -fsSL https://raw.githubusercontent.com/phumagic/dynamic-island/main/install.sh | bash -s -- --uninstall
set -euo pipefail

REPO="phumagic/dynamic-island"
APP_NAME="Dynamic Island"
APP="$APP_NAME.app"
ASSET="dynamic-island_universal.app.tar.gz"
BUNDLE_ID="com.phumagic.dynamicisland"
BASE="https://github.com/$REPO/releases/latest/download"

info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

[[ "$(uname)" == "Darwin" ]] || die "Chỉ hỗ trợ macOS / macOS only."
major="$(sw_vers -productVersion | cut -d. -f1)"
[[ "$major" -ge 14 ]] || die "Cần macOS 14 trở lên / requires macOS 14+."

find_installed() {
  for d in /Applications "$HOME/Applications"; do
    [[ -d "$d/$APP" ]] && { echo "$d"; return; }
  done
}

quit_app() { osascript -e "quit app \"$APP_NAME\"" >/dev/null 2>&1 || true; sleep 1; }

if [[ "${1:-}" == "--uninstall" ]]; then
  info "Gỡ cài đặt $APP_NAME"
  info "Lưu ý: nếu đã cài hook Claude Code, hãy bấm 'Gỡ hook' trong Cài đặt → Module → Dev trước khi gỡ app."
  quit_app
  dir="$(find_installed || true)"
  [[ -n "$dir" ]] && rm -rf "$dir/$APP" && info "Đã xóa $dir/$APP"
  rm -f "$HOME/Library/LaunchAgents/$APP_NAME.plist"
  data=("$HOME/Library/Application Support/$BUNDLE_ID" "$HOME/Library/Logs/$BUNDLE_ID" "$HOME/Library/Caches/$BUNDLE_ID")
  rm -rf "${data[@]}"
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
