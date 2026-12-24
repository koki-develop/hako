# shellcheck shell=bash
# Stand-ins for the tools of macOS that the scripts which run the Swift tests
# use, so that these scripts are checked on Linux. It is sourced, not run, by
# check-shards.sh and check-named-checks.sh, which have WORKDIR set to a folder
# of theirs and $WORKDIR/bin first in PATH.
#
# The stand-in for swift lists the tests in $WORKDIR/tests, in another order
# each time. It runs a test when a filter matches its identifier followed by
# "/", as Swift Testing does, and writes the tests it ran to $WORKDIR/ran, with
# a line "run" before those of each run, and a line to $WORKDIR/builds for each
# build. VERDICT says how its runs end, in
# order, and the last one goes for those after it too:
#   passed   the tests pass
#   failed   a test fails, and leaves a picture
#   crashed  the tests pass, and then swift does not end well
#   hangs    the run never ends
# MISSED is how many of the tests it says it did not run.

mkdir "$WORKDIR/bin"
cat >"$WORKDIR/bin/swift" <<'SWIFT'
#!/usr/bin/env bash
set -euo pipefail
case "$1 $2" in
"build "*) echo build >>"$WORKDIR/builds" ;;
"test list")
  sed '1!G;h;$!d' "$WORKDIR/tests" >"$WORKDIR/turned"
  mv "$WORKDIR/turned" "$WORKDIR/tests"
  cat "$WORKDIR/tests"
  ;;
"test "*)
  ran=0
  results=/dev/null
  filters=()
  while (($# > 0)); do
    case "$1" in
    --xunit-output) results="${2%.xml}-swift-testing.xml" ;;
    --attachments-path) attachments="$2" ;;
    --filter) filters+=("$2") ;;
    esac
    shift
  done
  echo run >>"$WORKDIR/ran"
  read -ra verdicts <<<"${VERDICT:-passed}"
  runs="$(grep -c '^run$' "$WORKDIR/ran")"
  verdict="${verdicts[runs <= ${#verdicts[@]} ? runs - 1 : ${#verdicts[@]} - 1]}"
  echo "run $runs" >"$HAKO_CHECKS_PROGRESS"
  if [[ "$verdict" == hangs ]]; then sleep 60; fi
  echo '<testsuites>' >"$results"
  while IFS= read -r id; do
    for filter in "${filters[@]}"; do
      if [[ "$id/" =~ $filter ]]; then
        echo "$id" >>"$WORKDIR/ran"
        suite="${id%/*}"
        echo "    <testcase classname=\"${suite//\//.}\" name=\"${id##*/}\" time=\"${TOOK:-1.25}\" />" >>"$results"
        ran=$((ran + 1))
        break
      fi
    done
  done <"$WORKDIR/tests"
  echo '</testsuites>' >>"$results"
  said="$verdict"
  if [[ "$verdict" == crashed ]]; then said=passed; fi
  if [[ "$verdict" == failed ]]; then echo "run $runs" >"$attachments/screen.png"; fi
  echo "Test run with $((ran - ${MISSED:-0})) tests in 1 suite $said after 1.000 seconds."
  [[ "$verdict" == passed ]]
  ;;
esac
SWIFT
# The Finder is another process each time it is asked for.
cat >"$WORKDIR/bin/pgrep" <<'PGREP'
#!/usr/bin/env bash
echo $$
PGREP
for tool in diskutil ditto lsregister killall osascript; do
  printf '#!/usr/bin/env bash\n' >"$WORKDIR/bin/$tool"
done
chmod +x "$WORKDIR"/bin/*
