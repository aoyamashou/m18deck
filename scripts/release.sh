#!/bin/bash
# M18Deck 发版脚本（仅 Apple Silicon）。分两步：
#   scripts/release.sh build     编译 release，产出未公证的 .app / .dmg（本机验证用）
#   scripts/release.sh package   在 notarize-mac.sh 公证并装订 .app 之后运行：
#                                重新打更新包、用更新密钥签名、生成 latest.json 与待上传文件到 dist/
# 公证本身请按 ~/.agents/apple-signing.md 单独执行（仅在明确「发版」时）：
#   ~/.apple-signing/notarize-mac.sh src-tauri/target/release/bundle/macos/M18Deck.app --dmg
set -euo pipefail
cd "$(dirname "$0")/.."

KEY="${M18DECK_UPDATER_KEY:-$HOME/.m18deck-updater/m18deck.key}"
BUNDLE=src-tauri/target/release/bundle
APP="$BUNDLE/macos/M18Deck.app"
VERSION="$(python3 -c "import json;print(json.load(open('src-tauri/tauri.conf.json'))['version'])")"
REPO="aoyamashou/m18deck"

case "${1:-}" in
build)
  export PATH="$(ls -d ~/.rustup/toolchains/stable*/bin | head -1):$PATH"
  export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
  deno task tauri build
  ;;
package)
  [ -d "$APP" ] || { echo "找不到 $APP，请先 build 并公证" >&2; exit 1; }
  xcrun stapler validate "$APP" >/dev/null 2>&1 || { echo "❌ .app 尚未公证装订，更新包不能用未公证的程序" >&2; exit 1; }
  rm -rf dist && mkdir dist
  UPDATE="M18Deck_${VERSION}_aarch64.app.tar.gz"
  COPYFILE_DISABLE=1 tar -C "$BUNDLE/macos" -czf "dist/$UPDATE" M18Deck.app
  export TAURI_SIGNING_PRIVATE_KEY_PATH="$KEY" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
  deno task tauri signer sign "dist/$UPDATE" >/dev/null
  SIG="$(cat "dist/$UPDATE.sig")"
  python3 - "$VERSION" "$REPO" "$UPDATE" "$SIG" <<'PY' > dist/latest.json
import json,sys,datetime
v,repo,name,sig=sys.argv[1:5]
print(json.dumps({"version":v,"notes":f"M18Deck {v}","pub_date":datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
 "platforms":{"darwin-aarch64":{"signature":sig,"url":f"https://github.com/{repo}/releases/download/v{v}/{name}"}}},indent=2))
PY
  [ -f "$BUNDLE/dmg/M18Deck_${VERSION}_aarch64.dmg" ] && cp "$BUNDLE/dmg/M18Deck_${VERSION}_aarch64.dmg" dist/
  echo "✅ dist/ 已就绪："; ls -la dist
  echo "上传：gh release create v$VERSION dist/* --repo $REPO --title \"M18Deck $VERSION\""
  ;;
*) echo "用法: $0 build|package" >&2; exit 2 ;;
esac
