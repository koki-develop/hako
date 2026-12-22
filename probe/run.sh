#!/usr/bin/env bash
# A probe, not for merge (DEV-411).
set -uo pipefail
sw_vers
front="$(lsappinfo info -only name "$(lsappinfo front)")"
echo "VERDICT in front at the start: $front"
[[ "$front" == *Finder* ]] && exit 0
export HAKO_PROBE_LOG="$RUNNER_TEMP/front.log"
: >"$HAKO_PROBE_LOG"
swiftc -swift-version 5 -O probe/observe.swift -o "$RUNNER_TEMP/observe" || exit 1
swiftc -swift-version 5 -O probe/spaces.swift -o "$RUNNER_TEMP/spaces" || exit 1
export HAKO_PROBE_SPACES="$RUNNER_TEMP/spaces"
swift build --package-path checks -c release --build-tests 2>&1 | tail -n 3
mkdir "$RUNNER_TEMP/mount"
hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/mount" "$1" >/dev/null
export HAKO_APP="$RUNNER_TEMP/mount/Hako.app"
echo "=== lsappinfo metainfo"
lsappinfo metainfo
"$RUNNER_TEMP/observe" "$HAKO_PROBE_LOG" &
observer=$!
/usr/bin/log stream --level debug --style compact \
  --predicate '(process IN {"launchservicesd","loginwindow","WindowManager","WindowServer","hako","TextEdit","Calculator"}) AND (NOT (subsystem == "com.apple.xpc")) AND (NOT (eventMessage CONTAINS "MESSAGE: reply")) AND (eventMessage CONTAINS "Process" OR eventMessage CONTAINS[c] "front" OR eventMessage CONTAINS[c] "activ" OR eventMessage CONTAINS[c] "hid")' >"$RUNNER_TEMP/system.log" 2>&1 &
stream=$!
echo "=== who set the next front process"
sudo log show --last boot --info --debug --style compact --predicate '(process == "WindowServer" OR process == "loginwindow" OR process == "launchservicesd" OR process == "Finder") AND (eventMessage CONTAINS[c] "nextFront" OR eventMessage CONTAINS[c] "next front" OR eventMessage CONTAINS "SETFRONT" OR eventMessage CONTAINS "Changed front application")' | cut -c1-400 | head -n 80
echo "=== apps at the start"
lsappinfo list | grep -E '^ *[0-9]+\)|type=' | paste - - | cut -c1-160
lsappinfo info -app Accessibility | head -n 30
HAKO_CHECKS_PROGRESS="$RUNNER_TEMP/progress.txt" \
  swift test --package-path checks -c release --skip-build --no-parallel --filter FrontProbe >"$RUNNER_TEMP/test.txt" 2>&1
kill "$stream"
kill "$observer"
echo "=== test"
grep -E '^(✔|✘) Test "' "$RUNNER_TEMP/test.txt" | cut -c1-200
echo "=== verdicts"
grep VERDICT "$HAKO_PROBE_LOG"
echo "=== log"
cat "$HAKO_PROBE_LOG"
echo "=== system log after Command+H, first and second time of each way"
wc -l "$RUNNER_TEMP/system.log"
python3 - "$HAKO_PROBE_LOG" "$RUNNER_TEMP/system.log" <<'P'
import datetime, re, sys
marks, seen, way = [], {}, ""
for line in open(sys.argv[1]):
    m = re.match(r"([0-9.]+) === round .* (\w+)$", line)
    if m: way = m[2]
    m = re.match(r"([0-9.]+) Command\+H", line)
    if m:
        seen[way] = seen.get(way, 0) + 1
        if seen[way] <= 1: marks.append((float(m[1]), way))
lines = []
for line in open(sys.argv[2], errors="replace"):
    m = re.match(r"(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d+)", line)
    if m:
        t = datetime.datetime.fromisoformat(m[1]).timestamp()
        lines.append((t, line.rstrip()))
for t, way in marks:
    print("-----", way, t)
    n = 0
    for u, line in lines:
        if t + 0.2 <= u <= t + 1.5:
            n += 1
            if n <= 900: print(line[11:460])
P
