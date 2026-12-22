#!/usr/bin/env bash
# Checks the instructions for agents: that each AGENTS.md is short, as agents
# follow a long one less well and it grows with every feature unless something
# stops it, and that each has a CLAUDE.md beside it that only imports it, as
# Claude Code reads the AGENTS.md of a folder through that file alone. It
# reads what is staged, which in CI is what is committed.
#
# usage: check-agents.sh
set -euo pipefail

cd "$(dirname "$0")/../.."

# In bytes and not in lines: a line can grow without end.
limit=6000

fail() {
  echo "FAILED: $1" >&2
  failed=true
}
failed=false

while IFS= read -r -d '' file; do
  size="$(git cat-file -s ":$file")"
  if ((size > limit)); then
    fail "$file is $size bytes, over the limit of $limit. Move something out rather than write more densely:
- what a file does, or why a line is as it is: a comment beside the code
- a rule for one folder: the AGENTS.md of that folder"
  fi
  claude="${file%AGENTS.md}CLAUDE.md"
  git cat-file -e ":$claude" 2>/dev/null ||
    fail "$file has no CLAUDE.md beside it, so Claude Code does not read it: add $claude with the line @AGENTS.md"
done < <(git ls-files -z -- AGENTS.md '*/AGENTS.md')

while IFS= read -r -d '' file; do
  [[ "$(git show ":$file")" == "@AGENTS.md" ]] ||
    fail "$file has more than the line @AGENTS.md: write it in the AGENTS.md beside it, which every agent reads"
  agents="${file%CLAUDE.md}AGENTS.md"
  git cat-file -e ":$agents" 2>/dev/null ||
    fail "$file imports $agents, which is not there"
done < <(git ls-files -z -- CLAUDE.md '*/CLAUDE.md')

[[ "$failed" == false ]] || exit 1
echo "ok: each AGENTS.md is $limit bytes at most and has its CLAUDE.md"
