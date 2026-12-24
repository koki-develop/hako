#!/usr/bin/env bash
# PROBE, not for merge: writes each phrase VoiceOver says to a file, with the time.
set -uo pipefail
[[ "${CI:-}" == true ]] || exit 1
last=""
while true; do
  phrase="$(perl -e 'alarm shift; exec @ARGV' 5 osascript -e 'tell application "VoiceOver" to return content of last phrase' 2>&1)"
  [[ "$phrase" == "$last" ]] && continue
  last="$phrase"
  echo "$(perl -MTime::HiRes=time -e 'printf qq(%.2f), time') VO: ${phrase//$'\n'/ / }" >>"$1"
done
