#!/usr/bin/env bash
# A trial, not for merge (DEV-415): two builds that differ, as Hako.app in a
# disk image each.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p out
for build in A B; do
  TRIAL_BUILD="$build" cargo build --release -q
  root="$(mktemp -d)"
  mkdir -p "$root/Hako.app/Contents/MacOS"
  cp target/release/hako "$root/Hako.app/Contents/MacOS/hako"
  cat >"$root/Hako.app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>me.koki.hako</string>
<key>CFBundleExecutable</key><string>hako</string>
<key>CFBundleName</key><string>Hako</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.0.0-trial-$build</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
  hdiutil create -quiet -srcfolder "$root" -volname "Hako" -format UDZO "out/$build.dmg"
done
ls -l out
