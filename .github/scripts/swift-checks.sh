# shellcheck shell=bash
# What the scripts that run the Swift tests in checks/ share. It is sourced,
# not run: check-app.sh checks the app a run built, check-named.sh runs the tests
# someone asked for, check-update.sh updates an old Hako to a new one, and
# measure-load.sh measures what two versions take of the Mac.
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
#
# In _verify.yml one Mac builds them for the others, and HAKO_CHECKS_BUILT is the
# archive of what it built. That runs on another Mac as long as the repository is in a
# folder of the same name there and Xcode is the same one.
build_checks() {
  if [[ -n "${HAKO_CHECKS_BUILT:-}" ]]; then
    tar -xzf "$HAKO_CHECKS_BUILT" -C "$checks"
    echo "ok: the checks are those another Mac built"
    return
  fi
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

# The tests that update Hako, which check-update.sh runs: all of them, or those
# named, as in: list_update_tests byItself
list_update_tests() {
  local tests name
  tests="$(list_tests | grep /Update/)" || fail "swift test list lists no tests of the update"
  if (($# == 0)); then
    echo "$tests"
    return
  fi
  for name in "$@"; do
    grep -F "/Update/$name(" <<<"$tests" || fail "no check of the update is named $name"
  done
}
# Those that measure, which measure-load.sh runs.
list_load_tests() {
  list_tests | grep /Load/ || fail "swift test list lists no tests of the load"
}
# All the others.
list_app_tests() {
  list_tests | grep -vE '/(Update|Load)/'
}

# Has the tests start a copy of the Hako in a disk image, which macOS knows the
# place of. An app that asks macOS whether it may control other apps, and may not,
# is put on the list of System Settings, switched off. macOS does so once for an app
# it finds by its identifier, and each time for one it does not find, such as one in
# a disk image. Hako asks twice a second, and a permission a test gives between
# macOS looking at the list and writing to it is gone again.
#
# macOS finds no app in its own folder for temporary files either, so the copy is in
# that of the runner, which is in the home folder.
#
# Nothing can be written to the folder of the copy, or Hako would replace itself with
# a newer one while the tests run.
#
# The disk image stays mounted: ejecting it takes 10 seconds, and the Mac is thrown
# away after the job. Only measure-load.sh, which nobody waits for, ejects its own.
use_app() {
  local folder
  mountpoint="$workdir/mount"
  mkdir "$mountpoint"
  diskutil image attach --readOnly --nobrowse --mountPoint "$mountpoint" "$1"
  folder="$(mktemp -d "${RUNNER_TEMP:-$HOME}/hako-under-check.XXXXXX")"
  ditto "$mountpoint/Hako.app" "$folder/Hako.app"
  chmod a-w "$folder"
  export HAKO_APP="$folder/Hako.app"
  PATH="$PATH:/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support" \
    lsregister -f "$HAKO_APP"
}

changes_icon_style() {
  [[ "$1" == *"/IconStyle/"* ]]
}

# Runs a command on the tests named, and then again on those of the icon style.
# These change System Settings, so they run apart, after the others: a check of
# another suite never sees the Mac in their look.
#
# usage: icon_style_last <command> <tests...>
icon_style_last() {
  local command="$1" id others=() style=()
  shift
  for id in "$@"; do
    if changes_icon_style "$id"; then style+=("$id"); else others+=("$id"); fi
  done
  if (("${#others[@]}" > 0)); then "$command" "${others[@]}"; fi
  if (("${#style[@]}" > 0)); then "$command" "${style[@]}"; fi
}

# Runs the tests named, each picked by its identifier, with what a regular
# expression reads as special escaped. Swift Testing matches a filter against
# the identifier followed by "/" and where the test is in its file.
#
# Into a pipe, swift test prints what the tests print only once it ends, unless
# NSUnbufferedIO is set: without it, a test that hangs until the step is out of
# time leaves nothing in the log, not even its name.
run_tests() {
  local filters=() id output ran
  for id in "$@"; do
    filters+=(--filter "^$(sed -E 's/[][\\.^$|?*+(){}]/\\&/g' <<<"$id")/")
  done
  output="$workdir/output.txt"
  NSUnbufferedIO=YES \
    swift test --package-path "$checks" -c release --skip-build --no-parallel --attachments-path "$evidence" --xunit-output "$workdir/results.xml" "${filters[@]}" |
    tee "$output" || fail "the tests did not pass"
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
