#!/usr/bin/env bash
# Cut a release: bump version everywhere, commit, push main. CI sees the new version on main,
# builds, and publishes release vX.Y.Z (creating the tag).
#   Usage: scripts/release.sh 0.1.2
set -euo pipefail

VER="${1:-}"
[[ "$VER" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Usage: $0 X.Y.Z (e.g. 0.1.2)" >&2; exit 1; }
TAG="v$VER"

cd "$(git rev-parse --show-toplevel)"

[[ "$(git rev-parse --abbrev-ref HEAD)" == "main" ]] || { echo "error: phải đang ở nhánh main." >&2; exit 1; }
[[ -z "$(git status --porcelain)" ]] || { echo "error: working tree chưa sạch, hãy commit hoặc stash trước." >&2; exit 1; }
git fetch -q origin main --tags
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || { echo "error: main chưa đồng bộ với origin/main (pull/push trước)." >&2; exit 1; }
git rev-parse -q --verify "refs/tags/$TAG" >/dev/null && { echo "error: tag $TAG đã tồn tại." >&2; exit 1; }

CUR="$(sed -n 's/^  "version": "\(.*\)",/\1/p' package.json | head -1)"
echo "==> $CUR -> $VER"

sed -i '' "3s/\"$CUR\"/\"$VER\"/" package.json
sed -i '' "4s/\"$CUR\"/\"$VER\"/" src-tauri/tauri.conf.json
sed -i '' "3s/\"$CUR\"/\"$VER\"/" src-tauri/Cargo.toml
(cd src-tauri && cargo update -p magic-notch --offline >/dev/null 2>&1 || cargo update -p magic-notch >/dev/null)

for f in package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml; do
  grep -q "\"$VER\"" "$f" || { echo "error: không cập nhật được version trong $f" >&2; git checkout -- . ; exit 1; }
done

git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -q -m "chore: bump version to $VER"
git push origin main
echo "==> Đã push main với version $VER. CI sẽ build và tạo release $TAG. Theo dõi: gh run watch"
