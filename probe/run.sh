#!/usr/bin/env bash
# A probe, not for merge (DEV-416): where the checks of before stopped, and why
# nothing is copied in the browser.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
w=$(mktemp -d)

at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
part() { echo "--- $* ($(date +%T))"; }
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 640 -s formatOptions 30 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}

# Runs checks, and shows where each process is once nothing happened for 40
# seconds, which is longer than any of them waits.
watched() {
  local package=$1 filter=$2 progress size=-1 now still=0 job name
  progress="$w/progress-$RANDOM.txt"
  touch "$progress"
  part "$package: $filter"
  HAKO_CHECKS_PROGRESS="$progress" swift test --package-path "$package" -c release --skip-build \
    --no-parallel --filter "$filter" >"$progress.out" 2>&1 &
  job=$!
  while kill -0 "$job" 2>/dev/null; do
    sleep 1
    now=$(stat -f %z "$progress")
    if [[ "$now" == "$size" ]]; then still=$((still + 1)); else still=0; fi
    size=$now
    if ((still == 40)); then
      echo "+++ it stopped"
      ps -o pid,ppid,stat,etime,sigmask,command -p "$(pgrep -d, -f "swiftpm-testing|osascript|read-clipboard")"
      for name in swiftpm-testing-helper osascript; do
        for pid in $(pgrep -f "$name"); do
          echo "+++ sample of $pid ($name)"
          sudo sample "$pid" 1 -mayDie 2>/dev/null | sed -n '/^Call graph/,/^Total number/p' | cut -c1-220 | head -n 160
          sudo lsof -p "$pid" 2>/dev/null | grep -E "PIPE|FIFO"
        done
      done
      pkill -9 -f swiftpm-testing-helper
      pkill -9 osascript
    fi
  done
  wait "$job"
  part "ended with $?"
  grep -E "✔ Test|✘|error:" "$progress.out"
  cat "$progress"
}

browser() {
  part "the browser by hand"
  xcrun swiftc -O -swift-version 5 probe/main.swift -o "$w/keys" 2>&1 | grep error:
  cat >"$w/page.html" <<'PAGE'
<meta charset="utf-8"><p>Hako</p>
<script>
document.addEventListener("copy", (event) => {
    event.preventDefault();
    event.clipboardData.setData("text/plain", "from the page");
    event.clipboardData.setData("text/html", "from the <b>page</b>");
    event.clipboardData.setData("application/x-hako-check", "blocks of the page");
});
</script>
PAGE
  echo '<meta charset="utf-8"><p>Hako without a script</p>' >"$w/plain.html"
  for page in page plain; do
    at_most 20 open -b com.apple.Safari "$w/$page.html"
    sleep 5
    shot "$page, opened"
    at_most 20 "$w/keys" "$page"
    shot "$page, after the keys"
    at_most 20 "$w/keys" "$page" click
    shot "$page, after a click and the keys"
  done
}

sw_vers | sed -n 2p
echo "the browser: $(at_most 20 swift -e 'import AppKit; print(NSWorkspace.shared.urlForApplication(toOpen: URL(string: "https://github.com")!)?.path ?? "none")')"
swift build --package-path before/checks -c release --build-tests 2>&1 | tail -n 1
mkdir mounted
hdiutil attach -readonly -nobrowse -mountpoint mounted dmg/*.dmg >/dev/null
export HAKO_APP="$PWD/mounted/Hako.app"
watched before/checks "Checks/Copying/(allowed|hanging)"
watched before/checks "Checks/Copying/lateAndSlow"
browser
exit 0
