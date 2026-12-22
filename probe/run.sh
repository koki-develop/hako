#!/usr/bin/env bash
# What each command says of main, once it is locked, and of what can go wrong.
set -uo pipefail
root=$PWD
w=$(mktemp -d)
t() { echo "::group::$1"; shift; local s=$SECONDS; "$@"; echo "-> exit $? in $((SECONDS - s))s"; echo "::endgroup::"; }

cat >"$w/mise.toml" <<'T'
[tools]
"github:koki-develop/ghasec" = "0.19.0"
"github:github/gh-actions-lock" = "0.5.1"
T
cd "$w" && mise trust -q && mise install
t "names in the install" mise bin-paths
ghasec=$(mise which ghasec)
dir=$(mise where github:github/gh-actions-lock)
lock=$(find "$dir" -type f -perm -u+x | head -1)
echo "lock=$lock"
ls -lR "$dir"

fresh() { rm -rf "$w/r"; git clone -q "$root" "$w/r"; cd "$w/r" || exit 1; git checkout -q -B main origin/main 2>/dev/null || git checkout -q -B main "$MAIN"; git remote set-url origin https://github.com/koki-develop/hako; }
MAIN=$(git -C "$root" rev-parse origin/main); export MAIN
fresh
t "lock main" "$lock" --no-interactive
t "diff of the workflows" git --no-pager diff --stat
git --no-pager diff -U0 | grep '^[+-]' | sort | uniq -c
echo "::group::actions.lock"; cat .github/workflows/actions.lock; echo "::endgroup::"
echo "BASE64 $(base64 -w0 .github/workflows/actions.lock)"
git add -A && git -c user.name=p -c user.email=p@p -c commit.gpgsign=false commit -qm lock
LOCKED=$(git rev-parse HEAD)
t "locking again changes nothing" bash -c "'$lock' --no-interactive >/dev/null 2>&1; git status --short"
t "verify" "$lock" --verify
t "verify, warnings fail" "$lock" --verify --fail-on-warning
t "verify-local" "$lock" --verify-local
t "ghasec online" "$ghasec" --online
t "ghasec offline" "$ghasec"

check() { # name, then what changed is in the tree
  echo "::group::CASE $1"; git --no-pager diff --stat; git status --short
  "$ghasec" --online 2>&1 | tail -25; echo "-> ghasec online ${PIPESTATUS[0]}"
  "$ghasec" 2>&1 | tail -3; echo "-> ghasec offline ${PIPESTATUS[0]}"
  "$lock" --verify 2>&1 | tail -12; echo "-> verify ${PIPESTATUS[0]}"
  "$lock" --verify-local 2>&1 | tail -6; echo "-> verify-local ${PIPESTATUS[0]}"
  echo "::endgroup::"; git reset -q --hard "$LOCKED"; git clean -fdq; }

wf=.github/workflows
sed -i 's|actions/upload-artifact@v7.0.2|actions/upload-artifact@v7.0.1|' $wf/_verify.yml; check "a version changed in a workflow alone"
sed -i 's|- uses: actions/cache@.*|&\n    - uses: actions/setup-node@249970729cb0ef3589644e2896645e5dc5ba9c38 # v6.5.0|' .github/actions/setup/action.yml; sed -i '/setup-node/!b' .github/actions/setup/action.yml; check "a new action in a composite action"
printf 'name: New\npermissions: {}\non: workflow_dispatch\njobs:\n  a:\n    permissions:\n      contents: read\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - uses: actions/checkout@v7.0.1\n        with:\n          persist-credentials: false\n' >$wf/new.yml; check "a new workflow with a tag"
sed -i 's|@v7.0.1|@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1|' $wf/new.yml 2>/dev/null
printf 'name: New\npermissions: {}\non: workflow_dispatch\njobs:\n  a:\n    permissions:\n      contents: read\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n        with:\n          persist-credentials: false\n' >$wf/new.yml; check "a new workflow with a SHA"
sed -i 's|3d3c42e5aac5ba805825da76410c181273ba90b1|9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0|' $wf/actions.lock; check "the lock says the commit of v7.0.0 for v7.0.1"
sed -i 's|3d3c42e5aac5ba805825da76410c181273ba90b1|0123456789012345678901234567890123456789|' $wf/actions.lock; check "the lock says a commit that does not exist"

echo "::group::RENOVATE a new mise-action"
sed -i 's|jdx/mise-action@v5.6.0|jdx/mise-action@v5.6.2|' $wf/*.yml
sed -i 's|jdx/mise-action@138657d3802327733c2c415677eb495ff96a46ca # v5.6.0|jdx/mise-action@409a78585f16b1cb5a75497118d8054c35839b01 # v5.6.2|' .github/actions/setup/action.yml
"$lock" --no-interactive --no-onboard --no-narrow --ignore-local-actions --json=findings; echo "-> exit $?"
git --no-pager diff -U0
"$lock" --verify | tail -3; echo "-> verify ${PIPESTATUS[0]}"
"$ghasec" --online | tail -3; echo "-> ghasec ${PIPESTATUS[0]}"
echo "::endgroup::"; git reset -q --hard "$LOCKED"
echo "::group::RENOVATE only checkout"
sed -i 's|actions/upload-artifact@v7.0.2|actions/upload-artifact@v7.0.1|' $wf/*.yml
"$lock" --no-interactive --no-onboard --no-narrow --ignore-local-actions --json=findings; echo "-> exit $?"
git --no-pager diff -U0 | grep '^[+-]' | sort | uniq -c
echo "::endgroup::"
