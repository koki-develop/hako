#!/usr/bin/env bash
# A probe: can the launcher's rows be read through accessibility on a runner?
set -uo pipefail

dmg="$1"
workdir="$(mktemp -d)"
mountpoint="$workdir/mount"
mkdir "$mountpoint"
swiftc -O probe/ax.swift -o "$workdir/ax"

for i in $(seq -w 1 12); do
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

press 'keystroke "hakocheck"'
sleep 3
echo "== swift, after typing"
"$workdir/ax" "$pid"
press "key code 45 using control down"
press "key code 45 using control down"
press "key code 45 using control down"
sleep 1
echo "== swift, after ctrl+n three times"
"$workdir/ax" "$pid"

echo "== osascript, windows"
osascript -e "tell application \"System Events\" to tell (first process whose unix id is $pid) to get {name, role, subrole, position, size} of every window"
echo "== osascript, entire contents"
osascript -e "tell application \"System Events\" to tell (first process whose unix id is $pid) to get entire contents of window 1"
echo "== osascript, rows"
osascript <<OSA
tell application "System Events"
  tell (first process whose unix id is $pid)
    set out to ""
    repeat with e in (entire contents of window 1)
      try
        set out to out & (role of e) & " | " & (subrole of e) & " | " & (description of e) & " | " & (value of e as text) & " | " & (selected of e as text) & " | " & (position of e as text) & " | " & (size of e as text) & linefeed
      on error message
        try
          set out to out & (role of e) & " | " & (description of e) & " | " & (position of e as text) & " | " & (size of e as text) & " (" & message & ")" & linefeed
        end try
      end try
    end repeat
    return out
  end tell
end tell
OSA

kill "$pid"
hdiutil detach "$mountpoint" >/dev/null 2>&1
rm -rf "$HOME"/Applications/HakoCheck*.app
exit 0
