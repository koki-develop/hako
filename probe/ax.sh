#!/usr/bin/env bash
# A probe: does a click on a row take the keyboard away from the input?
set -uo pipefail

dmg="$1"
workdir="$(mktemp -d)"
mountpoint="$workdir/mount"
mkdir "$mountpoint"
swiftc -O probe/ax.swift -o "$workdir/ax"
swiftc -O probe/click.swift -o "$workdir/click"

for i in $(seq -w 1 3); do
  bundle="$HOME/Applications/HakoCheck$i.app"
  mkdir -p "$bundle/Contents/MacOS"
  cat >"$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>run</string>
	<key>CFBundleIdentifier</key>
	<string>com.example.HakoCheck$i</string>
	<key>CFBundleName</key>
	<string>HakoCheck$i</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
</dict>
</plist>
PLIST
  printf '#!/bin/sh\nexit 0\n' >"$bundle/Contents/MacOS/run"
  chmod +x "$bundle/Contents/MacOS/run"
done

hdiutil attach -nobrowse -readonly -mountpoint "$mountpoint" "$dmg"
app="$mountpoint/Hako.app"
executable="$app/Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")"
"$executable" -AppleLanguages '(ja)' &
pid=$!
sleep 8

press() {
  sleep 1
  osascript -e "tell application \"System Events\" to $1"
}
web() {
  "$workdir/ax" "$pid" | grep -E 'AXTextField|AXList|AXStaticText|AXWindow'
}

press 'keystroke "hakocheck"'
sleep 3
web >/dev/null
sleep 1
echo "== before the click"
web
row="$(web | grep 'title=HakoCheck03' | sed -E 's/.*frame=([0-9]+),([0-9]+) ([0-9]+)x([0-9]+).*/\1 \2 \3 \4/')"
read -r x y w h <<<"$row"
echo "== clicking the third row at $((x + w / 2)) $((y + h / 2))"
"$workdir/click" "$((x + w / 2))" "$((y + h / 2))"
sleep 1
echo "== after the click"
web
press 'keystroke "x"'
sleep 1
echo "== after typing x (the input holds hakocheckx if it kept the keyboard)"
web
press "key code 45 using control down"
sleep 1
echo "== after ctrl+n"
web
press "key code 53"
sleep 2
echo "== after Escape (no window if the launcher hid)"
web
echo "== done"

kill "$pid"
hdiutil detach "$mountpoint" >/dev/null 2>&1
rm -rf "$HOME"/Applications/HakoCheck*.app
exit 0
