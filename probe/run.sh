#!/usr/bin/env bash
# A probe, not for merge (DEV-404): the built app in the Dock, the Finder, the menu bar and a dialog.
set -uo pipefail
sw_vers
out="$RUNNER_TEMP/out"; mkdir -p "$out"
hdiutil attach -nobrowse -readonly -mountpoint /tmp/dmg src-tauri/target/release/bundle/dmg/*.dmg >/dev/null
assetutil --info /tmp/dmg/Hako.app/Contents/Resources/Assets.car
home="$HOME/Applications"; mkdir -p "$home"
cp -R /tmp/dmg/Hako.app "$home/"; app="$home/Hako.app"
codesign -s - -f --deep "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
defaults write com.apple.dock persistent-apps -array
defaults write com.apple.dock persistent-others -array
defaults write com.apple.dock show-recents -bool false
defaults write com.apple.dock tilesize -int 64
sys=/System/Applications
for a in "/Applications/Safari.app" "$sys/Mail.app" "$app" "$sys/Notes.app" "$sys/Calendar.app"; do
  defaults write com.apple.dock persistent-apps -array-add "<dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>$a</string><key>_CFURLStringType</key><integer>0</integer></dict></dict></dict>"
done
defaults write com.apple.universalaccess reduceTransparency -bool false
osascript -e "tell application \"System Events\" to tell every desktop to set picture to \"$(find /System/Library/Desktop\ Pictures -maxdepth 1 -name '*.heic' | head -1)\""
swiftc -O probe/tray.swift -o "$RUNNER_TEMP/tray" && { "$RUNNER_TEMP/tray" probe/tray-h-update.png probe/tray-h.png & }
open "$app"; sleep 5
osascript -e 'tell application "System Events" to key code 53'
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
scene light false none; scene dark true none; scene darkicons true RegularDark; scene tinted true TintedDark; scene clear false ClearLight
scene light false none
at="$(osascript -e 'tell application "System Events" to tell process "hako" to get {position, size} of menu bar item 1 of menu bar 2')"
echo "the icon is at $at"
IFS=', ' read -r x y w h <<<"$at"
swift probe/click.swift "$((x + w / 2))" "$((y + h / 2))"
sleep 8
screencapture -x "$out/dialog.png"
tail -5 ~/Library/Logs/me.koki.hako/hako.log
kill %1 2>/dev/null
echo "TAR $(tar -C "$out" -cz . | base64 | tr -d '\n' | fold -w 30000 | sed 's/^/TARPART /')"
