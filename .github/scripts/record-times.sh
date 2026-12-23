#!/usr/bin/env bash
# Makes checks/times.json anew: the seconds each test of the app takes, which
# check-app.sh shares the tests out by. Each is the median of the last five runs
# on main that ran the tests, as the Macs are not equally fast. These are runs of
# any workflow: CI does not check on main what passed in its pull request, while
# the daily run and a release always do. A test that the newest of these runs did
# not have is left out.
#
# It is run by hand, and what it changes is committed. The times being old only
# makes the Macs end further apart.
#
# usage: record-times.sh
set -euo pipefail

wanted=5
times="$(cd "$(dirname "$0")/../../checks" && pwd)/times.json"

actions='repos/{owner}/{repo}/actions'
runs="$(for workflow in ci daily release; do
  gh api "$actions/workflows/$workflow.yml/runs?branch=main&status=success&per_page=100" --jq '.workflow_runs[] | [.created_at, .id] | @tsv' || exit
done | sort -r | cut -f2)"
found=0
took=""
for run in $runs; do
  jobs="$(gh api "$actions/runs/$run/jobs?per_page=100" --jq '.jobs[] | select(.conclusion == "success" and (.name | contains("/ check ("))) | .id')"
  lines=""
  for job in $jobs; do
    log="$(gh api "$actions/jobs/$job/logs")"
    lines+="$(sed -nE "s/^[^ ]+ took ([0-9.]+ [^ ]+)\$/$found \\1/p" <<<"$log")"$'\n'
  done
  # Without any, the run did not check the app, or is from before the times.
  if [[ "$lines" == *[![:space:]]* ]]; then
    took+="$lines"
    found=$((found + 1))
  fi
  if ((found == wanted)); then break; fi
done
if ((found < wanted)); then
  echo "FAILED: only $found of the last runs on main say how long the tests took, not $wanted" >&2
  exit 1
fi

made="$(jq -Rn '
  [inputs | select(. != "") / " " | {run: .[0], seconds: (.[1] | tonumber), id: .[2]}]
  | group_by(.id)
  | map(select(any(.run == "0")))
  | map({
      key: .[0].id,
      value: (map(.seconds) | sort | (.[(length - 1) / 2 | floor] + .[length / 2 | floor]) / 2 | round)
    })
  | from_entries' <<<"$took")"
echo "$made" >"$times"
echo "ok: recorded the seconds of $(jq length "$times") tests in checks/times.json"
