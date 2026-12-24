#!/usr/bin/env bash
# A probe, not for merge: an app inside Hako.app starts what the Bots run. Under
# which name does macOS ask, and does the answer hold once Hako was updated?
set -uo pipefail
cd "$(dirname "$0")" || exit
sw_vers; csrutil status
w="$(mktemp -d)"
user="$HOME/Library/Application Support/com.apple.TCC/TCC.db"
system="/Library/Application Support/com.apple.TCC/TCC.db"

# An identity that stays the same between two builds, as the Developer ID does.
cat >"$w/openssl.cnf" <<C
[req]
distinguished_name=dn
x509_extensions=v3
prompt=no
[dn]
CN=Probe
[v3]
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
basicConstraints=critical,CA:false
C
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -keyout "$w/key.pem" -out "$w/cert.pem" -config "$w/openssl.cnf" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$w/key.pem" -in "$w/cert.pem" -out "$w/id.p12" -passout pass:probe
security create-keychain -p probe "$w/probe.keychain-db"
security unlock-keychain -p probe "$w/probe.keychain-db"
security import "$w/id.p12" -k "$w/probe.keychain-db" -P probe -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k probe "$w/probe.keychain-db" >/dev/null
security list-keychains -d user -s "$w/probe.keychain-db" "$HOME/Library/Keychains/login.keychain-db"
id="$(security find-identity -p codesigning "$w/probe.keychain-db" | awk '/"Probe"/ { print $2; exit }')"
echo "identity $id"

# The app as it was built, with a stand-in for Hako in it that starts what it is
# told to, all signed with that identity.
built="../src-tauri/target/release/bundle/macos/Hako.app"
signing=../src-tauri/signing
app="$w/Applications/Hako.app"; mkdir -p "$w/Applications"
P="$app/Contents/MacOS/hako"
hako() { # <build>
  local bot="$app/Contents/Helpers/Hako Bot.app"
  rm -rf "$app"; cp -R "$built" "$app"
  clang -Wall -DBUILD="\"$1\"" -framework ApplicationServices -o "$P" probe.c || exit 1
  plutil -replace CFBundleVersion -string "$1" "$bot/Contents/Info.plist"
  codesign -f -s "$id" --keychain "$w/probe.keychain-db" -o runtime --entitlements "$signing/HakoBot.entitlements" "$bot" 2>&1 | grep -v replacing
  codesign -f -s "$id" --keychain "$w/probe.keychain-db" -o runtime "$app" 2>&1 | grep -v replacing
}
hako 1
codesign --verify --deep --strict "$app" && echo "signed"
codesign -d -r- "$app/Contents/Helpers/Hako Bot.app" 2>&1 | tail -1
clang -Wall -framework ApplicationServices -o "$w/command" probe.c; codesign -f -s - -i test.command "$w/command"

# The file is this user's.
# shellcheck disable=SC2024
sudo log stream --level debug --style compact --predicate 'subsystem == "com.apple.TCC"' >"$w/tcc.log" 2>&1 &
sleep 2
shot() {
  screencapture -x "$w/$1.png"
  sips -Z 1100 -s format jpeg -s formatOptions 60 "$w/$1.png" --out "$w/$1.jpg" >/dev/null
  echo "SHOT $(sw_vers -productVersion)-$1 $(base64 -i "$w/$1.jpg" | tr -d '\n')"
}
asked() { # What the dialog on the screen says, or nothing
  osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to get value of static texts of window 1' 2>/dev/null
}
allow() {
  osascript -e 'tell application "System Events" to tell process "UserNotificationCenter"
    repeat with b in buttons of window 1
      if name of b is in {"Allow", "OK"} then
        click b
        return "clicked " & name of b
      end if
    end repeat
    return name of buttons of window 1
  end tell' 2>&1
}
rows() {
  sudo sqlite3 "$system" "SELECT service,client,client_type,auth_value,indirect_object_identifier FROM access WHERE client LIKE '%hako%'"
  sqlite3 "$user" "SELECT service,client,client_type,auth_value,indirect_object_identifier FROM access WHERE client LIKE '%hako%'" 2>&1
}
forget() {
  pkill -x UserNotificationCenter
  for db in "$system" "$user"; do sudo sqlite3 "$db" "DELETE FROM access WHERE client LIKE '%hako%'"; done
  sleep 1
}
windows() { # Every window there is, to see who shows the question
  osascript -e 'tell application "System Events"
    set found to ""
    repeat with p in (every process whose name is not "Finder")
      try
        repeat with w in windows of p
          set found to found & name of p & ": " & (value of static texts of w as text) & " | "
        end repeat
      end try
    end repeat
    return found
  end tell' 2>&1 | cut -c1-600
}
finder=(/usr/bin/osascript -e 'tell application "Finder" to get name of startup disk')
documents=("$w/command" tcc kTCCServiceSystemPolicyDocumentsFolder)
n=0
# Answers the question of a command that runs, if one comes.
answer() { # <pid> <what>
  local run="$1" text=""; n=$((n + 1))
  for _ in $(seq 12); do text="$(asked)"; [[ -n "$text" ]] && break; kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
  if [[ -n "$text" ]]; then shot "$n"; echo "$n $2: ASKED [$(cut -c1-90 <<<"$text")] $(allow | cut -c1-60)"
  elif kill -0 "$run" 2>/dev/null; then shot "$n"; echo "$n $2: waits, windows: $(windows)"
  else echo "$n $2: not asked"; fi
  for _ in $(seq 16); do kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
  kill "$run" 2>/dev/null; pkill -x UserNotificationCenter
  echo "$n $2: says $(tr '\n' ' ' <"$w/said")"
}
inside="$app/Contents/Helpers/Hako Bot.app/Contents/MacOS/hako-bot"
copy="$w/S/Hako Bot.app"
put() { rm -rf "$copy"; mkdir -p "$w/S"; cp -R "$app/Contents/Helpers/Hako Bot.app" "$copy"; }
put
# Stands in for Claude Code, and runs what a Bot is told to.
printf '#!/bin/bash\nsource "%s/todo"\n' "$w" >"$w/claude"; chmod +x "$w/claude"
request="{\"conversation\":\"bot\",\"ask\":{\"Start\":{\"program\":\"$w/claude\",\"folder\":\"$w\",\"path\":\"/usr/bin:/bin\",\"session\":{\"New\":\"x\"},\"arguments\":[]}}}"
# As Hako starts Hako Bot, whose Claude Code runs a command.
bot() { # <command…>
  printf '%q ' "$@" >"$w/todo"; echo ">'$w/said' 2>&1; echo done >>'$w/said'" >>"$w/todo"
  : >"$w/said"
  { echo "$request"; for _ in $(seq 100); do grep -q '^done' "$w/said" && break; sleep 0.3; done; } |
    "$w/command" disclaim "$P" plain "$inside" "$copy/Contents/MacOS/hako-bot" >"$w/answers" 2>&1
  echo "ended with $?" >>"$w/said"
}
req="$(codesign -d -r- "$app" 2>&1 | sed -n 's/^#* *designated => //p')"
csreq -r="$req" -b "$w/r.bin"; x="$(xxd -p "$w/r.bin" | tr -d '\n')"
for s in Accessibility PostEvent; do
  sudo sqlite3 -cmd '.timeout 10000' "$system" "INSERT OR REPLACE INTO access (service,client,client_type,auth_value,auth_reason,auth_version,csreq,flags,last_modified) VALUES ('kTCCService$s','me.koki.hako',0,2,4,1,X'$x',0,strftime('%s','now'));"
done
echo "== Hako itself (want 1 1)"; "$w/command" disclaim "$P" report
echo "== a command of a Bot (want 0 0)"; bot "$w/command" report; cat "$w/said"; head -c 300 "$w/answers"
echo "== the one inside, opened by macOS with a request (want no command)"
rm "$w/said"; echo "$request" >"$w/request"
open -g -n -a "$app/Contents/Helpers/Hako Bot.app" --stdin "$w/request" --stdout "$w/opened"; sleep 3; ls "$w/said" "$w/opened"; cat "$w/opened"
bot "${finder[@]}" & answer "$!" "finder"
bot "${documents[@]}" & answer "$!" "documents"
rows
echo "== the next build, copied in its place (want not asked)"
hako 2; put
bot "${finder[@]}" & answer "$!" "finder"
bot "${documents[@]}" & answer "$!" "documents"
echo "== Hako has Finder, and the Bot is asked by itself"
forget
"$w/command" disclaim "$P" plain "${finder[@]}" >"$w/said" 2>&1 & answer "$!" "finder of Hako"
bot "${finder[@]}" & answer "$!" "finder of the Bot"
bot "${documents[@]}" & answer "$!" "documents of the Bot"
rows
for pane in Privacy_Automation Privacy_DocumentsFolder; do
  open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?$pane"; sleep 6; shot "$pane"
done
sudo pkill -x log
rm -rf "$w"
