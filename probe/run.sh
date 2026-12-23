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
P="$w/Hako.app/Contents/MacOS/probe" H="$w/Hako Bot.app/Contents/MacOS/probe"
echo "the real Claude Code $version"
curl -fsSL -o "$w/claude" "https://downloads.claude.ai/claude-code-releases/$version/darwin-arm64/claude"; chmod +x "$w/claude"
codesign -dv "$w/claude" 2>&1 | grep -E 'Identifier|Team'
export ANTHROPIC_API_KEY=none CLAUDE_CONFIG_DIR="$w/config" DISABLE_UPDATES=1
# The file is this user's.
# shellcheck disable=SC2024
sudo log stream --level debug --style compact --predicate 'subsystem == "com.apple.TCC"' >"$w/tcc.log" 2>&1 &
sleep 2
rows() { for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do sudo sqlite3 "$db" "SELECT service,client,client_type,auth_value,indirect_object_identifier FROM access WHERE service LIKE 'kTCCServiceSystemPolicy%'"; done; }
echo "rows before"; rows
shot() { # <name>
  screencapture -x "$w/$1.png"
  sips -Z 1100 -s format jpeg -s formatOptions 60 "$w/$1.png" --out "$w/$1.jpg" >/dev/null
  echo "SHOT $(sw_vers -productVersion)-$1 $(base64 -i "$w/$1.jpg" | tr -d '\n')"
}
export SHELL=/bin/zsh
for f in Documents Downloads Desktop; do mkdir -p "$HOME/$f"; touch "$HOME/$f/x"; done
python3 mock.py "ls $HOME/Desktop >\$OUT 2>&1" 8801 >/dev/null 2>&1 & mock=$!
sleep 4; pkill -x UserNotificationCenter

# Without Claude Code first, to see whether macOS asks at all here.
echo "ls alone, from Hako:"; "$w/probe" disclaim "$P" plain /bin/ls "$HOME/Documents" >"$w/direct" 2>&1 & run=$!
sleep 5; echo "says: $(cat "$w/direct")"; shot direct; kill "$run"; pkill -x UserNotificationCenter; sleep 2

i=0
one() { # <how>
  IFS='|' read -ra args <<<"$1"; i=$((i + 1))
  export OUT="$w/ls$i"
  ANTHROPIC_BASE_URL="http://127.0.0.1:8801" "$w/probe" disclaim "$P" "${args[@]}" "$w/claude" -p go --allowedTools Bash >"$w/out$i" 2>&1 & run=$!
  for _ in $(seq 40); do [[ -e "$OUT" ]] && break; sleep 0.5; done
  sleep 4
  echo "${1//$w\//}: began $([[ -e "$OUT" ]] && echo yes || echo no), says: $(cat "$OUT" 2>/dev/null)"
  shot "$i"
  kill "$run"; pkill -f "$w/claude"; pkill -x UserNotificationCenter; sleep 2
}
one "disclaim|$H|plain"
one "disclaim"
one "plain"
kill "$mock"
echo "rows after"; rows
sudo pkill -x log; wc -l "$w/tcc.log"
grep -E 'DesktopFolder|DocumentsFolder' "$w/tcc.log" | cut -c1-420 | head -40
grep -E 'AUTHREQ_(ATTRIBUTION|PROMPTING)' "$w/tcc.log" | cut -c1-600 | grep -E 'hako|claude|/ls' | head -20
rm -rf "$w"
