#!/usr/bin/env bash
# Checks which branches delete-stale-branches.sh deletes and which it keeps,
# with a gh that answers from the files below and deletes nothing.
#
# usage: check-delete-stale-branches.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/delete-stale-branches.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cd "$workdir"
export PATH="$workdir/bin:$PATH" GITHUB_REPOSITORY=koki-develop/hako

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' output >&2
  exit 1
}

mkdir bin
cat >bin/gh <<'GH'
#!/usr/bin/env bash
# Answers `gh api` with the file of the request, through the --jq it was given,
# and writes down what it was asked to delete.
set -euo pipefail
while (($# > 0)); do
  case "$1" in
  --jq) filter="$2" && shift ;;
  -X | --method) method="$2" && shift ;;
  repos/*) path="$1" ;;
  esac
  shift
done
path="${path#repos/koki-develop/hako/}"
case "${method:-GET} $path" in
"GET pulls?state=open&"*) jq -r "$filter" pulls.json ;;
"GET branches?"*) jq -r "$filter" branches.json ;;
"GET activity?ref=refs/heads/"*)
  branch="${path#activity?ref=refs/heads/}"
  jq --arg branch "${branch%%&*}" '[.[$branch] // empty | {timestamp: .}]' pushes.json | jq -r "$filter"
  ;;
"DELETE git/refs/heads/"*) echo "${path#git/refs/heads/}" >>deleted ;;
*) echo "gh: no answer for ${method:-GET} $path" >&2 && exit 1 ;;
esac
GH
chmod +x bin/gh

ago() { date -u -d "$1 ago" +%Y-%m-%dT%H:%M:%SZ; }

branch() { jq -n --arg name "$1" '{$name, commit: {sha: ("sha-of-" + $name)}}'; }
{
  branch claude/old
  branch claude/old-too
  branch claude/pushed-lately
  branch claude/open
  branch claude/base-of-open
  branch main
  branch renovate/old
} | jq -s . >branches.json
jq -n '[{head: {ref: "claude/open"}, base: {ref: "main"}},
  {head: {ref: "renovate/other"}, base: {ref: "claude/base-of-open"}}]' >pulls.json
jq -n --arg old "$(ago '15 days')" --arg new "$(ago '13 days')" '{
  "claude/old": $old, "claude/old-too": $old, "claude/pushed-lately": $new,
  "claude/open": $old, "claude/base-of-open": $old, "main": $old, "renovate/old": $old}' >pushes.json

# usage: run <what is to be deleted, in order> <arguments of the script>
run() {
  local expected="$1"
  shift
  rm -f deleted && touch deleted
  "$script" "$@" >output 2>&1 || fail "delete-stale-branches.sh $* fails"
  [[ "$(<deleted)" == "$expected" ]] ||
    fail "delete-stale-branches.sh $* deletes [$(paste -sd ' ' deleted)] and not [${expected//$'\n'/ }]"
}

run $'claude/old\nclaude/old-too' claude/ 14
grep -q '^deleted: claude/old sha-of-claude/old,' output ||
  fail "the output does not say the commit of a deleted branch, which brings it back"

run '' claude/ 14 --dry-run
grep -q '^to delete: claude/old sha-of-claude/old,' output ||
  fail "a dry run does not list what would be deleted"

# A branch GitHub gives no push for: when it was last pushed to is not known.
branch claude/unknown | jq -s . >branches.json
rm -f deleted && touch deleted
if "$script" claude/ 14 >output 2>&1; then fail "a branch with no known push does not fail the run"; fi
[[ ! -s deleted ]] || fail "a branch with no known push is deleted"
