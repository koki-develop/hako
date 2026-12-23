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
real() { # <port> <command> <how it is started…>
  port="$1" command="$2"; shift 2
  python3 mock.py "$command" "$port" & mock=$!
  sleep 1
  ANTHROPIC_BASE_URL="http://127.0.0.1:$port" "$w/probe" disclaim "$P" "$@" "$w/claude" -p go --allowedTools Bash >/dev/null 2>&1 & run=$!
}
# The file is this user's.
# shellcheck disable=SC2024
sudo log stream --level debug --style compact --predicate 'subsystem == "com.apple.TCC"' >"$w/tcc.log" 2>&1 &
sleep 2
rows() { for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do sudo sqlite3 "$db" "SELECT service,client,client_type,auth_value,indirect_object_identifier FROM access WHERE service LIKE 'kTCCServiceSystemPolicy%'"; done; }
echo "rows before"; rows
i=0
one() { # <folder> <how>
  IFS='|' read -ra args <<<"$2"; i=$((i + 1))
  mkdir -p "$HOME/$1"; touch "$HOME/$1/x"
  real "$((8800 + i))" "ls $HOME/$1 >$w/ls$i 2>&1" "${args[@]}"
  sleep 9; screencapture -x "$w/$i.png"
  echo "$1, ${2//$w\//}: $(cat "$w/ls$i" 2>/dev/null || echo not run)"
  sips -Z 1100 -s format jpeg -s formatOptions 60 "$w/$i.png" --out "$w/$i.jpg" >/dev/null
  echo "SHOT $(sw_vers -productVersion)-$i $(base64 -i "$w/$i.jpg" | tr -d '\n')"
  kill "$run" "$mock"; pkill -f "$w/claude"; pkill -x UserNotificationCenter; sleep 2
}
one Documents "disclaim|$H|plain"
one Downloads "disclaim"
one Desktop "plain"
one Desktop "disclaim|$H|plain"
echo "rows after"; rows
grep -E 'AUTHREQ_(ATTRIBUTION|SUBJECT|PROMPTING|RESULT)|SystemPolicy' "$w/tcc.log" | grep -E 'Hako|claude|Folder' | cut -c1-520 | head -80
sudo pkill -x log
rm -rf "$w"
