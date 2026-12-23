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
P="$w/Hako.app/Contents/MacOS/probe" H="$w/Hako Bot.app/Contents/MacOS/probe" C="$w/child"
echo "0 before the grant (want all 0, responsible = itself)"; "$w/probe" disclaim "$P" report
req="$(codesign -d -r- "$w/Hako.app" 2>&1 | sed -n 's/^#* *designated => //p')"
csreq -r="$req" -b "$w/r.bin"; x="$(xxd -p "$w/r.bin" | tr -d '\n')"
for s in Accessibility PostEvent ListenEvent ScreenCapture; do
  for who in "'test.hako.parent',0" "'$P',1"; do
    sudo sqlite3 -cmd '.timeout 10000' "/Library/Application Support/com.apple.TCC/TCC.db" \
      "INSERT OR REPLACE INTO access (service,client,client_type,auth_value,auth_reason,auth_version,csreq,flags,last_modified) VALUES ('kTCCService$s',$who,2,4,1,X'$x',0,strftime('%s','now'));"
  done
done
echo "1 the app itself (want 1, or the grant did not take)"; "$w/probe" disclaim "$P" report
echo "2 its child (1 = inherited)"; "$w/probe" disclaim "$P" plain "$C" report
echo "3 its disclaimed child (want 0)"; "$w/probe" disclaim "$P" disclaim "$C" report
echo "4 a child of that one (want 0)"; "$w/probe" disclaim "$P" disclaim "$C" plain "$C" report
echo "5 through the helper (want 0, responsible = helper)"; "$w/probe" disclaim "$P" disclaim "$H" plain "$C" report
echo "SHELL of an app that macOS opens"
printf '#!/bin/sh\nenv >%q\n' "$w/env" >"$w/env.sh"; chmod +x "$w/env.sh"
app "$w/Env.app" test.hako.env; cp "$w/env.sh" "$w/Env.app/Contents/MacOS/probe"; codesign -f -s - "$w/Env.app"
open "$w/Env.app"; sleep 3; grep -E '^(SHELL|PATH|HOME)=' "$w/env"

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
i=0
for how in "plain" "disclaim" "disclaim|$H|plain"; do
  IFS='|' read -ra args <<<"$how"; i=$((i + 1))
  real "$((8800 + i))" "$C report >$w/said$i" "${args[@]}"; wait "$run"; kill "$mock"
  echo "a command of Claude Code, started with: ${how//$w\//}"; cat "$w/said$i"
done
mkdir -p shots "$HOME/Desktop"; touch "$HOME/Desktop/x"
for how in "plain" "disclaim" "disclaim|$H|plain"; do
  IFS='|' read -ra args <<<"$how"; i=$((i + 1))
  real "$((8800 + i))" "ls $HOME/Desktop >$w/ls$i 2>&1" "${args[@]}"
  sleep 8; screencapture -x "shots/$(uname -r)-$((i - 3)).png"
  echo "the Desktop, ${how//$w\//}: $(cat "$w/ls$i" 2>/dev/null || echo waits)"
  kill "$run" "$mock"; pkill -f "$w/claude"; pkill -x UserNotificationCenter; sleep 1
done
for sh in /bin/zsh /bin/bash; do
  echo "PATH of $sh"; env -i HOME="$HOME" USER="$USER" LOGNAME="$USER" SHELL="$sh" TMPDIR="$TMPDIR" PATH=/usr/bin:/bin:/usr/sbin:/sbin \
    "$sh" -ilc 'echo; echo MARK; /usr/bin/env; echo MARK' </dev/null 2>/dev/null | sed -n '/^MARK$/,/^MARK$/p' | grep '^PATH='
done
mkdir -p "$w/Hako.app/Contents/Helpers"; cp -R "$w/Hako Bot.app" "$w/Hako.app/Contents/Helpers/"
echo "6 the helper inside the app"; "$w/probe" disclaim "$P" disclaim "$w/Hako.app/Contents/Helpers/Hako Bot.app/Contents/MacOS/probe" plain "$C" report
echo "what macOS says of it"
log show --last 4m --style compact --predicate 'subsystem == "com.apple.TCC" AND eventMessage CONTAINS "DesktopFolder"' | grep -E 'AUTHREQ_(ATTRIBUTION|SUBJECT|PROMPTING)|responsible' | cut -c1-600 | tail -40
rm -rf "$w"
