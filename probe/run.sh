#!/usr/bin/env bash
# A probe, not for merge: whether changing the record of the permissions of macOS
# again and again has it count none any more, and what brings them back.
set -uo pipefail
LIMIT=900 # seconds for all of it, less than timeout-minutes in probe.yml
record="/Library/Application Support/com.apple.TCC/TCC.db"
w=$(mktemp -d)
quick=""
sw_vers

part() { echo "--- $* ($(date +%T))"; }
trusted() {
  osascript -l JavaScript -e 'ObjC.import("ApplicationServices"); $.AXIsProcessTrusted()' 2>&1
}
change() {
  sudo sqlite3 -cmd ".timeout 5000" "$record" "$quick $1" >/dev/null || echo "sqlite3 failed: $1"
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
daemon() { pgrep -f 'tccd system' | head -1; }
opened() { sudo lsof -n -p "$(daemon)" 2>/dev/null | awk 'NR > 1 { n++; if (/TCC\.db/) d++ } END { print n + 0, "files,", d + 0, "of the record" }'; }

broken() {
  part "BROKEN after $1: $(trusted), $(opened)"
  sudo lsof -n -p "$(daemon)" 2>&1 | awk '{ print $4, $5, $NF }' | sort | uniq -c | sort -rn | head -40
  sudo log show --last 25s --info --debug --style compact --predicate 'process == "tccd" OR process == "sqlite3" OR process == "sandboxd" OR process == "kernel"' | cat >"$w/log"
  local first
  first="$(grep -n 'failed to open' "$w/log" | head -1 | cut -d: -f1)"
  echo "the first failure is line ${first:-none} of $(wc -l <"$w/log")"
  if [[ -n "$first" ]]; then
    sed -n "$((first > 25 ? first - 25 : 1)),$((first + 5))p" "$w/log" | cut -c1-330
  fi
  grep -iE 'sqlite|errno|too many|corrupt|locked|busy' "$w/log" | cut -c1-300 | sort -u -k4 | head -20
}
recover() {
  local how pid
  for how in "sudo kill" "sudo kill -9" "sudo launchctl kickstart -k system/com.apple.tccd.system"; do
    pid="$(daemon)"
    if [[ "$how" == *kickstart* ]]; then $how; else $how "$pid"; fi
    echo "$how: status $?"
    for wait in 0 1 2; do
      sleep "$wait"
      echo "  $wait s: $(trusted), tccd $pid is now $(daemon)"
    done
    if [[ "$(trusted)" == true ]]; then return 0; fi
  done
  return 1
}

# usage: rounds <what> <seconds> <pollers> <pragmas>
rounds() {
  local what="$1" end=$((SECONDS + $2)) pollers="$3" i=0 broke=0 jobs=()
  quick="$4"
  rm -f "$w/over" "$w/asked"
  part "$what"
  for ((n = 0; n < pollers; n++)); do ask & jobs+=("$!"); done
  while ((SECONDS < end)); do
    i=$((i + 1))
    forget kTCCServiceAccessibility
    give kTCCServiceAccessibility 2
    give kTCCServiceScreenCapture 2
    if ((i % 10 == 1)); then echo "round $i: $(opened)"; fi
    if [[ "$(trusted)" != true ]]; then
      broke=$((broke + 1))
      broken "$i rounds"
      recover || { echo "nothing brings it back"; break; }
      if ((broke == 3)); then break; fi
    fi
  done
  touch "$w/over"
  wait "${jobs[@]}"
  part "end of $what: broke $broke times in $i rounds"
}

measure() {
  part "before: $(trusted)"
  csrutil status
  state
  rounds "as the checks do, asked all the time" 150 3 ""
  rounds "written without waiting for the disk, asked all the time" 200 3 "pragma synchronous=off; pragma journal_mode=memory;"
  rounds "as the checks do, asked by nobody else" 120 0 ""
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
