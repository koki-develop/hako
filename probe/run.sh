#!/usr/bin/env bash
# A probe, not for merge (DEV-418): see probe.yml.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
LIMIT=420 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
w=$(mktemp -d)
swiftc -O -swift-version 5 probe/main.swift -o "$w/prog" 2>&1 | grep error:
[[ -x "$w/prog" ]] || exit 1
p="$w/prog"
part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 640 -s formatOptions 30 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
hako=$(find src-tauri/target -type f -name hako -perm -u+x -path '*debug*' ! -path '*/build/*' ! -path '*/deps/*' | head -1)
[[ -n "$hako" ]] || hako=$(find src-tauri/target -type f -name hako -perm -u+x | head -1)
echo "hako: $hako"

measure() {
  part "the tests"
  (cd src-tauri && at_most 120 cargo test --no-fail-fast --lib clipboard:: 2>&1 | grep -vE "^test .* ok$|ERROR CORE" | tail -n 120)

  part "what long images cost, in the process Hako starts for it"
  "$p" text 1200 9000 "$w/text.png"
  "$p" text 1200 30000 "$w/text-longer.png"
  "$p" text 3000 30000 "$w/text-large.png"
  photo=$(find -L "/System/Library/Desktop Pictures" /System/Library/CoreServices/DefaultDesktop.heic -name '*.heic' -size +2M 2>/dev/null | head -1)
  sips -s format png "$photo" --out "$w/photo.png" >/dev/null
  "$p" tile 1200 9000 "$w/photo.png" "$w/photo-long.png"
  "$p" tile 5120 2880 "$w/photo.png" "$w/5k.png"
  for i in text text-longer text-large photo-long 5k; do
    probe/convert.py "$PWD/$hako" "$w/$i.png" "$w/$i-small.png"
    sips -s format tiff "$w/$i.png" --out "$w/$i.tiff" >/dev/null
    probe/convert.py "$PWD/$hako" "$w/$i.tiff" "$w/$i-small.png"
  done
  "$p" crop "$w/text-small.png" 760 400 "$w/crop.png"
  echo "=== picture text-small $(base64 -i "$w/crop.png")"

  part "copies from apps, with the checks"
  app="$w/Hako.app/Contents"
  mkdir -p "$app/MacOS"
  cp "$hako" "$app/MacOS/hako"
  cat >"$app/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>hako</string><key>CFBundleIdentifier</key><string>me.koki.hako</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
P
  tail -n 2 "$RUNNER_TEMP/checks.log"
  HAKO_APP="$w/Hako.app" at_most 150 swift test --package-path checks -c release --no-parallel \
    --filter "Checks/Copying/(screenshot|imageInBrowser|finder|browser)" 2>&1 | grep -vE "^\[|Compiling|Building" | tail -n 60
  shot checks
  pkill -x Safari

  part "Chrome, Copy Image"
  cp "$w/5k-small.png" "$HOME/hako-probe.png"
  echo '<body style="margin:0"><img src="hako-probe.png" alt="a picture">' >"$HOME/hako-probe.html"
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --no-first-run --no-default-browser-check --use-mock-keychain --password-store=basic --user-data-dir="$w/chrome" "file://$HOME/hako-probe.html" >/dev/null 2>&1 &
  sleep 10
  at_most 5 "$p" rightclick 400 400
  sleep 1.2
  at_most 15 osascript -e 'tell application "System Events"' -e 'keystroke "Copy Image"' -e 'delay 0.4' -e 'key code 36' -e 'end tell'
  sleep 2
  at_most 10 "$hako" --read-clipboard "$("$p" count)" | LC_ALL=C grep -a -oE '^\{"(began|image|content|ended)".*\}$|"ended":"[a-z_]+"'
  shot chrome
  pkill -9 -f "Google Chrome"
  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -x prog
  pkill -9 -f "Google Chrome"
  pkill -9 -f swiftpm-testing-helper
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0
