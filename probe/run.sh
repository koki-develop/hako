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

cat >"$w/events.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>com.apple.security.automation.apple-events</key><true/></dict></plist>
P
bundle() { # <folder> <identifier> <build> <more of Info.plist> [<codesign arguments>…]
  mkdir -p "$1/Contents/MacOS" "$1/Contents/Resources"
  clang -Wall -DBUILD="\"$3\"" -framework ApplicationServices -o "$1/Contents/MacOS/probe" probe.c || exit 1
  cp ../src-tauri/icons/icon.icns "$1/Contents/Resources/icon.icns"
  cat >"$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>$2</string><key>CFBundleExecutable</key><string>probe</string><key>CFBundleIconFile</key><string>icon</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>$(basename "$1" .app)</string><key>CFBundleVersion</key><string>$3</string><key>LSUIElement</key><true/>$4</dict></plist>
P
}
hako() { # <where> <build> <with the entitlement: yes or no> <more of the Info.plist of Hako Bot>
  local bot="$1/Contents/Helpers/Hako Bot.app" with=()
  rm -rf "$1"; mkdir -p "$1/Contents/Helpers"
  bundle "$1" test.hako "$2" ""
  bundle "$bot" test.hako.bot "$2" "$4"
  [[ "$3" == yes ]] && with=(--entitlements "$w/events.plist")
  codesign -f -s "$id" --keychain "$w/probe.keychain-db" -o runtime ${with[@]+"${with[@]}"} "$bot" 2>&1 | grep -v replacing
  codesign -f -s "$id" --keychain "$w/probe.keychain-db" -o runtime "$1" 2>&1 | grep -v replacing
}
app="$w/Applications/Hako.app"; mkdir -p "$w/Applications"
P="$app/Contents/MacOS/probe"
hako "$app" 1 yes ""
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
# Runs it as Hako would have Hako Bot do.
try() { # <what> <bot> <command…>
  local what="$1" bot="$2"; shift 2
  "$w/command" disclaim "$P" disclaim "$bot" plain "$@" >"$w/said" 2>&1 & answer "$!" "$what"
}
both() { try "finder $1" "$2" "${finder[@]}"; try "documents $1" "$2" "${documents[@]}"; }
copy() { # <where> : Hako Bot of the Hako there is now, as Hako would put it there
  rm -rf "$1/Hako Bot.app"; mkdir -p "$1"; cp -R "$app/Contents/Helpers/Hako Bot.app" "$1/"
}
run_in() { echo "$1/Hako Bot.app/Contents/MacOS/probe"; }

words="<key>NSDocumentsFolderUsageDescription</key><string>Bot の作業に使います。</string>"
hako "$app" 2 yes "$words"; copy "$w/S"; bot="$(run_in "$w/S")"
inside="$app/Contents/Helpers/Hako Bot.app/Contents/MacOS/probe"
req="$(codesign -d -r- "$app" 2>&1 | sed -n 's/^#* *designated => //p')"
csreq -r="$req" -b "$w/r.bin"; x="$(xxd -p "$w/r.bin" | tr -d '\n')"
for s in Accessibility PostEvent; do
  sudo sqlite3 -cmd '.timeout 10000' "$system" "INSERT OR REPLACE INTO access (service,client,client_type,auth_value,auth_reason,auth_version,csreq,flags,last_modified) VALUES ('kTCCService$s','test.hako',0,2,4,1,X'$x',0,strftime('%s','now'));"
done
# Hako starts the one inside, which becomes the copy, which starts a command.
chain=(disclaim "$P" plain "$inside" become "$bot" plain)
echo "== Hako itself (want 1 1)"; "$w/command" disclaim "$P" report
echo "== its child (want 1 1)"; "$w/command" disclaim "$P" plain "$w/command" report
echo "== the one inside alone (it still has them)"; "$w/command" disclaim "$P" plain "$inside" plain "$w/command" report
echo "== a command of the copy (want 0 0)"; "$w/command" "${chain[@]}" "$w/command" report
echo "== what it was changed to, in its place (want 0 0)"
cp "$w/command" "$w/changed"; "$w/command" disclaim "$P" plain "$inside" become "$w/changed" report
echo "== the one inside, opened by macOS (does it have what Hako has?)"
open -g -n -a "$app/Contents/Helpers/Hako Bot.app" --stdout "$w/opened" --args report; sleep 3; cat "$w/opened"
echo "== the one inside, become itself"
"$w/command" become "$inside" report
"$w/command" "${chain[@]}" "${finder[@]}" >"$w/said" 2>&1 & answer "$!" "finder"
"$w/command" "${chain[@]}" "${documents[@]}" >"$w/said" 2>&1 & answer "$!" "documents"
rows
sudo pkill -x log
echo "== what macOS says"
grep -E 'AUTHREQ_PROMPTING|ntitle|AUTHREQ_ERROR|efus|sage' "$w/tcc.log" | grep -i hako | sed "s|$w||g" | cut -c1-330 | head -40
rm -rf "$w"
