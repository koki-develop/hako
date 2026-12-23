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
P="$app/Contents/MacOS/probe" H="$app/Contents/Helpers/Hako Bot.app/Contents/MacOS/probe"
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
  for db in "$system" "$user"; do
    sudo sqlite3 "$db" "SELECT service,client,client_type,auth_value,indirect_object_identifier FROM access WHERE client LIKE '%hako%'"
  done
}
forget() {
  pkill -x UserNotificationCenter
  for db in "$system" "$user"; do sudo sqlite3 "$db" "DELETE FROM access WHERE client LIKE '%hako%'"; done
  sudo pkill -x tccd; pkill -x tccd; sleep 2
}
finder=(/usr/bin/osascript -e 'tell application "Finder" to get name of startup disk')
documents=("$w/command" tcc kTCCServiceSystemPolicyDocumentsFolder)
n=0
# Runs it as Hako would have Hako Bot do, and answers the question if one comes.
try() { # <what> <bot> <command…>
  local what="$1" bot="$2"; shift 2; n=$((n + 1))
  "$w/command" disclaim "$P" disclaim "$bot" plain "$@" >"$w/said" 2>&1 & local run=$!
  local text=""
  for _ in $(seq 14); do text="$(asked)"; [[ -n "$text" ]] && break; kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
  if [[ -n "$text" ]]; then shot "$n"; echo "$n $what: ASKED [$text] $(allow)"; else echo "$n $what: not asked"; fi
  for _ in $(seq 20); do kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
  kill "$run" 2>/dev/null
  echo "$n $what: says $(tr '\n' ' ' <"$w/said")"
}

echo "== who is responsible"
"$w/command" disclaim "$P" disclaim "$H" plain "$w/command" report; "$w/command" disclaim "$P" plain "$w/command" report
echo "== inside Hako.app, for the first time"
try "finder" "$H" "${finder[@]}"
try "documents" "$H" "${documents[@]}"
rows
echo "== the same again"
try "finder" "$H" "${finder[@]}"; try "documents" "$H" "${documents[@]}"
echo "== another build in its place, as an update has it"
hako "$w/new/Hako.app" 2 yes ""; rm -rf "$app"; mv "$w/new/Hako.app" "$app"; shasum "$H"
try "finder" "$H" "${finder[@]}"; try "documents" "$H" "${documents[@]}"
echo "== replaced while it runs"
printf '#!/bin/sh\nwhile [ ! -e %q ]; do sleep 0.2; done\nosascript -e '"'"'tell application "Finder" to get name of startup disk'"'"'\nexec %q tcc kTCCServiceSystemPolicyDocumentsFolder\n' "$w/go" "$w/command" >"$w/later"; chmod +x "$w/later"
"$w/command" disclaim "$P" disclaim "$H" plain "$w/later" >"$w/said" 2>&1 & run=$!
sleep 1; hako "$w/new/Hako.app" 3 yes ""; mv "$app" "$w/old.app"; mv "$w/new/Hako.app" "$app"; rm -rf "$w/old.app"; touch "$w/go"
sleep 5; text="$(asked)"; [[ -n "$text" ]] && { shot running; echo "ASKED [$text]"; pkill -x UserNotificationCenter; }
wait "$run"; echo "says $(tr '\n' ' ' <"$w/said")"
echo "== a copy outside Hako.app"
mkdir -p "$w/Support"; cp -R "$app/Contents/Helpers/Hako Bot.app" "$w/Support/"
out="$w/Support/Hako Bot.app/Contents/MacOS/probe"
try "finder" "$out" "${finder[@]}"; try "documents" "$out" "${documents[@]}"
echo "== without the entitlement"
forget; hako "$app" 4 no ""
try "finder" "$H" "${finder[@]}"
echo "== with the words of Hako Bot"
forget; hako "$app" 5 yes "<key>NSAppleEventsUsageDescription</key><string>Bot の作業に使います。</string><key>NSDocumentsFolderUsageDescription</key><string>Bot の作業に使います。</string>"
try "finder" "$H" "${finder[@]}"; try "documents" "$H" "${documents[@]}"
rows
sudo pkill -x log
echo "== what macOS says"
grep -E 'AUTHREQ_(ATTRIBUTION|SUBJECT|PROMPTING)|entitle' "$w/tcc.log" | grep -i hako | cut -c1-420 | sed "s|$w||g" | awk '!seen[substr($0, 60)]++' | head -50
rm -rf "$w"
