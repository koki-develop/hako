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
test_apps=()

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
  if ((${#test_apps[@]})); then rm -rf "${test_apps[@]}"; fi
}
trap cleanup EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

# Prints how many launcher windows the process has on screen, or with "frame"
# the top and the height of the first one, in points from the top of the
# screens. The menu bar icon is a window of the process too, so the width
# tells them apart.
cat >"$workdir/windows.swift" <<'SWIFT'
import CoreGraphics
import Foundation

let pid = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let launchers = windows.compactMap { window -> [String: Any]? in
    guard let owner = window[kCGWindowOwnerPID as String] as? NSNumber, owner.intValue == pid,
          let bounds = window[kCGWindowBounds as String] as? [String: Any],
          let width = bounds["Width"] as? NSNumber, width.doubleValue >= 700
    else { return nil }
    return bounds
}
if CommandLine.arguments.count > 2 {
    if let bounds = launchers.first {
        print((bounds["Y"] as! NSNumber).intValue, (bounds["Height"] as! NSNumber).intValue)
    }
} else {
    print(launchers.count)
}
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

# Prints the top and the height of the launcher window, as "<top> <height>".
launcher_frame() {
  "$workdir/windows" "$pid" frame
}

# Waits until the launcher is as tall as the input alone ("input") or taller
# ("list"), with its top where it was when the launcher was shown.
wait_for_height() {
  local expected="$1" step="$2" top height
  for _ in $(seq 1 30); do
    kill -0 "$pid" 2>/dev/null || fail "$step: Hako is no longer running"
    read -r top height <<<"$(launcher_frame)"
    if [[ -n "$height" && "$top" == "$shown_top" ]]; then
      if [[ "$expected" == "input" && "$height" == "$input_height" ]] ||
        [[ "$expected" == "list" && "$height" -gt "$input_height" ]]; then
        echo "ok: $step"
        return
      fi
    fi
    sleep 0.5
  done
  fail "$step (top and height: $(launcher_frame), shown at $shown_top with $input_height)"
}

frontmost_app() {
  osascript -e 'tell application "System Events" to name of first application process whose frontmost is true'
}

# Waits until the app is in front.
wait_for_front() {
  local app="$1" step="$2"
  for _ in $(seq 1 30); do
    if [[ "$(frontmost_app)" == "$app" ]]; then
      echo "ok: $step"
      return
    fi
    sleep 0.5
  done
  fail "$step (in front: $(frontmost_app))"
}

# Makes an app in ~/Applications whose only job is to leave a file behind.
make_test_app() {
  local name="$1" marker="$2"
  local bundle="$HOME/Applications/$name.app"
  test_apps+=("$bundle")
  mkdir -p "$bundle/Contents/MacOS"
  cat >"$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>run</string>
	<key>CFBundleIdentifier</key>
	<string>com.example.$name</string>
	<key>CFBundleName</key>
	<string>$name</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
</dict>
</plist>
PLIST
  printf '#!/bin/sh\ntouch "%s"\n' "$marker" >"$bundle/Contents/MacOS/run"
  chmod +x "$bundle/Contents/MacOS/run"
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
plutil -extract CFBundleLocalizations json -o - "$plist" | grep -q '"ja"' ||
  fail "the app does not say it is in Japanese, so apps would show their English names"
echo "ok: the app says it is in Japanese"

# The licenses of the libraries Hako is built with come with the app.
"$(dirname "$0")/check-licenses.sh" "$app/Contents/Resources/licenses"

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
stop_app

# Finding and opening apps, with Japanese as the language. The two test apps
# have the same score for "hakocheck", so the shorter-then-alphabetical order
# puts One first.
make_test_app HakoCheckOne "$workdir/one-opened"
make_test_app HakoCheckTwo "$workdir/two-opened"
"$executable" -AppleLanguages '(ja)' &
pid=$!
wait_for_launcher 1 "starting Hako in Japanese shows the launcher"
read -r shown_top input_height <<<"$(launcher_frame)"

# Typed through the clipboard: osascript cannot type Japanese.
printf 'テキスト' | pbcopy
press 'keystroke "v" using command down'
wait_for_height list "the Japanese name of TextEdit lists it, and the launcher grows downwards"
press "key code 36"
wait_for_front TextEdit "Enter opens the app in the first row"
wait_for_launcher 0 "opening an app hides the launcher"
osascript -e 'quit app "TextEdit"'

press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher after an app was opened"
wait_for_height input "the launcher shows the input alone again"

press 'keystroke "hakocheck"'
wait_for_height list "the test apps are listed"
press "key code 45 using control down"
press "key code 36"
for _ in $(seq 1 30); do
  [[ -e "$workdir/two-opened" ]] && break
  sleep 0.5
done
[[ -e "$workdir/two-opened" && ! -e "$workdir/one-opened" ]] || fail "ctrl+n then Enter opens the app in the second row"
echo "ok: ctrl+n then Enter opens the app in the second row"

press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher once more"
press 'keystroke "finder"'
wait_for_height list "the Finder is listed"
press "key code 36"
wait_for_front Finder "Enter opens the Finder"
wait_for_launcher 0 "opening the Finder hides the launcher"
