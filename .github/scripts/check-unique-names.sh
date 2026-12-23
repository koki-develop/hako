#!/usr/bin/env bash
# Checks which names unique-names.sh stops and which it lets pass, on
# repositories made here. On Linux alone, as a Mac cannot hold both files.
#
# usage: check-unique-names.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/unique-names.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' "$workdir/output" >&2
  exit 1
}

# Runs the script on a new repository with the two files staged.
names() {
  local repository
  repository="$(mktemp -d "$workdir/XXXXXX")"
  cd "$repository"
  git init --quiet
  mkdir -p "$(dirname "$1")" "$(dirname "$2")"
  touch "$1" "$2"
  git add --all
  "$script" >"$workdir/output" 2>&1
}

# usage: stops <file> <file> [<what it names, when not the two files>]
stops() {
  if names "$1" "$2"; then fail "$1 and $2 pass"; fi
  grep -qF "FAILED: ${3:-$1 and $2} differ" "$workdir/output" || fail "$1 and $2 are stopped with another message"
  [[ "$(wc -l <"$workdir/output")" -eq 1 ]] || fail "$1 and $2 are told of more than once"
}

passes() {
  names "$1" "$2" || fail "$1 and $2 are stopped"
}

stops src/List.tsx src/list.ts
stops src/List.ts src/list.ts
stops src/Env.ts src/env.d.ts
stops src/Style.css src/style.css
stops src/Launcher/style.css src/launcher/a.ts "src/Launcher and src/launcher"
stops src/Launcher/x/a.ts src/launcher/x/a.ts "src/Launcher and src/launcher"

passes src/Actions.tsx src/actions.css
passes src/list.ts src/list.tsx
passes src/list.ts src/List.spec.ts
passes src/Clipboard.tsx src/clipboard/clips.ts
passes src/launcher/list.ts src/settings/List.tsx

echo "ok: unique-names.sh stops the names macOS takes for one, and no others"
