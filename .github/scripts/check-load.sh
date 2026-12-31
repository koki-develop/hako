#!/usr/bin/env bash
# Checks when compare-load.sh takes a new Hako for one that takes more of the Mac than
# an old one, and that measure-load.sh measures the two in turn. One that calls out for
# chance is soon read by nobody, and one that says nothing lets Hako grow heavy.
#
# The tools of macOS are stand-ins here (swift-stand-ins.sh), so it runs anywhere.
#
# usage: check-load.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
workdir="$(mktemp -d)"
# measure-load.sh leaves the folder of an app read-only.
trap 'chmod -R u+w "$workdir"; rm -rf "$workdir"' EXIT
export WORKDIR="$workdir" TMPDIR="$workdir" RUNNER_TEMP="$workdir" PATH="$workdir/bin:$PATH"
export GITHUB_STEP_SUMMARY="$workdir/summary"

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' "$workdir/output" >&2
  exit 1
}

# usage: numbers <what is measured> <those of the old one, by round> <those of the new one>
numbers() {
  jq -nc --arg measure "$1" --arg base "$2" --arg new "$3" '
    {$base, $new} | to_entries[] | .key as $version | .value | split(" ") | to_entries[]
    | {round: (.key + 1), $version, scene: "rest", part: "hako", $measure, value: (.value | tonumber)}'
}
# usage: expect <more or same> <what it is about> <the numbers>...
expect() {
  local expected="$1" what="$2" seen="same"
  shift 2
  printf '%s\n' "$@" >"$workdir/numbers"
  "$scripts/compare-load.sh" "$workdir/numbers" >"$workdir/output" 2>&1 || fail "it fails with $what"
  if grep -q '^more: ' "$workdir/output"; then seen="more"; fi
  [[ "$seen" == "$expected" ]] || fail "with $what, the new one counts as $seen, not $expected"
}
few="1.5 1.6 1.7 1.6 1.4"
expect same "the same numbers" "$(numbers cpu "$few" "$few")"
expect more "a fifth more" "$(numbers cpu "2 2.1 2.2 2 1.9" "2.4 2.55 2.7 2.4 2.3")"
expect same "half as much" "$(numbers cpu "2.3 2.4 2.6 2.4 2.1" "$few")"
expect same "a sixth more of WindowServer" "$(numbers cpu "20 20 20 20 20" "23.4 23.4 23.4 23.4 23.4" | sed 's/"hako"/"screen"/')"
expect more "a sixth more" "$(numbers cpu "20 20 20 20 20" "23.4 23.4 23.4 23.4 23.4")"
expect more "a quarter more of WindowServer" "$(numbers cpu "20 20 20 20 20" "25 25 25 25 25" | sed 's/"hako"/"screen"/')"
expect same "an eighth more" "$(numbers cpu "20 20 20 20 20" "22.4 22.4 22.4 22.4 22.4")"
expect more "one round that was no more" "$(numbers cpu "$few" "2.3 2.4 1.7 2.4 2.1")"
# As measured on a Mac: 3.3 % in both, when each is taken by itself.
expect same "a round far the other way" "$(numbers cpu "2.83 3.41 4.24 3.26 2.28" "3.32 3.96 3.34 3.8 3.09")"
expect same "two rounds that were no more" "$(numbers cpu "$few" "2.3 1.6 1.7 2.4 2.1")"
# The Mac was twice as fast from the third round on.
expect more "a Mac that gets faster" "$(numbers cpu "4 4 2 2 2" "5.6 5.6 2.8 2.8 2.8")"
expect same "twice next to nothing" "$(numbers cpu "0.1 0.1 0.1 0.1 0.1" "0.2 0.2 0.2 0.2 0.2")"
expect more "something where there was nothing" "$(numbers cpu "0 0 0 0 0" "2 2 2 2 2")"
expect more "8% more memory" "$(numbers memory "50 51 50 52 50" "54 55.1 54 56.2 54")"
expect same "6% more memory" "$(numbers memory "200 200 200 200 200" "212 212 212 212 212")"
expect same "a fifth more of little memory" "$(numbers memory "12 12 12 12 12" "14.5 14.5 14.5 14.5 14.5")"
expect more "an eighth more wakeups" "$(numbers wakeups "80 81 80 82 80" "90 91 92 93 90")"
expect same "a sixteenth more wakeups" "$(numbers wakeups "160 160 160 160 160" "170 170 170 170 170")"
expect same "twice as many of few wakeups" "$(numbers wakeups "2 2 2 2 2" "4 4 4 4 4")"
expect same "a start that takes a tenth more" "$(numbers start "2000 2000 2000 2000 2000" "2200 2200 2200 2200 2200")"
expect same "a start that takes 90 ms more" "$(numbers start "300 300 300 300 300" "390 390 390 390 390")"
expect more "a start that takes a fifth more" "$(numbers start "2000 2000 2000 2000 2000" "2400 2400 2400 2400 2400")"
expect same "a tenth more each time" "$(numbers each "50 50 50 50 50" "55 55 55 55 55")"
expect same "2 ms more each time" "$(numbers each "5 5 5 5 5" "7 7 7 7 7")"
expect more "a fifth more each time" "$(numbers each "50 50 50 50 50" "60 60 60 60 60")"
expect more "one thing that is more among others" "$(numbers cpu "$few" "$few")" "$(numbers memory "80 80 80 80 80" "99 99 99 99 99")"
[[ "$(grep -c '^more: rest, hako, memory: 80 MB to 99 MB$' "$workdir/output")" == 1 && "$(grep -c '^more: ' "$workdir/output")" == 1 ]] ||
  fail "it does not name the one thing that is more"
grep -qxF '| rest | hako | processor | 1.6 % | 1.6 % |  |' "$workdir/output" || fail "the table lacks what is the same"
for bad in "" "$(numbers cpu "1 2 3" "1 2")" "$(numbers cpu "1 2" "1 2" | grep base)" "$(numbers speed 1 1)" "{"; do
  printf '%s' "$bad" >"$workdir/numbers"
  if "$scripts/compare-load.sh" "$workdir/numbers" >"$workdir/output" 2>&1; then fail "it passes with: $bad"; fi
done

# shellcheck source=.github/scripts/swift-stand-ins.sh
source "$scripts/swift-stand-ins.sh"
cat >"$workdir/tests" <<'TESTS'
HakoChecks.Checks/Hotkey/changes()
HakoChecks.Checks/Load/launcher()
HakoChecks.Checks/Load/bots()
HakoChecks.Checks/Update/byItself()
TESTS
# A disk image has the Hako with its own name in it.
cat >"$workdir/bin/diskutil" <<'DISKUTIL'
#!/usr/bin/env bash
if [[ "$1 $2" == "image attach" ]]; then
  mkdir "$6/Hako.app"
  echo "$7" >"$6/Hako.app/name"
fi
DISKUTIL
cat >"$workdir/bin/ditto" <<'DITTO'
#!/usr/bin/env bash
cp -R "$1" "$2"
DITTO
# What each Hako takes is in $OLD or $NEW: a number for each time it is measured, the
# last of which goes for those after it too.
cat >"$workdir/bin/says" <<'SAYS'
#!/usr/bin/env bash
name="$(<"$HAKO_APP/name")"
if [[ "$1" != "launcher()" ]]; then exit; fi
echo "$name" >>"$WORKDIR/turns"
read -ra takes <<<"$([[ "$name" == new.dmg ]] && echo "$NEW" || echo "$OLD")"
time="$(grep -c "^$name$" "$WORKDIR/turns")"
echo "load rest hako cpu ${takes[time <= ${#takes[@]} ? time - 1 : ${#takes[@]} - 1]}"
echo "ok: Hako is at rest"
SAYS
chmod +x "$workdir"/bin/*

measure() {
  : >"$workdir/ran"
  : >"$workdir/turns"
  : >"$workdir/summary"
  "$scripts/measure-load.sh" old.dmg new.dmg "$workdir/measured" >"$workdir/output" 2>&1
}
# usage: expect_turns <how many times both were measured>
expect_turns() {
  [[ "$(sort "$workdir/turns" | uniq -c | xargs)" == "$1 new.dmg $1 old.dmg" ]] || fail "the two are not measured $1 times each"
}
OLD=2 NEW=2 measure || fail "it fails when both take the same"
expect_turns 6
[[ "$(xargs <"$workdir/turns")" == "old.dmg new.dmg old.dmg new.dmg new.dmg old.dmg old.dmg new.dmg new.dmg old.dmg old.dmg new.dmg" ]] || fail "the same one goes first in each round"
[[ "$(jq -s 'length' "$workdir/measured")" == 10 ]] || fail "the round that does not count is kept"
grep -qxF '| rest | hako | processor | 2 % | 2 % |  |' "$workdir/summary" || fail "the summary lacks the table"
if grep -q Hotkey "$workdir/ran" || grep -q Update "$workdir/ran"; then fail "it runs tests that measure nothing"; fi

if OLD=2 NEW=4 measure; then fail "it passes when the new one takes more"; fi
expect_turns 6
grep -qxF 'more: rest, hako, processor: 2 % to 4 %' "$workdir/output" || fail "it does not say what is more"
OLD=2 NEW="9 2" measure || fail "it fails for the start that does not count"
[[ "$(grep -c "/Load/bots" "$workdir/ran")" == 10 ]] || fail "the start that does not count takes more than one test"

# A test that fails once goes again, and not for ever.
VERDICT="passed failed passed" OLD=2 NEW=2 measure || fail "it fails when a test failed once"
[[ "$(jq -s 'length' "$workdir/measured")" == 10 ]] || fail "what a test that failed measured is kept"
if VERDICT=failed OLD=2 NEW=2 measure; then fail "it passes when the tests fail"; fi
grep -q '^FAILED: the old one could not be measured' "$workdir/output" || fail "it does not say which one could not be measured"

[[ "$(grep -c '^try ' "$workdir/output")" == 2 ]] || fail "a test that always fails does not go twice"

version="$(<"$scripts/../../checks/load-base.txt")"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "checks/load-base.txt is not a version: $version"
echo "ok: a new Hako counts as heavier when it is, and not by chance"
