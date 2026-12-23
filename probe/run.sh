#!/usr/bin/env bash
# DEV-514: does a child get the permission of the app that started it, and
# does disclaiming stop that? Also what PATH a login shell gives with the few
# variables an app opened from the Finder has.
set -uo pipefail
cd "$(dirname "$0")" || exit
sw_vers; csrutil status
version=2.1.352
w="$(mktemp -d)"
clang -Wall -framework ApplicationServices -o "$w/probe" probe.c || exit 1
app() { # <folder> <identifier>
  mkdir -p "$1/Contents/MacOS"; cp "$w/probe" "$1/Contents/MacOS/probe"
  cat >"$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>$2</string><key>CFBundleExecutable</key><string>probe</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>$(basename "$1" .app)</string><key>LSUIElement</key><true/></dict></plist>
P
  codesign -f -s - -i "$2" "$1"
}
app "$w/Hako.app" test.hako.parent; app "$w/Hako Bot.app" test.hako.helper
cp "$w/probe" "$w/child"; codesign -f -s - -i test.hako.child "$w/child"
C="$w/child" P="$w/Hako.app/Contents/MacOS/probe" H="$w/Hako Bot.app/Contents/MacOS/probe"
echo "the real Claude Code $version"
claude="$w/claude-code/$version/claude"; mkdir -p "$w/claude-code/$version"
curl -fsSL -o "$claude" "https://downloads.claude.ai/claude-code-releases/$version/darwin-arm64/claude"; chmod +x "$claude"
codesign -dv "$claude" 2>&1 | grep -E 'Identifier|Team'
export ANTHROPIC_API_KEY=none CLAUDE_CONFIG_DIR="$w/config" DISABLE_UPDATES=1
# The file is this user's.
# shellcheck disable=SC2024
sudo log stream --level debug --style compact --predicate 'subsystem == "com.apple.TCC"' >"$w/tcc.log" 2>&1 &
sleep 2
shot() { # <name>
  screencapture -x "$w/$1.png"
  sips -Z 1100 -s format jpeg -s formatOptions 60 "$w/$1.png" --out "$w/$1.jpg" >/dev/null
  echo "SHOT $(sw_vers -productVersion)-$1 $(base64 -i "$w/$1.jpg" | tr -d '\n')"
}
export SHELL=/bin/zsh
# Claude Code expands them.
# shellcheck disable=SC2016
python3 mock.py '$DO >$OUT 2>&1' 8801 >/dev/null 2>&1 & mock=$!
sleep 4; pkill -x UserNotificationCenter
i=0
one() { # <what to run> <how>
  IFS='|' read -ra args <<<"$2"; i=$((i + 1))
  export DO="$1" OUT="$w/said$i"
  ANTHROPIC_BASE_URL="http://127.0.0.1:8801" "$w/probe" disclaim "$P" "${args[@]}" "$claude" -p go --allowedTools Bash >"$w/out$i" 2>&1 & run=$!
  for _ in $(seq 40); do [[ -e "$OUT" ]] && break; sleep 0.5; done
  sleep 4; shot "$i"
  echo "$i ${1##*/}, ${2//$w\//}: began $([[ -e "$OUT" ]] && echo yes || echo no), says: $(cat "$OUT" 2>/dev/null)"
  kill "$run"; pkill -f "$claude"; pkill -f "$C"; pkill osascript
  pkill -x UserNotificationCenter; pkill -x universalAccessAuthWarn; sleep 2
}
printf '#!/bin/sh\nexec osascript -e '"'"'tell application "Finder" to get name of startup disk'"'"'\n' >"$w/finder"; chmod +x "$w/finder"
for how in "plain" "disclaim" "disclaim|$H|plain"; do
  one "$C ask" "$how"
  one "$w/finder" "$how"
done
kill "$mock"
sudo pkill -x log; wc -l "$w/tcc.log"
grep -E 'AUTHREQ_(ATTRIBUTION|PROMPTING|SUBJECT)' "$w/tcc.log" | cut -c1-560 | grep -E 'hako|claude' | head -30
grep -iE 'entitlement|usage' "$w/tcc.log" | cut -c1-400 | grep -E 'hako|claude' | head -10
rm -rf "$w"
