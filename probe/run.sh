#!/usr/bin/env bash
set -uo pipefail
rm .github/workflows/probe.yml
export GIT_AUTHOR_NAME=p GIT_AUTHOR_EMAIL=p@p GIT_COMMITTER_NAME=p GIT_COMMITTER_EMAIL=p@p
git commit -qam base
base=$(git rev-parse HEAD)
wf=.github/workflows
check() {
  ghasec --online >/tmp/g 2>&1
  local g=$?
  gh-actions-lock --verify >/tmp/v 2>&1
  echo "CASE $1: ghasec=$g verify=$? $(grep '^✗' /tmp/v | sort | uniq -c | head -3 | tr '\n' ' ')"
  git reset -q --hard "$base"
  git clean -fdq
}
new() { printf 'name: New\npermissions: {}\non: workflow_dispatch\njobs:\n  a:\n    permissions:\n      contents: read\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - uses: actions/checkout@%s\n        with:\n          persist-credentials: false\n' "$1" >$wf/new.yml; }
check "nothing changed"
sed -i 's|upload-artifact@v7.0.2|upload-artifact@v7.0.1|' $wf/_verify.yml
check "1 a version alone"
sed -i 's|- uses: actions/cache@.*|&\n    - uses: actions/setup-node@249970729cb0ef3589644e2896645e5dc5ba9c38 # v6.5.0|' .github/actions/setup/action.yml
check "2 a composite action alone"
new v7.0.1
check "3 a new workflow by tag"
new "3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1"
check "4 a new workflow by SHA"
sed -i 's|3d3c42e5aac5ba805825da76410c181273ba90b1|9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0|' $wf/actions.lock
check "5 an older commit in the lock"
sed -i 's|3d3c42e5aac5ba805825da76410c181273ba90b1|0123456789012345678901234567890123456789|' $wf/actions.lock
check "6 a commit that does not exist in the lock"
git checkout -q origin/claude/dev-383-clean-up-branches-h1gcqc -- $wf/delete-stale-branches.yml
gh-actions-lock | tail -3
git --no-pager diff HEAD
check "with the workflow of #74"
