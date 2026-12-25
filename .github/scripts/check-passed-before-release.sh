#!/usr/bin/env bash
# Checks for which commits of a release passed-before-release.sh says that what
# is in them passed already, on a repository made here, with a gh that answers
# for the runs of the morning and a passed-in-pull-request.sh that answers for
# the pull requests (its own check is check-passed-in-pull-request.sh). A release
# it says so of by mistake is offered to everyone without the app being checked.
#
# usage: check-passed-before-release.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
export PATH="$workdir/bin:$PATH" GITHUB_REPOSITORY=koki-develop/hako
# The settings of whoever runs this, such as signing, are left out.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' "$workdir/output" >&2
  exit 1
}

mkdir "$workdir"/{bin,scripts,repository}
cp "$scripts"/{passed-before-release,documents}.sh "$workdir/scripts"
cat >"$workdir/scripts/passed-in-pull-request.sh" <<'PASSED'
#!/usr/bin/env bash
# passed has the subject of each commit whose pull request passed.
set -euo pipefail
subject="$(git log -1 --format=%s "$1")"
if ! grep -qxF "$subject" "$(dirname "$0")/../passed"; then
  echo "Everything runs: the pull request of \"$subject\" did not pass."
  exit 1
fi
echo "The app is not checked again: the pull request of \"$subject\" passed."
PASSED
cat >"$workdir/bin/gh" <<'GH'
#!/usr/bin/env bash
# Answers `gh api` with daily.json, the runs of the morning from the newest on,
# each with its jobs. As GitHub does, it gives the jobs of the last attempt
# unless asked for all.
set -euo pipefail
cd "$(dirname "$0")/.."
while (($# > 0)); do
  case "$1" in
  --jq) filter="$2" && shift ;;
  -X | -f | -F) shift ;;
  repos/*) path="${1#repos/koki-develop/hako/}" ;;
  esac
  shift
done
case "$path" in
actions/workflows/daily.yml/runs) jq '{workflow_runs: .}' daily.json ;;
actions/runs/*/jobs*)
  if [[ -e no-jobs ]]; then echo "gh: HTTP 502" >&2 && exit 1; fi
  if [[ "$path" == *filter=all* ]]; then all=true; else all=false; fi
  jq --arg id "$(cut -d/ -f3 <<<"$path")" --argjson all "$all" \
    '{jobs: (.[] | select(.id == ($id | tonumber)).jobs | (map(.run_attempt) | max) as $last | map(select($all or .run_attempt == $last)))}' daily.json
  ;;
*) echo "gh: no answer for $path" >&2 && exit 1 ;;
esac | jq -r "$filter"
GH
chmod +x "$workdir/bin/gh" "$workdir/scripts/passed-in-pull-request.sh"

# usage: daily <the conclusion of the run>=<of its jobs, an attempt each>... from
# the newest run on: "none" is still going.
daily() {
  local id=100 run
  for run in "$@"; do
    id=$((id - 1))
    jq -n --argjson id "$id" --arg conclusion "${run%%=*}" --arg jobs "${run#*=}" 'def of: if . == "none" then null else . end;
      {$id, html_url: "https://github.com/run/\($id)", conclusion: ($conclusion | of),
      jobs: [$jobs / "," | to_entries[] | {run_attempt: (.key + 1), conclusion: (.value | of)}]}'
  done | jq -s . >"$workdir/daily.json"
}

cd "$workdir/repository"
commit() {
  git add --all
  git commit --quiet --allow-empty --message "$1"
}

# Every case starts from code whose pull request passed, and a morning that passed.
start() {
  rm -rf .git ./* .release-please-manifest.json "$workdir/no-jobs"
  git init --quiet
  git config user.name check
  git config user.email check@example.com
  mkdir src
  echo code >src/main.ts
  echo '# Hako' | tee README.md AGENTS.md CHANGELOG.md >/dev/null
  echo '{"name": "hako", "version": "0.1.0", "scripts": {"dev": "vite"}}' >package.json
  echo '{".": "0.1.0"}' >.release-please-manifest.json
  commit first
  echo more >>src/main.ts
  commit code
  echo code >"$workdir/passed"
  daily success=success
}

# What release-please changes.
bump() {
  sed -i.bak 's/0\.1\.0/0.2.0/' package.json .release-please-manifest.json
  rm package.json.bak .release-please-manifest.json.bak
  echo '## 0.2.0' >>CHANGELOG.md
}

# usage: expect <0, or 1 for any other> <what> <a part of the only line it says> [<commit>]
expect() {
  local status=0
  "$workdir/scripts/passed-before-release.sh" "${4:-HEAD}" >"$workdir/output" 2>"$workdir/errors" || status=1
  [[ "$status" == "$1" ]] || fail "$2: it ends with $status, not $1"
  [[ "$(wc -l <"$workdir/output")" -eq 1 ]] || fail "$2: it does not say one line"
  grep -qF "$3" "$workdir/output" || fail "$2: it does not say \"$3\""
}
passes() { expect 0 "$1" "The app is not checked again: the pull request of \"code\" passed."; }
runs() { expect 1 "$1" "Everything runs: $2"; }

start
bump && commit release
passes "a release of code that passed"

start
echo more >>AGENTS.md && commit "documents alone"
echo more >>README.md && commit "more documents"
bump && commit release
passes "a release after documents alone"

start
daily none=none success=success
bump && commit release
passes "a release while the checks of the morning go on"
daily success=success failure=failure
passes "a release after a morning that passed again"

start
bump && echo more >>src/main.ts && commit release
runs "a release with code in it" "the release changes more than the version: src/main.ts"

start
bump && echo more >>README.md && commit release
runs "a release with a document in it" "the release changes more than the version: README.md"

start
bump && sed -i.bak 's/vite/vite --host/' package.json && rm package.json.bak && commit release
runs "a release that changes a script" "package.json changes in more than its version"

start
bump && echo '{".": "0.2.0", "other": "1.0.0"}' >.release-please-manifest.json && commit release
runs "a release of one more package" ".release-please-manifest.json changes in more than its version"

start
bump && echo '}' >>package.json && commit release
runs "a release whose package.json is broken" "a command failed, as the log says"

for file in package.json .release-please-manifest.json CHANGELOG.md; do
  start
  bump && rm "$file" && commit release
  runs "a release that deletes $file" "the release changes more than the version: $file"
done

start
echo more >>src/main.ts && commit "other code"
bump && commit release
runs "a release of code that did not pass" "the pull request of \"other code\" did not pass"

start
echo more >>src/main.ts && commit "other code"
echo more >>AGENTS.md && commit "documents alone"
bump && commit release
runs "a release after documents and code that did not pass" "the pull request of \"other code\" did not pass"

# usage: morning <what> <a part of the reason> <the runs, as daily takes them>...
morning() {
  start
  bump && commit release
  daily "${@:3}"
  runs "$1" "$2"
}
failed="the checks of the morning failed on main, in https://github.com/run/99"
morning "a morning that failed" "$failed" failure=failure success=success
morning "a morning that ran out of its time" "$failed" cancelled=cancelled success=success
morning "a morning that passed when it was run again" "$failed" success=failure,success success=success
morning "a morning that ran out of its time and passed when it was run again" "$failed" success=cancelled,success success=success
morning "a morning that failed and is run again" "$failed" none=failure,none success=success
morning "a morning without a job" "$failed" startup_failure= success=success
morning "mornings that all go on" "the checks of the morning have not passed on main" none=none none=none
daily
runs "no morning at all" "the checks of the morning have not passed on main"
rm "$workdir/daily.json"
runs "a morning GitHub does not give" "a command failed, as the log says"
daily success=success
touch "$workdir/no-jobs"
runs "a morning GitHub does not give the jobs of" "a command failed, as the log says"

start
expect 1 "a commit with none before it in the checkout" "Everything runs: the commit before " "$(git rev-list --max-parents=0 HEAD)"

echo "ok: only a release that adds a version to what passed counts as passed"
