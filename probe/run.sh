#!/usr/bin/env bash
# A probe, not for merge (DEV-416): the watcher and the reader of the plan,
# against apps that copy in ways that are hard to read.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
sw_vers
swiftc -swift-version 5 apps/main.swift -o prog -framework WebKit 2>&1 | grep error:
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
make HakoAsksToo me.koki.hako.askstoo
make SomeApp me.koki.hako.someapp
make OtherApp me.koki.hako.otherapp
log="$PWD/log"; : >"$log"
tail -f "$log" &
trap "kill %1" EXIT
bg() { open -n -g "$1.app" --args "$log" "${@:2}"; }
part() { echo "--- $*" >>"$log"; }
at_most() { perl -e "alarm shift; exec @ARGV" "$@"; }
python3 - <<'P'
import subprocess, time
for i in range(5):
    t = time.time(); o = subprocess.run(["./HakoReads.app/Contents/MacOS/HakoReads", "/dev/null", "started"], capture_output=True, text=True).stdout
    print(f"a process with AppKit and WebKit runs its first line after {(float(o) - t) * 1000:.0f} ms, is over after {(time.time() - t) * 1000:.0f} ms")
P
open -a TextEdit; sleep 2
bg HakoReads watcher; sleep 1.5
part "eager"; bg SomeApp source general eager 0; sleep 1.8
part "clears, text 0.2 s later, rtf 0.2 s after that"; bg SomeApp source general slow 0.2; sleep 2.2
part "declares, is busy for 1.5 s, then writes"; bg SomeApp source general owner-slow 1.5; sleep 3.5
part "each form takes 1 s to make"; bg SomeApp source general lazy 1; sleep 5
part "promises and does not answer for 9 s; another app copies 2.5 s in"; bg SomeApp source general stuck 9; sleep 2.5; bg OtherApp source general eager 0; sleep 2
part "only clears"; bg OtherApp source general clear 0; sleep 6.5
part "promises and does not answer for 7 s"; bg SomeApp source general stuck 7; sleep 8.5
part "utf16 alone"; bg SomeApp source general utf16 0; sleep 1.5; bg HakoReads dump; sleep 1
part "copies in front, another app comes 50 ms later, three times"; bg SomeApp source general front 0.05; sleep 9.5
part "Chrome, a page that puts a form of its own"
cat >"$HOME/c.html" <<'H'
<meta charset=utf-8><p>Hako <b>bold</b></p><script>document.addEventListener("copy",e=>{e.preventDefault();e.clipboardData.setData("text/plain","Hako bold");e.clipboardData.setData("text/html","<p>Hako <b>bold</b></p>");e.clipboardData.setData("text/_notion-blocks","blocks")})</script>
H
open -a "Google Chrome" --args --no-first-run --no-default-browser-check "$HOME/c.html"; sleep 6
at_most 15 osascript -e 'tell application "System Events" to keystroke "a" using command down' -e 'delay 0.3' -e 'tell application "System Events" to keystroke "c" using command down'; sleep 1
bg HakoReads dump; sleep 1.5
pkill -x HakoReads
part "macOS set to ask"
for a in asks askstoo; do defaults write "me.koki.hako.$a" EnablePasteboardPrivacyDeveloperPreview -bool yes; done
bg HakoAsks reader general main; sleep 3
{ echo "windows: $(./prog /dev/null windows)"; } >>"$log"
at_most 10 screencapture -x -t jpg shot.jpg && sips -Z 900 -s formatOptions 35 shot.jpg >/dev/null
pkill -x HakoAsks; sleep 0.5
bg HakoAsksToo reader general child 3; sleep 4.5
sleep 1
echo "=== picture"; base64 -i shot.jpg
