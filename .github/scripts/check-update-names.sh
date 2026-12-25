#!/usr/bin/env bash
# Checks which tests of the update check-update.sh runs for the names it is
# given, and that those release.yml gives it are there: a test with another name
# would stop a release halfway.
#
# swift is a stand-in here (swift-stand-ins.sh), so it runs anywhere.
#
# usage: check-update-names.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
root="$scripts/../.."
folder="$(mktemp -d)"
trap 'rm -rf "$folder"' EXIT
export WORKDIR="$folder" TMPDIR="$folder" RUNNER_TEMP="$folder" PATH="$folder/bin:$PATH"
# shellcheck source=.github/scripts/swift-stand-ins.sh
source "$scripts/swift-stand-ins.sh"
# shellcheck source=.github/scripts/swift-checks.sh
source "$scripts/swift-checks.sh"

# With names that begin like another.
cat >"$folder/tests" <<'TESTS'
HakoChecks.Checks/Hotkey/changes()
HakoChecks.Checks/Update/byItself()
HakoChecks.Checks/Update/byItselfAgain()
HakoChecks.Checks/Update/badDownload(_:)
TESTS

# usage: expect <the tests, without "HakoChecks.Checks/Update/"> <names>...
expect() {
  local expected="$1" seen
  shift
  seen="$(list_update_tests "$@" | sed 's|^HakoChecks.Checks/Update/||' | xargs)"
  [[ "$seen" == "$expected" ]] || fail "\"$*\" runs $seen, not $expected"
}
expect "badDownload(_:) byItself() byItselfAgain()"
expect "byItself()" byItself
expect "byItself() badDownload(_:)" byItself badDownload
for name in byIt Hotkey changes ''; do
  if (list_update_tests byItself "$name") >"$folder/output" 2>&1; then fail "the name \"$name\" is taken for a test"; fi
done

given="$(sed -n "s/^ *update-checks: .* && '\([^']*\)' || '' }}$/\1/p" "$root/.github/workflows/release.yml")"
[[ -n "$given" ]] || fail "release.yml names no checks of the update"
for name in $given; do
  grep -q "^ *func $name(" "$checks/Tests/HakoChecks/Update.swift" || fail "release.yml names $name, which is no check of the update"
done
echo "ok: check-update.sh runs the checks it is given the names of, and a release names $given"
