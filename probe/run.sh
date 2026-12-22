#!/usr/bin/env bash
# A probe, not for merge (DEV-404): the candidates of the app icon, as macOS draws them.
set -uo pipefail
sw_vers; xcodebuild -version
out="$RUNNER_TEMP/out"; mkdir -p "$out"
tool="$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool"
ls "$(dirname "$tool")"; "$tool" --version; "$tool" --help 2>&1 | head -60
actool --version --output-format=human-readable-text
for i in probe/icons/*.icon; do
  n=$(basename "$i" .icon)
  for r in Default Dark ClearLight ClearDark TintedLight TintedDark; do
    "$tool" "$i" --export-image --output-file "$out/$n-$r.png" --platform macOS --rendition $r --width 512 --height 512 --scale 1 2>&1 | tail -3
  done
  for s in 16 32; do for r in Default Dark; do
    "$tool" "$i" --export-image --output-file "$out/$n-$r-$s.png" --platform macOS --rendition $r --width $s --height $s --scale 1 >/dev/null 2>&1
  done; done
done
# As Tauri compiles it (tauri-bundler 2.11.0, src/bundle/macos/icon.rs), and for an older macOS, for its icns.
mkdir -p "$RUNNER_TEMP/apps"
for n in a b c; do
  t="$RUNNER_TEMP/$n"; mkdir -p "$t/26" "$t/11"; cp -R "probe/icons/$n.icon" "$t/Icon.icon"
  for v in 26 11; do
    actool "$t/Icon.icon" --compile "$t/$v" --output-format human-readable-text --notices --warnings \
      --output-partial-info-plist "$t/$v/p.plist" --app-icon Icon --include-all-app-icons --accent-color AccentColor \
      --enable-on-demand-resources NO --development-region en --target-device mac --minimum-deployment-target $v.0 --platform macosx
    ls -l "$t/$v"
  done
  cp "$t/11/Icon.icns" "$out/$n.icns" && (cd "$out" && iconutil -c iconset "$n.icns" -o "$n.iconset"; ls "$n.iconset")
  for kind in car icns; do
    app="$RUNNER_TEMP/apps/Hako-$n-$kind.app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    printf '#!/bin/sh\nsleep 1\n' >"$app/Contents/MacOS/hako"; chmod +x "$app/Contents/MacOS/hako"
    cp "$t/11/Icon.icns" "$app/Contents/Resources/icon.icns"
    p="$app/Contents/Info.plist"
    plutil -create xml1 "$p"
    plutil -insert CFBundleIdentifier -string "probe.$n.$kind" "$p"; plutil -insert CFBundleExecutable -string hako "$p"
    plutil -insert CFBundlePackageType -string APPL "$p"; plutil -insert CFBundleIconFile -string icon.icns "$p"
    [ $kind = car ] && cp "$t/26/Assets.car" "$app/Contents/Resources/" && plutil -insert CFBundleIconName -string Icon "$p"
  done
done
swiftc -O probe/look.swift -o "$RUNNER_TEMP/look" && "$RUNNER_TEMP/look" "$RUNNER_TEMP/apps" "$out"
