#!/usr/bin/env bash
# A probe, not for merge (DEV-404): the candidates of the app icon, as macOS draws them.
set -uo pipefail
sw_vers; xcodebuild -version
out="$RUNNER_TEMP/out"; mkdir -p "$out"
tool="$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool"
ls "$(dirname "$tool")"; "$tool" --version; "$tool" --help 2>&1 | head -60
actool --version --output-format=human-readable-text
export tool out
draw() { # <icon> <rendition> <size>
  local n; n=$(basename "$1" .icon)
  "$tool" "$1" --export-image --output-file "$out/$n-$2-$3.png" --platform macOS --rendition "$2" --width "$3" --height "$3" --scale 1 2>&1 | tail -3
}
export -f draw
time { for i in probe/icons/*.icon; do
  for r in Default Dark ClearLight ClearDark TintedLight TintedDark; do echo "$i $r 512"; done
  for s in 16 32; do echo "$i Default $s"; echo "$i Dark $s"; done
done | xargs -P 4 -L 1 bash -c 'draw "$@"' _ ; }
# As Tauri compiles it (tauri-bundler 2.11.0, src/bundle/macos/icon.rs), and for an older macOS, for its icns.
mkdir -p "$RUNNER_TEMP/apps"
for n in d g g2; do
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

# In the Dock and in a Finder window.
home="$HOME/Applications"; mkdir -p "$home"
for n in d g g2; do cp -R "$RUNNER_TEMP/apps/Hako-$n-car.app" "$home/Hako $n.app"; done
cp -R "$home/Hako d.app" "$home/Hako now.app"; rm "$home/Hako now.app/Contents/Resources/Assets.car"
cp src-tauri/icons/icon.icns "$home/Hako now.app/Contents/Resources/icon.icns"
plutil -remove CFBundleIconName "$home/Hako now.app/Contents/Info.plist"
plutil -replace CFBundleIdentifier -string probe.now "$home/Hako now.app/Contents/Info.plist"
rm -rf "$home/Hako g2.app"; mv "$home/Hako g.app" "$home/Hako.app"; mv "$home/Hako d.app" "$home/Hako (before).app"
for a in "$home"/*.app; do codesign -s - -f "$a" 2>/dev/null; /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$a"; done
defaults write com.apple.dock persistent-apps -array
defaults write com.apple.dock persistent-others -array
defaults write com.apple.dock show-recents -bool false
defaults write com.apple.dock tilesize -int 64
sys=/System/Applications
for a in "/Applications/Safari.app" "$sys/Mail.app" "$home/Hako.app" "$sys/Notes.app" "$sys/Calendar.app" "$sys/Utilities/Terminal.app" "$sys/System Settings.app"; do
  defaults write com.apple.dock persistent-apps -array-add "<dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>$a</string><key>_CFURLStringType</key><integer>0</integer></dict></dict></dict>"
done
defaults write com.apple.universalaccess reduceTransparency -bool false
osascript -e "tell application \"System Events\" to tell every desktop to set picture to \"$(find /System/Library/Desktop\ Pictures -maxdepth 1 -name '*.heic' | head -1)\""
scene() { # <name> <dark> <icon theme>
  osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $2"
  if [ "$3" = none ]; then defaults delete -g AppleIconAppearanceTheme; else defaults write -g AppleIconAppearanceTheme "$3"; fi
  killall Dock Finder; sleep 5
  osascript -e "tell application \"Finder\"
    activate
    close every window
    set w to make new Finder window to (POSIX file \"$home\" as alias)
    set current view of w to list view
    set bounds of w to {60, 60, 760, 330}
  end tell" 2>&1
  sleep 4
  screencapture -x "$out/scene-$1.png"
}
swiftc -O probe/tray.swift -o "$RUNNER_TEMP/tray" && { "$RUNNER_TEMP/tray" probe/tray-h-update.png probe/tray-h.png probe/tray-now-update.png probe/tray-now.png & }
scene light false none; scene dark true none; scene darkicons true RegularDark
sips -g pixelWidth "$out/scene-light.png" | tail -1

kill %1 2>/dev/null
rm -f "$out"/ws-*-icns-*.png
rm -rf "$out"/*.iconset
echo "TAR $(tar -C "$out" -cz . | base64 | tr -d '\n' | fold -w 30000 | sed 's/^/TARPART /')"
