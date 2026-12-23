# shellcheck shell=bash
# What the scripts that run the Swift tests in checks/ share. It is sourced,
# not run: check-app.sh checks the app a run built, and check-update.sh updates
# an old one to it.
#
# A check that fails leaves what the screen and Hako looked like in
# $RUNNER_TEMP/check-evidence (or a temporary folder away from CI), which CI
# keeps.

checks="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../checks" && pwd)"
workdir="$(mktemp -d)"
evidence="${RUNNER_TEMP:-$workdir}/check-evidence"
mkdir -p "$evidence"

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

# The checks are compiled with optimizations: the recording of the screen
# measures every frame as it comes.
build_checks() {
  swift build --package-path "$checks" -c release --build-tests
}

# Starts the Finder anew, once before the tests. Some of the Macs of CI come up
# with macOS set to bring the Finder forward next. It then does so each time an
# app is hidden with Command+H, whichever app was in front before, and the
# checks of who has the keyboard after that fail every time on that Mac. macOS
# forgets it when that Finder is gone, not when the Finder comes forward.
restart_finder() {
  local before now
  before="$(pgrep -x Finder)"
  killall Finder
  for _ in {1..60}; do
    now="$(pgrep -x Finder || true)"
    if [[ -n "$now" && "$now" != "$before" ]] &&
      osascript -e 'tell application "Finder" to count windows' >/dev/null 2>&1; then
      echo "ok: the Finder is started anew"
      return
    fi
    sleep 0.5
  done
  fail "the Finder did not start anew (it was $before, and is ${now:-gone})"
}

# Prints the identifier of every test, in an order that is always the same.
list_tests() {
  local list
  list="$(swift test list --package-path "$checks" -c release --skip-build)"
  LC_ALL=C sort <<<"$list" | sed '/^$/d'
}

# Whether a test updates Hako. check-update.sh runs these, and check-app.sh all
# the others.
updates_hako() {
  [[ "$1" == *"/Update/"* ]]
}

# Runs the tests named, each picked by its identifier, with what a regular
# expression reads as special escaped. Swift Testing matches a filter against
# the identifier followed by "/" and where the test is in its file. swift test
# prints what the checks say only when it ends, so they also write it to
# progress.txt as they go, which is kept when a check fails or the step runs
# out of time.
run_tests() {
  local filters=() id output ran
  for id in "$@"; do
    filters+=(--filter "^$(sed -E 's/[][\\.^$|?*+(){}]/\\&/g' <<<"$id")/")
  done
  output="$workdir/output.txt"
  HAKO_CHECKS_PROGRESS="$evidence/progress.txt" \
    swift test --package-path "$checks" -c release --skip-build --no-parallel --attachments-path "$evidence" --xunit-output "$workdir/results.xml" "${filters[@]}" |
    tee "$output"
  # A filter that matched nothing would pass without checking anything.
  ran="$(sed -nE 's/.*Test run with ([0-9]+) tests? .*passed.*/\1/p' "$output" | tail -n 1)"
  [[ "$ran" == "$#" ]] || fail "$# tests were to run, but ${ran:-none} ran"
}

# Prints how many seconds each test of the last run_tests took. swift test puts
# the results of Swift Testing beside the file it is given, under this name. They
# have a dot between the suites of a test, where its identifier has a slash.
print_times() {
  awk -F'"' '/<testcase / {
    module = suites = $2
    sub(/\..*/, "", module)
    sub(/^[^.]*\./, "", suites)
    gsub(/\./, "/", suites)
    printf "took %.1f %s.%s/%s\n", $6, module, suites, $4
  }' "$workdir/results-swift-testing.xml"
}
