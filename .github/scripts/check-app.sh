#!/usr/bin/env bash
# Checks the built app on a macOS runner, driving it the way a person would:
# it mounts the disk image, starts Hako from it and presses real keys.
#
# usage: check-app.sh <path to the .dmg>
set -euo pipefail

dmg="$1"
workdir="$(mktemp -d)"
mountpoint="$workdir/mount"
mkdir "$mountpoint"
pid=""

stop_app() {
  if [[ -n "$pid" ]]; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    pid=""
  fi
}

cleanup() {
  stop_app
  hdiutil detach "$mountpoint" >/dev/null 2>&1 || true
}
trap cleanup EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

# Prints how many launcher windows the process has on screen. The menu bar
# icon is a window of the process too, so the width tells them apart.
cat >"$workdir/windows.swift" <<'SWIFT'
import CoreGraphics
import Foundation

let pid = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let launchers = windows.filter { window in
    guard let owner = window[kCGWindowOwnerPID as String] as? NSNumber, owner.intValue == pid,
          let bounds = window[kCGWindowBounds as String] as? [String: Any],
          let width = bounds["Width"] as? NSNumber
    else { return false }
    return width.doubleValue >= 700
}
print(launchers.count)
SWIFT
swiftc -O "$workdir/windows.swift" -o "$workdir/windows"

launcher_windows() {
  "$workdir/windows" "$pid"
}

# Waits until the launcher is showing ("1") or hidden ("0").
wait_for_launcher() {
  local expected="$1" step="$2"
  for _ in $(seq 1 30); do
    kill -0 "$pid" 2>/dev/null || fail "$step: Hako is no longer running"
    if [[ "$(launcher_windows)" == "$expected" ]]; then
      echo "ok: $step"
      return
    fi
    sleep 0.5
  done
  fail "$step"
}

# Presses a key the way a person does: a moment after the window has changed.
press() {
  sleep 1
  osascript -e "tell application \"System Events\" to $1"
}

hdiutil attach -nobrowse -readonly -mountpoint "$mountpoint" "$dmg"
app="$mountpoint/Hako.app"
plist="$app/Contents/Info.plist"
executable="$app/Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist")"

[[ "$(plutil -extract LSUIElement raw "$plist")" == "true" ]] || fail "the app is not marked as having no Dock icon"
echo "ok: the app is marked as having no Dock icon"

# Opened by the user: the launcher shows.
"$executable" &
pid=$!
wait_for_launcher 1 "starting Hako shows the launcher"

press "key code 49 using option down"
wait_for_launcher 0 "Option+Space hides the launcher"
press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher"

press "key code 53"
wait_for_launcher 0 "Escape hides the launcher"

press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher again"
open -a Finder
wait_for_launcher 0 "switching to another app hides the launcher"
stop_app

# Started at login: Hako runs, and the launcher stays hidden until the hotkey.
"$executable" --login &
pid=$!
for _ in $(seq 1 10); do
  kill -0 "$pid" 2>/dev/null || fail "a start at login: Hako is no longer running"
  [[ "$(launcher_windows)" == "0" ]] || fail "a start at login shows the launcher"
  sleep 0.5
done
echo "ok: a start at login does not show the launcher"
press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher after a start at login"
