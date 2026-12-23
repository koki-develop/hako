#!/usr/bin/env bash
# A probe, not for merge (DEV-454): what Homebrew makes of an app moved to the
# Trash with and without its folder in the Caskroom, and how the Finder answers
# when asked for several files at once. Expects a Mac of CI that is thrown away.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ ${CI:-} == true ]] || exit 1
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_ENV_HINTS=1 HOMEBREW_NO_INSTALL_CLEANUP=1
part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
sw_vers -productVersion
w=$(mktemp -d)

permit() { # identifier, 0 for no and 2 for yes
  sudo sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags, indirect_object_identifier_type, indirect_object_identifier) values ('kTCCServiceAppleEvents', '$1', 0, $2, 4, 1, 0, 0, 'com.apple.finder')"
}

many() {
  part "the Finder, several at once"
  swiftc -O -swift-version 5 main.swift -o "$w/prog" 2>&1 | grep error:
  local app="$w/finder.app" pair
  mkdir -p "$app/Contents/MacOS"
  cp "$w/prog" "$app/Contents/MacOS/Probe"
  plutil -create xml1 "$app/Contents/Info.plist"
  for pair in CFBundleIdentifier=me.koki.probe.finder CFBundleExecutable=Probe CFBundleName=Probe CFBundlePackageType=APPL NSAppleEventsUsageDescription=probe; do
    plutil -insert "${pair%%=*}" -string "${pair#*=}" "$app/Contents/Info.plist"
  done
  # As Hako is signed, with the hardened runtime: without the entitlement, and with it.
  printf '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>com.apple.security.automation.apple-events</key><true/></dict></plist>' >"$w/events.plist"
  local value kind
  for kind in bare hardened entitled; do
    cp -R "$app" "$w/$kind.app"
    plutil -replace CFBundleIdentifier -string "me.koki.probe.$kind" "$w/$kind.app/Contents/Info.plist"
  done
  codesign --force --sign - "$w/bare.app" 2>/dev/null
  codesign --force --options runtime --sign - "$w/hardened.app" 2>/dev/null
  codesign --force --options runtime --entitlements "$w/events.plist" --sign - "$w/entitled.app" 2>/dev/null
  for value in none 0 2; do
    for kind in bare hardened entitled; do
      [[ $value == none ]] || permit "me.koki.probe.$kind" "$value"
    done
    sudo pkill tccd
    sleep 1
    for kind in bare hardened entitled; do
      : >"$w/out"
      at_most 10 open -n -W --stdout "$w/out" "$w/$kind.app" --args ask
      echo "$kind, permission $value: $(cat "$w/out")"
    done
  done
  mkdir -p "$HOME/Library/Caches/com.example.one"
  for kind in hardened entitled; do
    : >"$w/out"
    at_most 20 open -n -W --stdout "$w/out" "$w/$kind.app" --args "$HOME/Library/Caches/com.example.one"
    echo "$kind, a file: $(cat "$w/out")"
  done
  codesign --force --sign - "$app" 2>/dev/null
  permit me.koki.probe.finder 2
  sudo pkill tccd
  sleep 1
  local i paths=()
  for i in $(seq 1 9); do
    mkdir -p "$HOME/Library/Caches/com.example.many$i"
    echo x >"$HOME/Library/Caches/com.example.many$i/x"
    paths+=("$HOME/Library/Caches/com.example.many$i")
  done
  at_most 20 open -n -W --stdout "$w/out" "$app" --args "${paths[@]}"
  cat "$w/out"
  echo "  left: $(find "$HOME/Library/Caches" -maxdepth 1 -name 'com.example.many*' | wc -l)"
  for i in 1 2 3; do mkdir -p "${paths[i]}"; done
  rm -rf "${paths[2]}"
  : >"$w/out"
  at_most 20 open -n -W --stdout "$w/out" "$app" --args "${paths[1]}" "${paths[2]}" "${paths[3]}"
  echo "  the middle one is not there: $(cat "$w/out")"
  echo "  left: $(find "$HOME/Library/Caches" -maxdepth 1 -name 'com.example.many*' | wc -l)"
}

room=$(brew --prefix)/Caskroom
bin=$(brew --prefix)/bin
# A cask of an app and a command in it, at a version.
version() {
  local app="$w/pay/Probe.app/Contents" pair
  rm -rf "$w/pay"
  mkdir -p "$app/MacOS"
  plutil -create xml1 "$app/Info.plist"
  for pair in CFBundleIdentifier=com.example.probe CFBundleExecutable=probe-cli CFBundlePackageType=APPL CFBundleVersion="$1" CFBundleShortVersionString="$1"; do
    plutil -insert "${pair%%=*}" -string "${pair#*=}" "$app/Info.plist"
  done
  printf '#!/bin/sh\necho %s\n' "$1" >"$app/MacOS/probe-cli"
  chmod +x "$app/MacOS/probe-cli"
  (cd "$w/pay" && ditto -c -k --keepParent Probe.app "$w/probe-$1.zip")
  cat >"$tap/Casks/probe.rb" <<C
cask "probe" do
  version "$1"
  sha256 "$(shasum -a 256 "$w/probe-$1.zip" | cut -d' ' -f1)"
  url "file://$w/probe-$1.zip"
  name "Probe"
  desc "Probe"
  homepage "https://example.com/"
  app "Probe.app"
  binary "#{appdir}/Probe.app/Contents/MacOS/probe-cli"
end
C
}
state() {
  echo "  list=[$(brew list --cask 2>&1 | grep -c '^probe$')] outdated=[$(brew outdated --cask 2>&1 | tr '\n' ' ')] app=[$(ls -d /Applications/Probe.app 2>/dev/null)] command=[$(readlink "$bin/probe-cli")] caskroom=[$(find "$room/probe" -maxdepth 1 -mindepth 1 -exec basename {} \; 2>/dev/null | tr '\n' ' ')]"
}
run() {
  echo "\$ $*"
  at_most 60 "$@" 2>&1 | tail -8 | sed 's/^/    /'
}
trash() { for p in "$@"; do mv "$p" "$HOME/.Trash/$(date +%s)$RANDOM"; done; }
fresh() {
  brew uninstall --cask --force probe >/dev/null 2>&1
  rm -rf /Applications/Probe.app "$room/probe" "$bin/probe-cli"
  version 1.0
  brew install --cask hako/probe/probe 2>&1 | tail -1
}

brews() {
  part "Homebrew"
  brew --version | head -1
  brew tap-new --no-git hako/probe >/dev/null 2>&1
  brew trust hako/probe >/dev/null 2>&1
  tap=$(brew --repository hako/probe)
  mkdir -p "$tap/Casks"
  fresh
  state
  find "$room/probe" | head -12
  part "only the app gone"
  trash /Applications/Probe.app
  state
  version 2.0
  state
  run brew upgrade --cask probe
  state
  part "only the app gone, then installed again"
  fresh
  trash /Applications/Probe.app
  run brew install --cask hako/probe/probe
  state
  run brew uninstall --cask probe
  state
  part "the app and its folder in the Caskroom gone"
  fresh
  trash /Applications/Probe.app "$room/probe"
  state
  run brew doctor
  version 2.0
  run brew upgrade --cask
  run brew uninstall --cask probe
  run brew cleanup --dry-run
  run brew install --cask hako/probe/probe
  state
  part "end"
}
many
brews
exit 0
