#!/usr/bin/env bash
# A probe, not for merge (DEV-419): how the place of a copied file is given,
# what of it macOS asks about, and what still finds a file that moved.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
sw_vers; csrutil status
swiftc -swift-version 5 apps/main.swift -o prog 2>&1 | grep error: && exit 1
log="$PWD/log"; : >"$log"; tail -f "$log" & trap 'kill %1' EXIT
app() { # <name>: an app of its own, so that macOS has not answered for it yet
  mkdir -p "$1.app/Contents/MacOS"; cp prog "$1.app/Contents/MacOS/$1"
  cat >"$1.app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>me.koki.hako.probe.$1</string><key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>
P
  codesign -s - -f "$1.app" 2>/dev/null
}
part() { echo "--- $*" >>"$log"; }
at_most() { perl -e "alarm shift; exec @ARGV" "$@"; }
run() { # <name> <args>: waits up to 4 s for its END, else says what is on the screen
  [ -d "$1.app" ] || app "$1"
  local before; before=$(grep -c END "$log")
  open -n -g "$1.app" --args "$log" "${@:2}"
  for _ in $(seq 40); do [ "$(grep -c END "$log")" -gt "$before" ] && return; sleep 0.1; done
  part "NOT DONE after 4 s"; ./prog "$log" windows
  at_most 10 screencapture -x -t jpg "stuck-$1.jpg"; pkill -x "$1"
}
finder() { at_most 15 osascript -e 'tell application "Finder" to activate' "$@"; }
copy() { # <path>...: selects in Finder and copies
  local list=""; for f in "$@"; do list="$list${list:+, }POSIX file \"$f\" as alias"; done
  finder -e "tell application \"Finder\" to select {$list}" -e 'delay 0.6' -e 'tell application "System Events" to keystroke "c" using command down'; sleep 0.6
}
D="$HOME/Desktop"; O="$HOME/Documents"; W="$HOME/Downloads"; C="$HOME/Library/Containers/com.apple.TextEdit/Data/Documents"
mkdir -p "$D" "$O" "$W" "$C" "$D/フォルダ"
for d in "$D" "$O" "$W" "$C"; do echo hako >"$d/見積が.txt"; done
sips -s format png /System/Library/CoreServices/DefaultDesktop.heic --out "$D/画像.png" -Z 200 >/dev/null 2>&1 || screencapture -x "$D/画像.png"
diskutil image create blank --fs APFS --size 20m --volumeName Usb "$PWD/usb.dmg" >/dev/null 2>&1 || hdiutil create -size 20m -fs APFS -volname Usb "$PWD/usb.dmg" >/dev/null
hdiutil attach "$PWD/usb.dmg" >/dev/null; echo hako >"/Volumes/Usb/見積が.txt"

part "Finder: a text file and a folder together"; copy "$D/見積が.txt" "$D/フォルダ"; run Dump dump
part "Finder: a picture"; copy "$D/画像.png"; run Dump dump
part "Finder: an app"; copy /System/Applications/TextEdit.app; run Dump dump
part "Preview: the picture that is open"; open -a Preview "$D/画像.png"; sleep 3
at_most 15 osascript -e 'tell application "Preview" to activate' -e 'delay 0.7' -e 'tell application "System Events" to keystroke "c" using command down'; sleep 0.8; run Dump dump; pkill -x Preview

files=("$D/見積が.txt" "$O/見積が.txt" "$W/見積が.txt" "/Volumes/Usb/見積が.txt" "$C/見積が.txt")
for how in stat values reference bookmark icon write read; do
  part "what macOS asks about: $how"
  # One app for each place, all at once: a question of macOS holds up only its own.
  before=$(grep -c END "$log")
  for i in "${!files[@]}"; do app "T$how$i"; open -n -g "T$how$i.app" --args "$log" touch "$how" "${files[$i]}"; done
  for _ in $(seq 40); do [ "$(grep -c END "$log")" -ge $((before + ${#files[@]})) ] && continue 2; sleep 0.1; done
  part "NOT ALL DONE after 4 s"; ./prog "$log" windows; at_most 10 screencapture -x -t jpg "stuck-$how.jpg"; pkill -f "T$how"
done

part "what finds a file again"
T="$HOME/places"; mkdir -p "$T/a" "$T/b" "$T/親"
for n in 名前を変える 移す 消す 消して作り直す 上書き保存 入れ替わる ゴミ箱 別のディスクへ; do echo "$n" >"$T/a/$n.txt"; done; echo x >"$T/親/中.txt"; echo x >/Volumes/Usb/取り外す.txt; mkdir "$T/a/フォルダ"
run Keep keep "$PWD/kept" "$T"/a/* "$T/親/中.txt" /Volumes/Usb/取り外す.txt
mv "$T/a/名前を変える.txt" "$T/a/変えた.txt"; mv "$T/a/移す.txt" "$T/b/"; mv "$T/a/フォルダ" "$T/b/"; rm "$T/a/消す.txt"
rm "$T/a/消して作り直す.txt"; echo new >"$T/a/消して作り直す.txt"
echo new >"$T/a/tmp"; mv "$T/a/tmp" "$T/a/上書き保存.txt"
mv "$T/a/入れ替わる.txt" "$T/b/"; echo other >"$T/a/入れ替わる.txt"
finder -e "tell application \"Finder\" to delete (POSIX file \"$T/a/ゴミ箱.txt\" as alias)"
mv "$T/a/別のディスクへ.txt" /Volumes/Usb/; mv "$T/親" "$T/親2"
hdiutil detach /Volumes/Usb >/dev/null
run Find find "$PWD/kept"
part "the same with the disk back"; hdiutil attach "$PWD/usb.dmg" >/dev/null; run Find find "$PWD/kept"

for how in urls items; do
  part "pasting two files put as $how"; mkdir -p "$HOME/to-$how"; run Put put "$how" "$D/見積が.txt" "$D/画像.png"; run Dump dump
  finder -e "tell application \"Finder\" to open (POSIX file \"$HOME/to-$how\" as alias)" -e 'delay 1' -e 'tell application "System Events" to keystroke "v" using command down'; sleep 2
  { echo "in the folder: "; ls "$HOME/to-$how"; } >>"$log"
done
part "pasting into TextEdit"; printf '{\\rtf1 }' >"$HOME/t.rtf"; open -a TextEdit "$HOME/t.rtf"; sleep 2
at_most 15 osascript -e 'tell application "TextEdit" to activate' -e 'delay 0.7' -e 'tell application "System Events" to keystroke "v" using command down'; sleep 1.5; ./prog "$log" windows; at_most 10 screencapture -x -t jpg textedit.jpg
at_most 5 osascript -e 'tell application "TextEdit" to text of document 1' >>"$log" 2>&1; pkill -x TextEdit
part "pasting a file that is gone"; mkdir -p "$HOME/to-gone"; run Put put items "$D/ない.txt"; run Dump dump
finder -e "tell application \"Finder\" to open (POSIX file \"$HOME/to-gone\" as alias)" -e 'delay 1' -e 'tell application "System Events" to keystroke "v" using command down'; sleep 2
{ echo "in the folder: "; ls "$HOME/to-gone"; } >>"$log"; ./prog "$log" windows; at_most 10 screencapture -x -t jpg gone.jpg
sleep 1
for p in *.jpg; do sips -Z 900 -s formatOptions 35 "$p" >/dev/null; echo "=== picture $p"; base64 -i "$p"; done
