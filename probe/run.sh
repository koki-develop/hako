#!/usr/bin/env bash
# A probe, not for merge: what listing, capturing and bringing forward the
# windows of other apps needs, for DEV-502.
# Only for a Mac of CI, which is thrown away: it changes the permissions.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ ${CI:-} == true && ${GITHUB_ACTIONS:-} == true ]] || exit 1
LIMIT=690 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
xcrun --show-sdk-version
w=$(mktemp -d)
export PROBE_DIR="$w"
swiftc -O -swift-version 5 main.swift -o "$w/probe" 2>&1 | grep -A3 error:
[[ -x $w/probe ]] || exit 1

bundle() { # name
  local a="$w/$1.app"
  mkdir -p "$a/Contents/MacOS"
  cp "$w/probe" "$a/Contents/MacOS/$1"
  plutil -create xml1 "$a/Contents/Info.plist"
  local pair
  for pair in CFBundleIdentifier="me.koki.hako.probe.$1" CFBundleExecutable="$1" CFBundleName="$1" CFBundlePackageType=APPL; do
    plutil -insert "${pair%%=*}" -string "${pair#*=}" "$a/Contents/Info.plist"
  done
  codesign --force --sign - "$a"
}
for name in One Two Own; do bundle "$name"; done

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 1000 -s formatOptions 45 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
db="/Library/Application Support/com.apple.TCC/TCC.db"
allow() { # service
  sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags) values ('$1', 'me.koki.hako.probe.Own', 0, 2, 4, 1, 0)"
}

everything() {
  part "the windows"
  : >"$w/log"
  # The targets, each an app of its own.
  open -n "$w/One.app" --args target One "$w/log"
  open -n "$w/Two.app" --args target Two "$w/log"
  sleep 2
  part setup
  at_most 90 "$w/probe" setup "$w/log"
  if [[ -f $w/mission.jpg ]]; then
    sips -Z 1000 -s formatOptions 45 "$w/mission.jpg" >/dev/null &&
      echo "=== picture mission $(base64 -i "$w/mission.jpg")"
  fi
  # Each device once before anything is repeated.
  part rehearse
  if ! at_most 60 "$w/probe" rehearse "$w/log" || ! at_most 30 "$w/probe" keys "$w/log" once; then
    echo "--- the rehearsal failed, nothing else is tried"
    shot rehearse
    part "what the targets wrote"
    cat "$w/log"
    return 1
  fi
  shot rehearse
  local step
  for step in list capture focus keys many hidden; do
    part "$step"
    at_most 150 "$w/probe" "$step" "$w/log"
    echo "  ended with $?"
    shot "$step"
  done

  # As an app that is allowed by itself, and not by the shell that started it.
  part "an app of its own, not allowed"
  open -n -W --stdout "$w/own1" "$w/Own.app" --args own &
  sleep 6
  shot own-not-allowed
  pkill -x Own
  cat "$w/own1"
  part "an app of its own, allowed"
  allow kTCCServiceScreenCapture
  allow kTCCServiceAccessibility
  open -n -W --stdout "$w/own2" "$w/Own.app" --args own &
  sleep 8
  shot own-allowed
  pkill -x Own
  cat "$w/own2"
  part "what the targets wrote"
  tail -n 400 "$w/log"
  part "end"
}

everything &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -x probe
  kill -9 "$job"
) &
dog=$!
wait "$job"
code=$?
kill "$dog" 2>/dev/null
pkill -x One
pkill -x Two
exit "$code"
