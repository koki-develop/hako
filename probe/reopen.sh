#!/usr/bin/env bash
# A probe, not for merge: does the launcher show what was typed before, for a
# moment, when it comes back? usage: reopen.sh <dmg>
set -uo pipefail
dmg="$1"
dir="$(mktemp -d)"
mkdir "$dir/mount"
swiftc -O probe/capture.swift -o "$dir/capture"
swiftc -O probe/windows.swift -o "$dir/windows"
hdiutil attach -nobrowse -readonly -mountpoint "$dir/mount" "$dmg" >/dev/null
app="$dir/mount/Hako.app"
exe="$app/Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")"
"$exe" &
pid=$!
sleep 6
read -r x y w h <<<"$("$dir/windows" "$pid")"
echo "launcher at $x $y ${w}x$h"
mark() { echo "$(date +%s.%3N) MARK $*" >>"$dir/marks.log"; }
key() { osascript -e "tell application \"System Events\" to $1"; }

# path: how the launcher was hidden; wait: seconds hidden.
scenario() {
  local path="$1" wait="$2"
  echo "=== $path, hidden ${wait}s"
  [[ "$("$dir/windows" "$pid")" == "" ]] && { key "key code 49 using option down"; sleep 1.5; }
  key 'keystroke "textedit"'
  sleep 2
  : >"$dir/marks.log"
  "$dir/capture" $((wait + 8)) "$x" "$y" "$w" 60 >"$dir/cap.log" 2>&1 &
  local cap=$!
  sleep 2
  mark "hide by $path"
  case "$path" in
    enter) key "key code 36" ;;
    escape) key "key code 53" ;;
    hotkey) key "key code 49 using option down" ;;
    focus) open -a Finder ;;
  esac
  mark "hidden"
  sleep "$wait"
  mark "reopen"
  key "key code 49 using option down"
  mark "reopened"
  wait "$cap"
  sort -n "$dir/marks.log" "$dir/cap.log"
  osascript -e 'quit app "TextEdit"' 2>/dev/null
  sleep 1
}
for path in enter escape hotkey focus; do scenario "$path" 2; done
scenario enter 15
scenario escape 15
kill "$pid"
