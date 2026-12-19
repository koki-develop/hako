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
# The folder of the record Hako keeps, and whether a file stands in its place.
log_dir=""
log_file=""
log_blocked=""

stop_app() {
  if [[ -n "$pid" ]]; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    pid=""
  fi
}

cleanup() {
  local status=$?
  stop_app
  if [[ -n "$log_blocked" ]]; then
    rm -f "$log_dir"
    if [[ -d "$workdir/record" ]]; then mv "$workdir/record" "$log_dir"; fi
  fi
  if [[ -f "$log_file" ]]; then
    echo "--- the record Hako kept, $log_file (exit status $status):"
    cat "$log_file"
  fi
  hdiutil detach "$mountpoint" >/dev/null 2>&1 || true
  if ((${#test_apps[@]})); then rm -rf "${test_apps[@]}"; fi
}
trap cleanup EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

# Prints how many launcher windows the process has on screen, with "frame" the
# top and the height of the first one, in points from the top of the screens,
# or with "id" the number macOS knows it by. The menu bar icon is a window of
# the process too, so the width tells them apart.
cat >"$workdir/windows.swift" <<'SWIFT'
import CoreGraphics
import Foundation

let pid = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let launchers = windows.filter { window in
    guard let owner = window[kCGWindowOwnerPID as String] as? NSNumber, owner.intValue == pid,
          let bounds = window[kCGWindowBounds as String] as? [String: Any],
          let width = bounds["Width"] as? NSNumber, width.doubleValue >= 700
    else { return false }
    return true
}
switch CommandLine.arguments.dropFirst(2).first {
case "frame":
    if let bounds = launchers.first?[kCGWindowBounds as String] as? [String: Any] {
        print((bounds["Y"] as! NSNumber).intValue, (bounds["Height"] as! NSNumber).intValue)
    }
case "id":
    if let number = launchers.first?[kCGWindowNumber as String] as? NSNumber {
        print(number.intValue)
    }
default:
    print(launchers.count)
}
SWIFT
swiftc -O "$workdir/windows.swift" -o "$workdir/windows"

# The colour of the icon one test app gets: nothing else on the screen has
# it, so finding it in the launcher shows the icon was drawn. With "paint" it
# writes a square PNG of that colour, and with "count" it prints how many
# pixels of a picture have it, then the corners of the box they are in.
cat >"$workdir/magenta.swift" <<'SWIFT'
import AppKit

let path = CommandLine.arguments[2]
switch CommandLine.arguments[1] {
case "paint":
    let side = Int(CommandLine.arguments[3])!
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSColor(deviceRed: 1, green: 0, blue: 1, alpha: 1).setFill()
    NSRect(x: 0, y: 0, width: side, height: side).fill()
    NSGraphicsContext.restoreGraphicsState()
    try! bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
default:
    let bitmap = NSBitmapImageRep(data: try! Data(contentsOf: URL(fileURLWithPath: path)))!
    var count = 0
    var (left, top, right, bottom) = (Int.max, Int.max, -1, -1)
    for y in 0..<bitmap.pixelsHigh {
        for x in 0..<bitmap.pixelsWide {
            // The screen and the glass shift a colour a little, so near enough counts.
            guard let colour = bitmap.colorAt(x: x, y: y)?.usingColorSpace(.sRGB),
                  colour.redComponent > 0.75, colour.greenComponent < 0.35, colour.blueComponent > 0.75
            else { continue }
            count += 1
            (left, top, right, bottom) = (min(left, x), min(top, y), max(right, x), max(bottom, y))
        }
    }
    print(count, count > 0 ? "\(left),\(top) to \(right),\(bottom)" : "nowhere")
}
SWIFT
swiftc -O "$workdir/magenta.swift" -o "$workdir/magenta"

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

# What a list of two apps adds to the height of the launcher, in points: the
# line above the list (1), the space around it (6 and 8) and two rows of 40.
two_rows=95

# Waits until the launcher is as tall as the input alone ("input"), taller
# ("list") or as tall as the input and a list of two apps ("two rows"), with
# its top where it was when the launcher was shown.
wait_for_height() {
  local expected="$1" step="$2" top height
  for _ in $(seq 1 30); do
    kill -0 "$pid" 2>/dev/null || fail "$step: Hako is no longer running"
    read -r top height <<<"$(launcher_frame)"
    if [[ -n "$height" && "$top" == "$shown_top" ]]; then
      if [[ "$expected" == "input" && "$height" == "$input_height" ]] ||
        [[ "$expected" == "list" && "$height" -gt "$input_height" ]] ||
        [[ "$expected" == "two rows" && "$height" == "$((input_height + two_rows))" ]]; then
        echo "ok: $step"
        return
      fi
    fi
    sleep 0.5
  done
  fail "$step (top and height: $(launcher_frame), shown at $shown_top with $input_height)"
}

# Prints how many pixels of the launcher window have the colour of the test
# icon, and where they are in the window.
magenta_in_launcher() {
  screencapture -x -o -l "$("$workdir/windows" "$pid" id)" "$workdir/launcher.png"
  "$workdir/magenta" count "$workdir/launcher.png"
}

# Waits until the launcher shows the test icon. A row shows it at 28 points,
# which is some 450 pixels of its colour on a display with one pixel a point.
wait_for_icon() {
  local step="$1" count where
  for _ in $(seq 1 30); do
    kill -0 "$pid" 2>/dev/null || fail "$step: Hako is no longer running"
    read -r count where <<<"$(magenta_in_launcher)"
    if [[ "$count" -ge 150 ]]; then
      echo "ok: $step ($count pixels of its colour, at $where)"
      return
    fi
    sleep 0.5
  done
  fail "$step ($count pixels of its colour, at $where)"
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
# With "magenta" its icon is a square of that colour, and without it the app
# has no icon of its own.
make_test_app() {
  local name="$1" marker="$2" icon="${3:-}"
  local bundle="$HOME/Applications/$name.app" icon_file=""
  test_apps+=("$bundle")
  mkdir -p "$bundle/Contents/MacOS"
  if [[ "$icon" == "magenta" ]]; then
    local iconset="$workdir/$name.iconset" points
    mkdir "$iconset" "$bundle/Contents/Resources"
    for points in 16 32 128 256 512; do
      "$workdir/magenta" paint "$iconset/icon_${points}x${points}.png" "$points"
      "$workdir/magenta" paint "$iconset/icon_${points}x${points}@2x.png" "$((points * 2))"
    done
    iconutil -c icns "$iconset" -o "$bundle/Contents/Resources/icon.icns"
    icon_file=$'\t<key>CFBundleIconFile</key>\n\t<string>icon</string>'
  fi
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
$icon_file
</dict>
</plist>
PLIST
  printf '#!/bin/sh\ntouch "%s"\n' "$marker" >"$bundle/Contents/MacOS/run"
  chmod +x "$bundle/Contents/MacOS/run"
}

# Prints how many lines of the record match the pattern, 0 when there is none.
log_lines() {
  if [[ -f "$log_file" ]]; then
    grep -c -E -- "$1" "$log_file" || true
  else
    echo 0
  fi
}

# Waits until the record has at least that many lines matching the pattern.
# Hako writes some of them from other threads, so they come a moment later.
wait_for_log() {
  local pattern="$1" count="$2" step="$3"
  for _ in $(seq 1 30); do
    kill -0 "$pid" 2>/dev/null || fail "$step: Hako is no longer running"
    if [[ "$(log_lines "$pattern")" -ge "$count" ]]; then
      echo "ok: $step"
      return
    fi
    sleep 0.5
  done
  fail "$step (lines like \"$pattern\": $(log_lines "$pattern"))"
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

# The record is kept in the folder macOS keeps the logs of apps in, named by
# the identifier of the app. The checks start from none, so what is in it
# comes from this run.
log_dir="$HOME/Library/Logs/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")"
log_file="$log_dir/hako.log"
rm -rf "$log_dir"
# The commit the build says it was made from: CI passes it, and a build
# without it says "local".
expected_commit="${HAKO_COMMIT:-local}"
expected_commit="${expected_commit:0:7}"

[[ "$(plutil -extract LSUIElement raw "$plist")" == "true" ]] || fail "the app is not marked as having no Dock icon"
echo "ok: the app is marked as having no Dock icon"
plutil -extract CFBundleLocalizations json -o - "$plist" | grep -q '"ja"' ||
  fail "the app does not say it is in Japanese, so apps would show their English names"
echo "ok: the app says it is in Japanese"

# Opened by the user: the launcher shows.
"$executable" &
pid=$!
wait_for_launcher 1 "starting Hako shows the launcher"
wait_for_log "started \\(commit $expected_commit, at login: false\\)" 1 "the record says Hako started, and from which commit"
wait_for_log "registered the global hotkeys" 1 "the record says the hotkeys were registered"
wait_for_log "rebuilt the list of apps: [0-9]+ apps" 1 "the record says the list of apps was rebuilt"

press "key code 49 using option down"
wait_for_launcher 0 "Option+Space hides the launcher"
wait_for_log "Option\\+Space pressed" 1 "the record says Option+Space was pressed"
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
wait_for_log "started \\(commit $expected_commit, at login: true\\)" 1 "the record says Hako started at login"
press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher after a start at login"
stop_app

# Finding and opening apps, with Japanese as the language. The two test apps
# have the same score for "hakocheck", so the shorter-then-alphabetical order
# puts One first. One has an icon and Two has none.
make_test_app HakoCheckOne "$workdir/one-opened" magenta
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

read -r count where <<<"$(magenta_in_launcher)"
[[ "$count" == 0 ]] || fail "the launcher has the colour of the test icon before an app is listed ($count pixels, at $where)"
echo "ok: the launcher does not have the colour of the test icon before an app is listed"
press 'keystroke "hakocheck"'
wait_for_height "two rows" "the test apps are listed, in rows as tall as rows without icons were"
wait_for_icon "the icon of the first test app is drawn in its row"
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

# The record keeps nothing typed into the launcher.
[[ -f "$log_file" ]] || fail "there is no record at $log_file"
if grep -q 'テキスト' "$log_file"; then
  fail "the record has the text typed into the launcher"
fi
echo "ok: the record does not have the text typed into the launcher"
stop_app

# An app that is gone by the time Enter is pressed cannot be opened, and the
# record keeps that twice: Rust saying so, and the page not handling it. The
# app is removed only once the rebuild that listed it is done; the one the
# start asks for is the only one, as the launcher is shown while it runs.
make_test_app HakoLogGone "$workdir/gone-opened"
rebuilt="$(log_lines 'rebuilt the list of apps')"
"$executable" -AppleLanguages '(ja)' &
pid=$!
wait_for_launcher 1 "starting Hako to open an app that will be gone shows the launcher"
read -r shown_top input_height <<<"$(launcher_frame)"
wait_for_log 'rebuilt the list of apps' "$((rebuilt + 1))" "the list of apps is rebuilt after the start"
press 'keystroke "hakologgone"'
wait_for_height list "the app about to be removed is listed"
rm -rf "$HOME/Applications/HakoLogGone.app"
press "key code 36"
wait_for_log '\[ERROR\]\[hako_lib::apps\] failed to open an app: macOS could not open .*HakoLogGone\.app' 1 "the record says the app could not be opened"
wait_for_log '\[ERROR\]\[page\] unhandled rejection: macOS could not open .*HakoLogGone\.app' 1 "the record has the failure the page did not handle"
stop_app

# With a file where the folder of the record goes, Hako cannot keep its
# record. It starts all the same, and says why on standard error.
mv "$log_dir" "$workdir/record"
log_blocked=1
touch "$log_dir"
"$executable" 2>"$workdir/stderr" &
pid=$!
wait_for_launcher 1 "Hako starts when it cannot keep its record in a file"
for _ in $(seq 1 30); do
  grep -q "could not keep the record in a file" "$workdir/stderr" && break
  sleep 0.5
done
grep -q "could not keep the record in a file" "$workdir/stderr" ||
  fail "standard error does not say why the record is not kept ($(cat "$workdir/stderr"))"
echo "ok: standard error says why the record is not kept"
