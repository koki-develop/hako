#!/usr/bin/env bash
# Checks what macos-plan.sh says for everything that can start CI. A status it
# asks for by mistake lets in a pull request that nothing checked on macOS.
#
# usage: check-macos-plan.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/macos-plan.sh"

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

while read -r event draft base only_docs macos status; do
  case="$event draft=$draft base=$base only-docs=$only_docs"
  said="$(EVENT="$event" DRAFT="${draft#-}" BASE="${base#-}" ONLY_DOCS="${only_docs#-}" "$script")" || fail "it stops for $case"
  [[ "$said" == "macos=$macos"$'\n'"status=$status" ]] || fail "for $case it says ${said//$'\n'/ }, and not macos=$macos status=$status"
done <<'CASES'
pull_request true  main         -    false false
pull_request true  main         true false false
pull_request true  claude/below -    false false
pull_request true  claude/below true false false
pull_request false main         -    true  true
pull_request false main         true false true
pull_request false claude/below -    true  false
pull_request false claude/below true false false
push         -     -            -    true  false
push         -     -            true false false
CASES

# What a request to GitHub that failed would leave.
for missing in EVENT DRAFT BASE; do
  if said="$(env EVENT=pull_request DRAFT=false BASE=main ONLY_DOCS=true "$missing=" "$script" 2>/dev/null)"; then
    fail "without $missing it says ${said//$'\n'/ }"
  fi
done

echo "ok: only a pull request into main that is ready, and is checked on macOS or has documents alone, gets the status"
