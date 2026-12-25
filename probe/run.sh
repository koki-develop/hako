#!/usr/bin/env bash
# A probe, not for merge: whether changing the record of the permissions of macOS
# again and again has it count none any more, and what brings them back.
set -uo pipefail
LIMIT=900 # seconds for all of it, less than timeout-minutes in probe.yml
record="/Library/Application Support/com.apple.TCC/TCC.db"
w=$(mktemp -d)
sw_vers

part() { echo "--- $* ($(date +%T))"; }
trusted() {
  osascript -l JavaScript -e 'ObjC.import("ApplicationServices"); $.AXIsProcessTrusted()' 2>&1
}
change() {
  sudo sqlite3 -cmd ".timeout 5000" "$record" "$1" || echo "sqlite3 failed: $1"
  notifyutil -p com.apple.tcc.access.changed
}
give() {
  change "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags) values ('$1', 'me.koki.probe', 0, $2, 4, 1, 0)"
}
forget() { change "delete from access where service = '$1' and client = 'me.koki.probe'"; }
state() {
  ps -o pid,user,lstart,etime,command -p "$(pgrep -x tccd | paste -sd, -)"
  sudo sqlite3 "$record" "pragma journal_mode; pragma integrity_check; select count(*) from access"
  sudo ls -la "/Library/Application Support/com.apple.TCC/"
}

ask() { while [[ ! -e "$w/over" ]]; do trusted >>"$w/asked"; done; }

broken() {
  part "BROKEN after change $1: $(trusted)"
  state
  sudo log show --last 1m --info --debug --style compact --predicate 'process == "tccd"' | cat >"$w/log"
  wc -l "$w/log"
  grep -iE 'error|fail|corrupt|sqlite|db|database|reset|disk' "$w/log" | cut -c1-300 | tail -80
  for wait in 1 5 20; do
    sleep "$wait"
    echo "after $wait s more: $(trusted)"
  done
  sudo killall tccd
  for wait in 1 2 5; do
    sleep "$wait"
    echo "after tccd was started anew and $wait s: $(trusted)"
  done
  state
}

measure() {
  part "before"
  echo "trusted: $(trusted)"
  state
  for _ in 1 2 3; do ask & done
  part "changes"
  local i=0 broke=0 end=$((SECONDS + 780))
  while ((SECONDS < end)); do
    i=$((i + 1))
    forget kTCCServiceAccessibility
    give kTCCServiceAccessibility 2
    give kTCCServiceScreenCapture 2
    if [[ "$(trusted)" != true ]]; then
      broke=$((broke + 1))
      broken "$i"
      if ((broke == 3)); then break; fi
    fi
    if ((i % 200 == 0)); then echo "$i rounds ($(date +%T))"; fi
  done
  touch "$w/over"
  part "end: $broke of $i rounds broke it"
  sort "$w/asked" | uniq -c
  part "what a new tccd does when nothing is wrong"
  for _ in 1 2 3; do
    sudo killall tccd
    echo "at once: $(trusted)"
    sleep 1
    echo "after a second: $(trusted)"
  done
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0
