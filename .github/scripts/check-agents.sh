#!/usr/bin/env bash
# Checks the instructions for agents: that each AGENTS.md is short, as agents
# follow a long one less well and it grows with every feature unless something
# stops it, and that each has a CLAUDE.md beside it that only imports it, as
# Claude Code reads the AGENTS.md of a folder through that file alone. The
# rules for the design, src/DESIGN.md, have a limit of their own. It reads what
# is staged, which in CI is what is committed.
#
# usage: check-agents.sh
set -euo pipefail

cd "$(dirname "$0")/../.."

# In bytes and not in lines: a line can grow without end.
limit=6000
design=src/DESIGN.md
# An agent reads it only for a change to what shows, so it may be longer.
design_limit=8000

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

if ! size="$(git cat-file -s ":$design" 2>/dev/null)"; then
  fail "$design is not there, and AGENTS.md and src/AGENTS.md send agents to it"
elif ((size > design_limit)); then
  fail "$design is $size bytes, over the limit of $design_limit. Take a rule out rather than write more densely:
- one for a single screen: a comment beside its code
- one that a test can check: the test"
fi

git cat-file -e ":src/DESIGN-REASONS.md" 2>/dev/null ||
  fail "src/DESIGN-REASONS.md is not there, and $design sends agents to it"

[[ "$failed" == false ]] || exit 1
echo "ok: each AGENTS.md is $limit bytes at most and has its CLAUDE.md, and $design is $design_limit at most"
