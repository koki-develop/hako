#!/usr/bin/env bash
# Checks which commits put-mac-status.sh puts the status "mac" on, with a gh
# that answers from the files below and writes down each status it is given.
#
# usage: check-put-mac-status.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/put-mac-status.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cd "$workdir"
export PATH="$workdir/bin:$PATH" GITHUB_REPOSITORY=koki-develop/hako GITHUB_SERVER_URL=https://github.com GITHUB_RUN_ID=1

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' output >&2
  exit 1
}

mkdir bin
cat >bin/gh <<'GH'
#!/usr/bin/env bash
set -euo pipefail
while (($# > 0)); do
  case "$1" in
  --jq) filter="$2" && shift ;;
  -f)
    if [[ "$2" == state=* ]]; then state="${2#*=}"; fi
    if [[ "$2" == context=* ]]; then context="${2#*=}"; fi
    shift
    ;;
  repos/koki-develop/hako/*) path="${1#repos/koki-develop/hako/}" ;;
  esac
  shift
done
case "$path" in
pulls/9) cat pull.json ;;
stacks/5) cat stack.json ;;
compare/*...top) jq -n --argjson behind "$(cat "behind-$(sed 's|compare/\(.*\)\.\.\.top|\1|' <<<"$path")")" '{behind_by: $behind}' ;;
statuses/*)
  echo "${path#statuses/} $context $state" >>put
  jq -n --arg context "$context" --arg state "$state" '{$context, $state}'
  ;;
*) echo "gh: no answer for $path" >&2 && exit 1 ;;
esac | jq -r "$filter"
GH
chmod +x bin/gh

# usage: expect <what> <state> <each commit that gets it, in order>...
expect() {
  local what="$1" state="$2" commit
  shift 2
  rm -f put
  touch put
  "$script" 9 top "$state" >output 2>&1 || fail "$what stops it"
  for commit in "$@"; do echo "$commit mac $state"; done >expected
  diff expected put >output || fail "$what puts other statuses"
}

for commit in closed held top; do echo 0 >"behind-$commit"; done
echo 1 >behind-ahead

jq -n '{stack: null}' >pull.json
expect "a pull request without a stack" success top
expect "a pull request without a stack that failed" failure top

# From the bottom: one that is closed, as a merged one is too, one the top holds,
# one with a commit the top lacks, and the top.
jq -n '{stack: {number: 5}}' >pull.json
jq -n '{pull_requests: [
  {state: "closed", head: {sha: "closed"}}, {state: "open", head: {sha: "held"}},
  {state: "open", head: {sha: "ahead"}}, {state: "open", head: {sha: "top"}}
]}' >stack.json
expect "the top of a stack" success held top
expect "the top of a stack that failed" failure top

# GitHub gives no answer.
for missing in pull.json stack.json behind-held; do
  mv "$missing" kept
  if "$script" 9 top success >output 2>&1; then fail "it goes on without $missing"; fi
  mv kept "$missing"
done

echo "ok: a success goes on each open pull request the top of a stack holds, and a failure on the top alone"
