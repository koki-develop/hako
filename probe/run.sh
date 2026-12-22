#!/usr/bin/env bash
# A probe, not for merge (DEV-416): how macOS lets an app in the background
# read what other apps copied.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
mkdir -p shots
sw_vers
for sdk in /Applications/Xcode_26.6.app /Applications/Xcode_27*.app; do
  h="$sdk/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk"
  [ -d "$h" ] || continue
  echo "=== headers of $sdk"
  grep -n -B3 -A1 "@interface NSPasteboard \|@interface NSPasteboard:" "$h/System/Library/Frameworks/AppKit.framework/Headers/NSPasteboard.h"
  grep -n -i "main.thread\|UI_ACTOR\|SENDABLE\|thread" "$h/System/Library/Frameworks/AppKit.framework/Headers/NSPasteboard.h"
  grep -n -i "main.thread\|UI_ACTOR\|SENDABLE\|thread" "$h/System/Library/Frameworks/AppKit.framework/Headers/NSRunningApplication.h" "$h/System/Library/Frameworks/AppKit.framework/Headers/NSWorkspace.h"
  find "$h/System/Library/Frameworks/ApplicationServices.framework/" -name Pasteboard.h | head -1 | while read -r f; do grep -n -i "threading\|thread safe" -A1 "$f" | sort -u -k2 | head; done
done
swiftc -swift-version 5 apps/main.swift -o prog 2>&1 | grep error
make() { # <name> <id>
  mkdir -p "$1.app/Contents/MacOS"; cp prog "$1.app/Contents/MacOS/$1"
  cat >"$1.app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string><key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>
P
  codesign -s - -f "$1.app" 2>/dev/null
}
make HakoReads me.koki.hako.reads
make HakoAsks me.koki.hako.asks
make SomeApp me.koki.hako.someapp
log="$PWD/log"; : >"$log"
bg() { open -n -g "$1.app" --args "$log" "${@:2}"; }
finish() { # <seconds>: until the role says END
  for _ in $(seq 1 $(($1 * 5))); do [ "$(grep -c END "$log")" -gt "$ends" ] && break; sleep 0.2; done
  ends="$(grep -c END "$log")"
}
ends=0
part() { echo "--- $*" | tee -a "$log" >/dev/null; }

# These two hang for long, so they go on beside the rest on their own boards.
long="$PWD/long"; : >"$long"
open -n -g SomeApp.app --args "$long" source stuckboard stuck 125
sleep 1.5
open -n -g HakoReads.app --args "$long" reader stuckboard once
part "counts"; bg HakoReads counts; finish 10
part "eager source, read on a thread"; bg SomeApp source general eager 0; sleep 1; bg HakoReads reader general once; finish 10
part "each form takes 1 s to make, read on a thread"; bg SomeApp source general lazy 1; sleep 1; bg HakoReads reader general once; finish 10
part "each form takes 1 s to make, read on the main thread"; bg SomeApp source general lazy 1; sleep 1; bg HakoReads reader general main; finish 10
part "source busy for 4 s after a promise, child killed after 1.5 s"; bg SomeApp source general stuck 4; sleep 1; bg HakoReads reader general child 1.5; finish 10; sleep 3
part "source declares, is busy for 3 s, then writes; read meanwhile"; bg SomeApp source general owner-slow 3; sleep 1; bg HakoReads reader general once; finish 15; sleep 2
part "source clears, writes text 0.5 s later, and rtf 0.5 s after that"; bg HakoReads reader general watch 4; sleep 1; bg SomeApp source general slow 0.5; finish 10
part "macOS set to ask, eager source"
defaults write me.koki.hako.asks EnablePasteboardPrivacyDeveloperPreview -bool yes
bg SomeApp source general eager 0; sleep 1; bg HakoAsks reader general child 4; sleep 3; screencapture -x shots/ask-child.png; finish 10
bg HakoAsks reader general once; sleep 3; screencapture -x shots/ask-thread.png; ./prog /dev/null windows
finish 3; pkill -x HakoAsks
part "TextEdit, formatted text"
printf '{\\rtf1\\ansi\\b Hako\\b0  test {\\i copy}}' >"$HOME/a.rtf"; open -a TextEdit "$HOME/a.rtf"; sleep 3
osascript -e 'tell application "System Events" to keystroke "a" using command down' -e 'delay 0.3' -e 'tell application "System Events" to keystroke "c" using command down'; sleep 0.5
bg HakoReads dump; finish 5
part "Safari, a page"
printf '<meta charset=utf-8><h1>Hako</h1><p>A <b>bold</b> <a href="https://example.com">link</a></p>' >"$HOME/a.html"; open -a Safari "$HOME/a.html"; sleep 5
osascript -e 'tell application "System Events" to keystroke "a" using command down' -e 'delay 0.3' -e 'tell application "System Events" to keystroke "c" using command down'; sleep 0.7
bg HakoReads dump; finish 5
part "Finder, two files"
osascript -e "tell application \"Finder\" to activate" -e "tell application \"Finder\" to select {POSIX file \"$HOME/a.html\" as alias, POSIX file \"$HOME/a.rtf\" as alias}" -e 'delay 0.5' -e 'tell application "System Events" to keystroke "c" using command down'; sleep 0.5
bg HakoReads dump; finish 5
cat "$log"
for _ in $(seq 1 100); do grep -q END "$long" && break; sleep 1; done
echo "=== a source that does not answer for 125 s"; cat "$long"
