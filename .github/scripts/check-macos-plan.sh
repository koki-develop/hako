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

while read -r event draft top base contains only_docs macos status; do
  case="$event draft=$draft top=$top base=$base contains=$contains only-docs=$only_docs"
  said="$(EVENT="$event" DRAFT="${draft#-}" TOP="${top#-}" BASE="${base#-}" CONTAINS="${contains#-}" ONLY_DOCS="${only_docs#-}" "$script")" ||
    fail "it stops for $case"
  [[ "$said" == "macos=$macos"$'\n'"status=$status" ]] || fail "for $case it says ${said//$'\n'/ }, and not macos=$macos status=$status"
done <<'CASES'
pull_request true  true  main         -     -    false none
pull_request true  true  main         -     true false none
pull_request true  true  claude/below true  -    false none
pull_request true  true  claude/below true  true false none
pull_request true  true  claude/below false -    false none
pull_request true  true  claude/below false true false none
pull_request true  false main         -     -    false none
pull_request true  false main         -     true false none
pull_request true  false claude/below true  -    false none
pull_request true  false claude/below true  true false none
pull_request true  false claude/below false -    false none
pull_request true  false claude/below false true false none
pull_request false true  main         -     -    true  put
pull_request false true  main         -     true false put
pull_request false true  claude/below true  -    true  put
pull_request false true  claude/below true  true true  put
pull_request false true  claude/below false -    false behind
pull_request false true  claude/below false true false behind
pull_request false false main         -     -    false none
pull_request false false main         -     true false none
pull_request false false claude/below true  -    false none
pull_request false false claude/below true  true false none
pull_request false false claude/below false -    false none
pull_request false false claude/below false true false none
push         -     -     -            -     -    true  none
push         -     -     -            -     true false none
CASES

# What a request to GitHub that failed would leave.
for missing in EVENT DRAFT TOP BASE CONTAINS; do
  if said="$(env EVENT=pull_request DRAFT=false TOP=true BASE=claude/below CONTAINS=true ONLY_DOCS=true "$missing=" "$script" 2>/dev/null)"; then
    fail "without $missing it says ${said//$'\n'/ }"
  fi
done

echo "ok: only a pull request that is ready, on top of its stack, and is checked with main or has documents alone, gets the status"
