#!/usr/bin/env bash
# Checks that nothing the jobs on macOS of _verify.yml use is left out by
# unused-on-macos.sh. A change to a file that is there by mistake reaches main, and
# a release, without the app being checked.
#
# usage: check-unused-on-macos.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=.github/scripts/unused-on-macos.sh
source "$scripts/unused-on-macos.sh"
# shellcheck source=.github/scripts/used-files.sh
source "$scripts/used-files.sh"
cd "$scripts/../.."
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

counted="$(git ls-files -- . "${used_on_macos[@]}")"
# usage: counts <file>
counts() {
  grep -qxF -- "$1" <<<"$counted"
}

# The jobs of _verify.yml, without those on Linux.
awk '
  function flush() { if (job !~ /\n    runs-on: ubuntu-latest\n/) printf "%s", job; job = "" }
  /^  [^ #]/ { flush() }
  { job = job $0 "\n" }
  END { flush() }
' .github/workflows/_verify.yml >"$workdir/jobs"
# The app, its tests and the checks can use a script too. The git hooks run on
# whatever a commit is made on, and never in CI.
git grep -hIE '\.(sh|yml)|\.github' -- . "${without_documents[@]}" ':(exclude).github' ':(exclude)lefthook.yml' >"$workdir/rest"

found="$(used_files "$workdir/jobs" "$workdir/rest")"
for file in .github/workflows/_app.yml .github/actions/rust-cache/action.yml \
  .github/scripts/{sign,swift-checks,check-app,check-update,sign-update,verify-update,check-licenses,app-fingerprint,unused-on-macos,documents}.sh; do
  grep -qxF "$file" <<<"$found" || fail "the jobs on macOS are not seen to use $file, but only ${found//$'\n'/, }"
done
if grep -qxF .github/scripts/check-only-docs.sh <<<"$found"; then fail "a job on Linux counts as one on macOS"; fi

while IFS= read -r file; do
  counts "$file" || fail "$file is in unused-on-macos.sh, but a job on macOS uses it"
done <<<"$found"
for file in .github/workflows/{ci,_verify}.yml .github/workflows/actions.lock mise.toml package.json bun.lock \
  src/launcher/main.tsx src-tauri/src/lib.rs src-tauri/Cargo.lock checks/times.json checks/Tests/HakoChecks/Load.swift; do
  counts "$file" || fail "$file is in unused-on-macos.sh, or is no more"
done

# Only what .github has is looked for above.
for pathspec in "${used_on_macos[@]:${#without_documents[@]}}"; do
  [[ "$pathspec" == ':(exclude).github/'* ]] || fail "$pathspec is no file of .github, and nothing checks whether a job on macOS uses it"
done

# A name that is left behind would leave out whatever takes it next.
for pathspec in "${used_on_macos[@]}"; do
  [[ -n "$(git ls-files -- "${pathspec/exclude/top}")" ]] || fail "nothing is at $pathspec"
done

echo "ok: unused-on-macos.sh leaves out nothing that a job on macOS uses"
