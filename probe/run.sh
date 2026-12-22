#!/usr/bin/env bash
# A probe, not for merge (DEV-419): what of a file is read without opening it,
# and what is left on the clipboard of files that Hako puts there.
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
D="$HOME/Desktop"; T="$HOME/to"; mkdir -p "$D/フォルダ" "$T"
echo hako >"$D/見積が.txt"; screencapture -x "$D/画像.png"; ls -la "$D"

# The runners have SIP off, so macOS asks about no folder there. What it guards
# is the reading of data: a sandbox that refuses only that shows which ways of
# touching a file need it.
guarded() { # <what is refused> <how>
  at_most 5 sandbox-exec -p "(version 1)(allow default)(deny $1 (subpath \"$D\"))" ./prog "$log" touch "$2" "$D/見積が.txt" "$D/フォルダ"
}
for what in "file-read-data" "file-read-data file-read-xattr"; do
  part "refused: $what"
  for how in stat values bookmark icon write read; do guarded "$what" "$how"; done
done

paste() { # <name> <how> <path>...
  part "$1: put as $2"; mkdir -p "$T/$1"; run "Put" put "${@:2}"; run Dump dump
  finder -e "tell application \"Finder\" to open (POSIX file \"$T/$1\" as alias)" -e 'delay 1' -e 'tell application "System Events" to keystroke "v" using command down'; sleep 1.5
  (cd "$T/$1" && echo "in the folder:" *) >>"$log"; ./prog "$log" windows
}
paste two-urls urls "$D/見積が.txt" "$D/画像.png"
paste two-items items "$D/見積が.txt" "$D/画像.png"
paste one-gone items "$D/見積が.txt" "$D/ない.txt" "$D/画像.png"
paste gone urls "$D/ない.txt"
part "after the app that put them is over"; sleep 6; run Put put items "$D/見積が.txt" "$D/画像.png"; sleep 7.5; run Dump dump
sleep 0.5
