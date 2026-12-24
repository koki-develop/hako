#!/usr/bin/env bash
# Makes checks/times.json anew: the seconds each test of the app takes, which
# check-app.sh shares the tests out by. Each is the median of the last five runs
# that checked what is on main, as the Macs are not equally fast. A test that the
# newest of these runs did not have is left out.
#
# CI does not check on main what passed in its pull request, so the runs of the
# pull requests count too: of each commit of main, from the newest, those of the
# commit itself, and those of the pull request merged as it that checked the same
# files, as git compares them by their tree. The newest is the one of the newest
# commit, and not the one that started last: the daily run can start after that of
# a pull request, and check main without it.
#
# A run whose failed jobs were run again counts once it passed. GitHub gives the
# last run of each job, and one that failed is left out with its times.
#
# It is run by hand, and what it changes is committed. The times being old only
# makes the Macs end further apart.
#
# usage: record-times.sh
set -euo pipefail

wanted=5
times="$(cd "$(dirname "$0")/../../checks" && pwd)/times.json"

repo='repos/{owner}/{repo}'
main="$(gh api "$repo/commits?sha=main&per_page=100" --jq '.[] | [.sha, .commit.tree.sha] | @tsv')"
found=0
took=""
while IFS=$'\t' read -r commit tree; do
  pulls="$(gh api "$repo/commits/$commit/pulls" --jq '.[].head.sha')"
  for head in $commit $pulls; do
    # The runs that call _verify.yml, which has the checks. They say which commit
    # they took it from, which is the one they checked: for a pull request, the
    # one that merges it into main as main was then.
    runs="$(gh api "$repo/actions/runs?head_sha=$head&status=success&per_page=100" \
      --jq '.workflow_runs[] | {checked: (.referenced_workflows[]? | select(.path | contains("/_verify.yml@")) | .sha), id, html_url} | [.checked, .id, .html_url] | @tsv')"
    while IFS=$'\t' read -r checked run url; do
      if [[ -z "$run" ]]; then continue; fi
      if [[ "$checked" != "$commit" ]]; then
        # Apart from the test below, which would take an error for other files.
        checked_tree="$(gh api "$repo/git/commits/$checked" --jq .tree.sha)"
        if [[ "$checked_tree" != "$tree" ]]; then continue; fi
      fi
      jobs="$(gh api "$repo/actions/runs/$run/jobs?per_page=100" --jq '.jobs[] | select(.conclusion == "success" and (.name | contains("/ check ("))) | .id')"
      lines=""
      for job in $jobs; do
        log="$(gh api "$repo/actions/jobs/$job/logs")"
        lines+="$(sed -nE "s/^[^ ]+ took ([0-9.]+ [^ ]+)\$/$found \\1/p" <<<"$log")"$'\n'
      done
      # Without any, the run did not check the app, or is from before the times.
      if [[ "$lines" != *[![:space:]]* ]]; then continue; fi
      echo "read the times of $url"
      took+="$lines"
      found=$((found + 1))
      if ((found == wanted)); then break 3; fi
    done <<<"$runs"
  done
done <<<"$main"
if ((found < wanted)); then
  echo "FAILED: only $found of the last runs that checked what is on main say how long the tests took, not $wanted" >&2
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
