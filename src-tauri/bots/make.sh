#!/usr/bin/env bash
# Makes the app Hako Bots, which the Bots work in (src-tauri/runner), in
# src-tauri/target/bots. `tauri build` puts it in Hako.app from there. It runs
# after the Rust code is built, which makes its executable along with Hako's.
#
# It knows a build with --debug from one without, and nothing of --target, which
# has the executables in another folder.
#
# The signature it gets here is ad-hoc, for a build made by hand. In CI,
# .github/scripts/sign.sh replaces it.
set -euo pipefail

cd "$(dirname "$0")/.."
profile=release
if [[ "${TAURI_ENV_DEBUG:-}" == true ]]; then profile=debug; fi
version="$(jq -er .version ../package.json)"
minimum="$(jq -er .bundle.macOS.minimumSystemVersion tauri.conf.json)"

app="target/bots/Hako Bots.app"
rm -rf target/bots
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
sed -e "s/@VERSION@/$version/" -e "s/@MINIMUM_SYSTEM_VERSION@/$minimum/" \
  bots/Info.plist >"$app/Contents/Info.plist"
cp "target/$profile/hako-bots" "$app/Contents/MacOS/hako-bots"
cp icons/icon.icns "$app/Contents/Resources/icon.icns"
codesign --force --sign - --entitlements signing/HakoBots.entitlements "$app"
