#!/usr/bin/env bash
# Checks for which commits of a release passed-before-release.sh says that what
# is in them passed already, on a repository made here, with a
# passed-in-pull-request.sh that answers for the pull requests (its own check is
# check-passed-in-pull-request.sh). A release it says so of by mistake is offered
# to everyone without the app being checked.
#
# usage: check-passed-before-release.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
# The settings of whoever runs this, such as signing, are left out.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' "$workdir/output" >&2
  exit 1
}

mkdir "$workdir"/{scripts,repository}
cp "$scripts"/{passed-before-release,unused-on-macos,documents}.sh "$workdir/scripts"
cat >"$workdir/scripts/passed-in-pull-request.sh" <<'PASSED'
#!/usr/bin/env bash
# passed has the subject of each commit whose pull request passed.
set -euo pipefail
subject="$(git log -1 --format=%s "$1")"
if ! grep -qxF "$subject" "$(dirname "$0")/../passed"; then
  echo "Everything runs: the pull request of \"$subject\" did not pass."
  exit 1
fi
echo "The app is not checked again: the pull request of \"$subject\" passed."
PASSED
chmod +x "$workdir/scripts/passed-in-pull-request.sh"

cd "$workdir/repository"
commit() {
  git add --all
  git commit --quiet --allow-empty --message "$1"
}

# Every case starts from code whose pull request passed.
start() {
  rm -rf .git .github ./* .release-please-manifest.json
  git init --quiet
  git config user.name check
  git config user.email check@example.com
  mkdir -p src .github/scripts
  echo code | tee src/main.ts .github/scripts/{compare-load,check-app}.sh >/dev/null
  echo '# Hako' | tee README.md AGENTS.md CHANGELOG.md >/dev/null
  echo '{"name": "hako", "version": "0.1.0", "scripts": {"dev": "vite"}}' >package.json
  echo '{".": "0.1.0"}' >.release-please-manifest.json
  commit first
  echo more >>src/main.ts
  commit code
  echo code >"$workdir/passed"
}

# What release-please changes.
bump() {
  sed -i.bak 's/0\.1\.0/0.2.0/' package.json .release-please-manifest.json
  rm package.json.bak .release-please-manifest.json.bak
  echo '## 0.2.0' >>CHANGELOG.md
}

# usage: expect <0, or 1 for any other> <what> <a part of the only line it says> [<commit>]
expect() {
  local status=0
  "$workdir/scripts/passed-before-release.sh" "${4:-HEAD}" >"$workdir/output" 2>"$workdir/errors" || status=1
  [[ "$status" == "$1" ]] || fail "$2: it ends with $status, not $1"
  [[ "$(wc -l <"$workdir/output")" -eq 1 ]] || fail "$2: it does not say one line"
  grep -qF "$3" "$workdir/output" || fail "$2: it does not say \"$3\""
}
passes() { expect 0 "$1" "The app is not checked again: the pull request of \"code\" passed."; }
runs() { expect 1 "$1" "Everything runs: $2"; }

start
bump && commit release
passes "a release of code that passed"

start
echo more >>AGENTS.md && commit "documents alone"
echo more >>README.md && commit "more documents"
bump && commit release
passes "a release after documents alone"

start
echo more >>.github/scripts/compare-load.sh && commit "a script that no job on macOS uses"
bump && commit release
passes "a release after a script that no job on macOS uses"

grep -qF " after it: .github/scripts/compare-load.sh." "$workdir/output" || fail "it does not say which files changed after what passed"

start
echo more >>.github/scripts/check-app.sh && commit "a script of the checks"
echo more >>.github/scripts/compare-load.sh && commit "a script that no job on macOS uses"
bump && commit release
runs "a release after a script that no job on macOS uses and one of the checks that did not pass" "the pull request of \"a script of the checks\" did not pass"

# CI checked the second on the files of both.
start
echo more >>src/main.ts && commit "other code"
echo more >>.github/scripts/compare-load.sh && commit "a script that no job on macOS uses"
echo "a script that no job on macOS uses" >"$workdir/passed"
bump && commit release
expect 0 "a release after a script that no job on macOS uses, which passed" "the pull request of \"a script that no job on macOS uses\" passed."

start
bump && echo more >>src/main.ts && commit release
runs "a release with code in it" "the release changes more than the version: src/main.ts"

start
bump && echo more >>README.md && commit release
runs "a release with a document in it" "the release changes more than the version: README.md"

start
bump && sed -i.bak 's/vite/vite --host/' package.json && rm package.json.bak && commit release
runs "a release that changes a script" "package.json changes in more than its version"

start
bump && echo '{".": "0.2.0", "other": "1.0.0"}' >.release-please-manifest.json && commit release
runs "a release of one more package" ".release-please-manifest.json changes in more than its version"

start
bump && echo '}' >>package.json && commit release
runs "a release whose package.json is broken" "a command failed, as the log says"

for file in package.json .release-please-manifest.json CHANGELOG.md; do
  start
  bump && rm "$file" && commit release
  runs "a release that deletes $file" "the release changes more than the version: $file"
done

start
echo more >>src/main.ts && commit "other code"
bump && commit release
runs "a release of code that did not pass" "the pull request of \"other code\" did not pass"

start
echo more >>src/main.ts && commit "other code"
echo more >>AGENTS.md && commit "documents alone"
bump && commit release
runs "a release after documents and code that did not pass" "the pull request of \"other code\" did not pass"

start
expect 1 "a commit with none before it in the checkout" "Everything runs: the commit before " "$(git rev-list --max-parents=0 HEAD)"

echo "ok: only a release that adds a version to what passed counts as passed"
