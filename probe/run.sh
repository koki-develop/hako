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
  for i in test.hako test.hako.bot; do tccutil reset All "$i"; done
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
  local run="$1" text="" i; n=$((n + 1))
  for i in $(seq 12); do text="$(asked)"; [[ -n "$text" ]] && break; kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
  if [[ -n "$text" ]]; then shot "$n"; echo "$n $2: ASKED [$(cut -c1-90 <<<"$text")] $(allow | cut -c1-60)"
  elif kill -0 "$run" 2>/dev/null; then shot "$n"; echo "$n $2: waits, windows: $(windows)"
  else echo "$n $2: not asked"; fi
  for i in $(seq 16); do kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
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

echo "== Hako itself, which is allowed first"
"$w/command" disclaim "$P" plain "${finder[@]}" >"$w/said" 2>&1 & answer "$!" "finder, Hako"
"$w/command" disclaim "$P" plain "${documents[@]}" >"$w/said" 2>&1 & answer "$!" "documents, Hako"
echo "== a copy outside, for the first time"
copy "$w/S"; both first "$(run_in "$w/S")"; rows
echo "== the same again"; both again "$(run_in "$w/S")"
echo "== the next build in its place"
hako "$app" 2 yes ""; copy "$w/S"; both "build 2" "$(run_in "$w/S")"
echo "== the next build beside it"
hako "$app" 3 yes ""; copy "$w/S/3"; both "build 3" "$(run_in "$w/S/3")"
# The script expands it.
# shellcheck disable=SC2016
printf '#!/bin/sh\nwhile [ ! -e "$1" ]; do sleep 0.2; done\nosascript -e '"'"'tell application "Finder" to get name of startup disk'"'"'\nexec %q tcc kTCCServiceSystemPolicyDocumentsFolder\n' "$w/command" >"$w/later"; chmod +x "$w/later"
echo "== it runs while Hako.app is replaced"
"$w/command" disclaim "$P" disclaim "$(run_in "$w/S/3")" plain "$w/later" "$w/go1" >"$w/said" 2>&1 & run=$!
sleep 1; mv "$app" "$w/old.app"; hako "$app" 4 yes ""; rm -rf "$w/old.app"; touch "$w/go1"; answer "$run" "Hako replaced"
echo "== it runs while itself is replaced"
"$w/command" disclaim "$P" disclaim "$(run_in "$w/S/3")" plain "$w/later" "$w/go2" >"$w/said" 2>&1 & run=$!
sleep 1; copy "$w/S/3"; touch "$w/go2"; answer "$run" "itself replaced"
echo "== without the entitlement"
forget; hako "$app" 5 no ""; copy "$w/S"; try "finder" "$(run_in "$w/S")" "${finder[@]}"
echo "== with words of its own"
forget; hako "$app" 6 yes "<key>NSAppleEventsUsageDescription</key><string>Bot の作業に使います。</string><key>NSDocumentsFolderUsageDescription</key><string>Bot の作業に使います。</string>"
copy "$w/S"; both words "$(run_in "$w/S")"
echo "== other places inside Hako.app"
for place in Library/LoginItems Resources MacOS; do
  forget; mkdir -p "$app/Contents/$place"; mv "$app/Contents/Helpers/Hako Bot.app" "$app/Contents/$place/"
  try "finder in $place" "$app/Contents/$place/Hako Bot.app/Contents/MacOS/probe" "${finder[@]}"
  mv "$app/Contents/$place/Hako Bot.app" "$app/Contents/Helpers/"
done
echo "== opened by macOS, inside Hako.app"
forget
open -g -n -a "$app/Contents/Helpers/Hako Bot.app" --stdout "$w/said" --args plain "${finder[@]}"; sleep 1
sleep 8 & answer "$!" "finder, open"
rows
sudo pkill -x log
echo "== what macOS says"
grep -E 'AUTHREQ_PROMPTING|entitle|AUTHREQ_ERROR' "$w/tcc.log" | grep -i hako | sed "s|$w||g" | cut -c1-330 | head -40
rm -rf "$w"
