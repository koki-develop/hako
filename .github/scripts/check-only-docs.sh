#!/usr/bin/env bash
# Checks which commits only-docs.sh takes for documents alone, on a repository
# made here. A commit it takes so by mistake skips every job on macOS, and a
# skipped job looks as good as one that passed.
#
# usage: check-only-docs.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/only-docs.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cd "$workdir"

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

# The settings of whoever runs this, such as signing, are left out.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
git init --quiet
git config user.name check
git config user.email check@example.com

commit() {
  git add --all
  git commit --quiet --allow-empty --message check
}

mkdir -p .github checks src src-tauri docs
echo '# Hako' | tee README.md AGENTS.md checks/AGENTS.md docs/README.md >/dev/null
echo '## Why' >.github/pull_request_template.md
echo '# Design' | tee src/DESIGN.md src/DESIGN-REASONS.md docs/DESIGN.md >/dev/null
echo '@AGENTS.md' | tee CLAUDE.md checks/CLAUDE.md >/dev/null
echo 'code' | tee .github/ci.yml checks/Checks.swift src/main.ts src/old.ts src-tauri/main.rs >/dev/null
commit
if "$script" HEAD^ 2>/dev/null; then fail "a commit without a parent to compare with counts as documents alone"; fi
base="$(git rev-parse HEAD)"

# usage: expect <documents|more> <what the commit does> <command that does it>
expect() {
  local expected="$1" what="$2" seen=more
  git reset --quiet --hard "$base"
  bash -c "$3" >/dev/null
  commit
  if "$script" HEAD^; then seen=documents; fi
  [[ "$seen" == "$expected" ]] || fail "$what counts as $seen, not $expected"
}

expect documents "a change to each document" \
  'echo more | tee -a README.md ARCHITECTURE.md AGENTS.md CLAUDE.md checks/AGENTS.md checks/CLAUDE.md src/DESIGN.md src/DESIGN-REASONS.md .github/pull_request_template.md'
expect documents "a new AGENTS.md in a new folder" 'mkdir new && echo new >new/AGENTS.md'
expect documents "a change to the web page" 'mkdir -p site/img && echo new | tee site/index.html site/img/new.svg'
expect more "a change to the web page and to code" 'mkdir site && echo new | tee -a site/index.html src/main.ts'
expect more "a folder called site in another" 'mkdir src/site && echo new >src/site/index.ts'
for file in .github/ci.yml checks/Checks.swift src/main.ts src-tauri/main.rs; do
  expect more "a change to a document and to $file" "echo more | tee -a README.md $file"
done
expect more "code deleted along with a change to a document" 'rm src/old.ts && echo more >>README.md'
expect more "code renamed to a document" 'mv src/old.ts src/AGENTS.md'
expect more "a README.md in a folder" 'echo more >>docs/README.md'
expect more "a DESIGN.md in a folder other than src" 'echo more >>docs/DESIGN.md'
expect more "a file whose name ends like AGENTS.md" 'echo new >src/MY_AGENTS.md'
expect more "a file whose name ends like CLAUDE.md" 'echo new >src/MY_CLAUDE.md'

# A pull request is checked as its merge commit, whose first parent is the
# branch it goes into: what that branch changed since does not count.
git reset --quiet --hard "$base"
git checkout --quiet -b documents
echo more >>AGENTS.md
commit
git checkout --quiet --detach "$base"
echo more >>src/main.ts
commit
git merge --quiet --no-edit documents
"$script" HEAD^ || fail "a pull request of documents alone counts as more once its branch has moved on"

# A push that brings the commits of a stack.
git reset --quiet --hard "$base"
echo more >>src/main.ts
commit
echo more >>AGENTS.md
commit
if "$script" "$base"; then fail "a push of code and then of documents counts as documents"; fi
git reset --quiet --hard "$base"
echo more >>README.md
commit
echo more >>AGENTS.md
commit
"$script" "$base" || fail "a push of two commits of documents counts as more"

echo "ok: only-docs.sh takes documents alone for what they are, and nothing else"
