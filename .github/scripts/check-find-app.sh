#!/usr/bin/env bash
# Checks when find-app.sh has the checks use an app that was signed before: only
# when what it was made from is what is checked out. With an app made from
# anything else, a check could pass on a Hako that does not have the change.
#
# It reads the index of this repository, and changes only a copy of it. gh is a
# stand-in, which answers from a file.
#
# usage: check-find-app.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
cd "$scripts/../.."
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
export WORKDIR="$workdir" PATH="$workdir/bin:$PATH" GITHUB_OUTPUT="$workdir/outputs"
index="$(git rev-parse --path-format=absolute --git-path index)"
export GIT_INDEX_FILE="$workdir/index"

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

fingerprint() {
  "$scripts/app-fingerprint.sh"
}
reset() {
  cp "$index" "$GIT_INDEX_FILE"
}
# Puts other content at a path, new or not.
change() {
  git update-index --add --cacheinfo "100644,$(printf '%040d' 1),$1"
}

reset
base="$(fingerprint)"
[[ "$base" =~ ^[0-9a-f]{40}$ ]] || fail "the fingerprint is \"$base\""

# usage: expect <same|other> <paths that change>
expect() {
  local expected="$1" seen=same path
  shift
  reset
  for path in "$@"; do change "$path"; done
  if [[ "$(fingerprint)" != "$base" ]]; then seen=other; fi
  [[ "$seen" == "$expected" ]] || fail "after a change to $*, the app counts as the $seen one, not the $expected one"
}
expect same checks/Tests/HakoChecks/Hotkey.swift checks/New.swift README.md ARCHITECTURE.md AGENTS.md src/AGENTS.md src/DESIGN.md src/DESIGN-REASONS.md .github/pull_request_template.md src-tauri/CLAUDE.md site/index.html
expect same .github/scripts/check-app.sh .github/scripts/swift-checks.sh .github/scripts/find-app.sh .github/scripts/measure-load.sh .github/scripts/compare-load.sh
expect same .github/workflows/_verify.yml .github/workflows/ci.yml .github/workflows/check-named.yml .github/workflows/check-rust.yml .github/workflows/load.yml .github/workflows/pages.yml
for path in src/main.tsx launcher.html public/settings.svg vite.config.ts bun.lock mise.toml new-file \
  src-tauri/src/lib.rs src-tauri/Cargo.lock src-tauri/signing/Hako.entitlements src-tauri/signing/Hako.provisionprofile \
  src/README.md src/bots/DESIGN.md src/checks/new.ts src/check-new.sh .github/scripts/new.sh .github/workflows/new.yml .github/workflows/_app.yml .github/workflows/actions.lock; do
  expect other "$path"
done
reset
git update-index --force-remove package.json
[[ "$(fingerprint)" != "$base" ]] || fail "without package.json, the app counts as the same"
reset
git update-index --chmod=-x .github/scripts/sign.sh
[[ "$(fingerprint)" != "$base" ]] || fail "with sign.sh not executable, the app counts as the same"

# Everything _app.yml uses has to count, or the app would change unseen. A file
# is used when one that is used names it, other than in a comment or, in
# app-fingerprint.sh, to leave it out.
used=(.github/workflows/_app.yml)
for ((i = 0; i < ${#used[@]}; i++)); do
  text="$(sed '/^ *#/d; /:(exclude/d' "${used[i]}")"
  while IFS= read -r file; do
    name="${file##*/}"
    if [[ "$name" == action.yml ]]; then name="${file%/action.yml}"; fi
    if [[ " ${used[*]} " != *" $file "* && "$text" == *"$name"* ]]; then used+=("$file"); fi
  done < <(git ls-files -- '.github/*.sh' '.github/*.yml')
done
[[ " ${used[*]} " == *" .github/scripts/sign.sh "* && " ${used[*]} " == *" .github/actions/setup/action.yml "* ]] ||
  fail "_app.yml is not seen to use sign.sh and setup, but only ${used[*]}"
for file in "${used[@]}"; do expect other "$file"; done
reset

mkdir "$workdir/bin"
cat >"$workdir/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
echo "$2" >"$WORKDIR/asked"
[[ -f "$WORKDIR/artifacts.json" ]] || { echo "gh: HTTP 503" >&2 && exit 1; }
[[ "$3" == --jq ]]
jq -r "$4" "$WORKDIR/artifacts.json"
GH
chmod +x "$workdir/bin/gh"
# usage: artifact <run> <when it was made> <expired> <the repository it is from>
artifact() {
  jq -n --argjson run "$1" --arg created "2026-12-$2T00:00:00Z" --argjson expired "$3" --argjson from "$4" '
    {created_at: $created, expired: $expired,
     workflow_run: {id: $run, head_sha: "commit-of-\($run)", repository_id: 1, head_repository_id: $from}}'
}
# usage: expect_app <the run whose app it is to use, or none> <what> [artifact...]
expect_app() {
  local run="$1" what="$2" expected
  shift 2
  printf '%s\n' "$@" | jq -s '{artifacts: .}' >"$workdir/artifacts.json"
  : >"$GITHUB_OUTPUT"
  "$scripts/find-app.sh" >"$workdir/output" 2>&1 || fail "it fails with $what: $(<"$workdir/output")"
  expected="name=hako-app-$base"
  if [[ -n "$run" ]]; then expected+=$'\n'"run=$run"$'\n'"commit=commit-of-$run"; fi
  [[ "$(<"$GITHUB_OUTPUT")" == "$expected" ]] || fail "with $what, it gives: $(<"$GITHUB_OUTPUT")"
}
expect_app 5 "one app" "$(artifact 5 10 false 1)"
[[ "$(<"$workdir/asked")" == *"/actions/artifacts?name=hako-app-$base&"* ]] || fail "it asks for $(<"$workdir/asked")"
expect_app 7 "two apps, the newest last" "$(artifact 5 10 false 1)" "$(artifact 7 12 false 1)"
expect_app 7 "two apps, the newest first" "$(artifact 7 12 false 1)" "$(artifact 5 10 false 1)"
expect_app 5 "a newer app that has expired" "$(artifact 7 12 true 1)" "$(artifact 5 10 false 1)"
expect_app 5 "a newer app of a fork" "$(artifact 7 12 false 2)" "$(artifact 5 10 false 1)"
expect_app "" "an app of a fork alone" "$(artifact 7 12 false 2)"
expect_app "" "no app"
rm "$workdir/artifacts.json"
: >"$GITHUB_OUTPUT"
if "$scripts/find-app.sh" >"$workdir/output" 2>&1; then fail "it goes on when GitHub does not answer"; fi

echo "ok: find-app.sh takes an app made from what is checked out, and no other"
