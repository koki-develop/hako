#!/usr/bin/env bash
# PROBE, not for merge.
set -uo pipefail
[[ "${CI:-}" == true ]] || exit 1
export HAKO_APP="$PWD/app/Hako.app" NSUnbufferedIO=YES
tests() {
  perl -e 'alarm shift; exec @ARGV' "$1" \
    swift test --package-path checks -c release --skip-build --no-parallel --filter "$2" 2>&1
}
if [[ "$1" == pictures ]]; then
  tests 240 'Probe/pictures' || echo "FAILED pictures"
  tests 240 'AppHotkeys/fromTheLauncher|MoveWindow/searched|SwitchWindows/fromTheLauncher' | tail -n 60 || echo "FAILED checks"
  exit 0
fi
# How VoiceOver reads the signs: its own words for them, and how long the voice takes.
for place in /System/Library/PrivateFrameworks/ScreenReader*.framework /System/Library/PrivateFrameworks/TextToSpeech*.framework \
  /System/Library/PrivateFrameworks/AXSpeech*.framework /System/Library/CoreServices/VoiceOver.app /System/Library/PrivateFrameworks/SpeechDictionary.framework; do
  [[ -d "$place" ]] || continue
  echo "== $place"
  perl -e 'alarm shift; exec @ARGV' 25 find "$place" -type f \( -name '*.strings' -o -name '*.plist' -o -name '*.loctable' -o -name '*.json' \) -print0 |
    while IFS= read -r -d '' file; do
      found="$(plutil -convert json -o - "$file" 2>/dev/null | grep -oE '.{0,40}(⌘|⇧|⌥|⌃|⇥|↩|\\u2318|\\u21e7|\\u2325).{0,60}' | head -n 6)"
      [[ -n "$found" ]] && echo "$file: $found"
    done | head -n 60
done
say -v '?' | grep ja_JP
for text in "" "⇧" "⌘" "⌃" "⌥" "←" "↩" "⇥" "⇧ ⌘ V" "シフト コマンド V" "V" "コマンド"; do
  say -v Kyoko -o "$RUNNER_TEMP/said.aiff" "$text" && echo "say [$text] $(afinfo "$RUNNER_TEMP/said.aiff" | awk '/estimated duration/ {print $3}')"
done
osascript probe/listen.applescript >"$RUNNER_TEMP/said" 2>&1 &
listener=$!
tests 420 'Probe/says' >"$RUNNER_TEMP/did" || echo "FAILED says"
kill "$listener" || true
python3 -I probe/merge.py "$RUNNER_TEMP/did" "$RUNNER_TEMP/said"
