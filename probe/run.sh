#!/usr/bin/env bash
# A probe, not for merge (DEV-418): see probe.yml.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
LIMIT=300 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
w=$(mktemp -d)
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

  part "copies from apps, with the checks"
  app="$w/Hako.app/Contents"
  mkdir -p "$app/MacOS"
  cp "$hako" "$app/MacOS/hako"
  cat >"$app/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>hako</string><key>CFBundleIdentifier</key><string>me.koki.hako</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
P
  tail -n 2 "$RUNNER_TEMP/checks.log"
  for _ in 1 2 3; do
    HAKO_APP="$w/Hako.app" at_most 80 swift test --package-path checks -c release --no-parallel \
      --filter "Checks/Copying/imageInBrowser" 2>&1 | grep -vE "^\[|Compiling|Building" | tail -n 25
    pkill -x Safari
  done
  shot checks
  pkill -x Safari

  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -f swiftpm-testing-helper
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0
