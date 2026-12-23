#!/usr/bin/env bash
# Checks that check-app.sh, run once for each Mac, has every test of the app run
# on one of them and on one alone, and leaves those of the suite Update to
# check-update.sh. Each Mac only says that the tests it took passed, so a test
# that none of them takes would go unnoticed.
#
# The tools of macOS that check-app.sh uses are stand-ins here, so it runs
# anywhere. The stand-in for swift runs a test when a filter matches its
# identifier followed by "/", as Swift Testing does, and lists the tests in
# another order each time.
#
# usage: check-shards.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/check-app.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
export WORKDIR="$workdir" TMPDIR="$workdir" RUNNER_TEMP="$workdir" PATH="$workdir/bin:$PATH"

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' "$workdir/output" >&2
  exit 1
}

mkdir "$workdir/bin"
cat >"$workdir/bin/swift" <<'SWIFT'
#!/usr/bin/env bash
set -euo pipefail
case "$1 $2" in
"build "*) ;;
"test list")
  sed '1!G;h;$!d' "$WORKDIR/tests" >"$WORKDIR/turned"
  mv "$WORKDIR/turned" "$WORKDIR/tests"
  cat "$WORKDIR/tests"
  ;;
"test "*)
  ran=0
  while IFS= read -r id; do
    for ((i = 1; i < $#; i++)); do
      value=$((i + 1))
      if [[ "${!i}" == --filter && "$id/" =~ ${!value} ]]; then
        echo "$id" >>"$WORKDIR/ran"
        ran=$((ran + 1))
        break
      fi
    done
  done <"$WORKDIR/tests"
  echo "Test run with $((ran - ${MISSED:-0})) tests in 1 suite ${VERDICT:-passed} after 1.000 seconds."
  ;;
esac
SWIFT
# The Finder is another process each time it is asked for.
cat >"$workdir/bin/pgrep" <<'PGREP'
#!/usr/bin/env bash
echo $$
PGREP
for tool in diskutil killall osascript; do
  printf '#!/usr/bin/env bash\n' >"$workdir/bin/$tool"
done
chmod +x "$workdir"/bin/*

# In no order, with names that begin or end like another, and with what a
# regular expression reads as special.
cat >"$workdir/tests" <<'TESTS'
HakoChecks.Checks/Settings/opens(_:)
HakoChecks.Checks/Glass/readable(_:)
HakoChecks.Checks/IconStyle/style()
HakoChecks.Checks/Update/byItself()
HakoChecks.Checks/Settings/readable(_:)
HakoChecks.VerdictTests/inOrder()
HakoChecks.Checks/IconStyle/styleOnceDark()
HakoChecks.Checks/ShowAndHide/start()
HakoChecks.Checks/ShowAndHide/startAtLogin()
HakoChecks.Checks/Update/fromTheMenuBar()
HakoChecks.Checks/UpdateSettings/opens(_:)
TESTS
expected="$(grep -v '/Update/' "$workdir/tests" | LC_ALL=C sort)"

for count in 1 2 3 5; do
  : >"$workdir/ran"
  for ((shard = 1; shard <= count; shard++)); do
    "$script" Hako.dmg "$shard" "$count" >"$workdir/output" 2>&1 || fail "shard $shard of $count fails"
  done
  ran="$(LC_ALL=C sort "$workdir/ran")"
  diff <(echo "$expected") <(echo "$ran") >"$workdir/output" ||
    fail "$count Macs do not run each test once (< is to run, > ran)"
done

# A Mac is to fail when the tests do, and when fewer run than it took.
if VERDICT=failed "$script" Hako.dmg 1 1 >"$workdir/output" 2>&1; then
  fail "a Mac on which the tests fail passes"
fi
if MISSED=1 "$script" Hako.dmg 1 1 >"$workdir/output" 2>&1; then
  fail "a Mac on which a test it took does not run passes"
fi

echo "ok: the Macs that share the checks of the app run each test once"
