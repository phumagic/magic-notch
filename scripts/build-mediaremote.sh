#!/usr/bin/env bash
# Builds MediaRemoteAdapter.framework (ungive/mediaremote-adapter, BSD-3) and copies it
# plus the perl script and LICENSE into src-tauri/resources/mediaremote/.
# Uses clang directly (no cmake needed). Requires Xcode command line tools.
set -euo pipefail

VERSION="${MRA_VERSION:-v0.9.1}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/src-tauri/resources/mediaremote"
WORK="${TMPDIR:-/tmp}/mra-build-$$"
trap 'rm -rf "$WORK"' EXIT

git clone --depth 1 --branch "$VERSION" https://github.com/ungive/mediaremote-adapter "$WORK/src"
cd "$WORK/src"

NAME=MediaRemoteAdapter
FW="$WORK/$NAME.framework"
mkdir -p "$FW/Versions/A/Headers" "$FW/Versions/A/Resources"

SOURCES=$(ls src/adapter/*.m src/private/*.m src/utility/*.m)
# Universal binary (arm64 + x86_64). -fvisibility=default: perl must see the exported symbols.
# shellcheck disable=SC2086
clang -dynamiclib -fobjc-arc -fvisibility=default \
  -arch arm64 -arch x86_64 -mmacosx-version-min=14.0 \
  -I include -I src \
  -install_name "@rpath/$NAME.framework/Versions/A/$NAME" \
  -framework Foundation -framework AppKit -framework UniformTypeIdentifiers \
  $SOURCES -o "$FW/Versions/A/$NAME"

cp include/MediaRemoteAdapter.h "$FW/Versions/A/Headers/"
cat > "$FW/Versions/A/Resources/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$NAME</string>
<key>CFBundleIdentifier</key><string>com.vandenbe.$NAME</string>
<key>CFBundleName</key><string>$NAME</string>
<key>CFBundlePackageType</key><string>FMWK</string>
<key>CFBundleVersion</key><string>${VERSION#v}</string>
<key>CFBundleShortVersionString</key><string>${VERSION#v}</string>
</dict></plist>
PLIST
ln -s A "$FW/Versions/Current"
ln -s "Versions/Current/$NAME" "$FW/$NAME"
ln -s Versions/Current/Headers "$FW/Headers"
ln -s Versions/Current/Resources "$FW/Resources"
codesign --force --deep --sign - "$FW"

# Test client: lets the app verify the adapter still works (`perl ... test`).
clang -fobjc-arc -arch arm64 -arch x86_64 -mmacosx-version-min=14.0 -I src/test \
  -framework Foundation -framework MediaPlayer \
  src/test/main.m src/test/NowPlayingTest.m -o "$WORK/${NAME}TestClient"

rm -rf "$OUT"
mkdir -p "$OUT"
cp -R "$FW" "$OUT/"
cp bin/mediaremote-adapter.pl "$WORK/${NAME}TestClient" LICENSE "$OUT/"
echo "$VERSION" > "$OUT/VERSION"
echo "OK -> $OUT"
