#!/usr/bin/env bash
# Checks the built app on a macOS runner, driving it the way a person would:
# it mounts the disk image, starts Hako from it, presses real keys, and clicks
# and scrolls with a real pointer.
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
# with "left" its left edge and its width, or with "id" the number macOS knows
# it by. The menu bar icon is a window of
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
case "left":
    if let bounds = launchers.first?[kCGWindowBounds as String] as? [String: Any] {
        print((bounds["X"] as! NSNumber).intValue, (bounds["Width"] as! NSNumber).intValue)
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

# What a list of eight apps or more adds to the height of the launcher, in
# points: the line above the list (1), the space around it (6 and 8) and the
# eight rows of 40 it shows at once.
eight_rows=335

# Waits until the launcher is as tall as the input alone ("input"), taller
# ("list") or as tall as the input and a list of eight apps or more ("eight
# rows"), with its top where it was when the launcher was shown.
wait_for_height() {
  local expected="$1" step="$2" top height
  for _ in $(seq 1 30); do
    kill -0 "$pid" 2>/dev/null || fail "$step: Hako is no longer running"
    read -r top height <<<"$(launcher_frame)"
    if [[ -n "$height" && "$top" == "$shown_top" ]]; then
      if [[ "$expected" == "input" && "$height" == "$input_height" ]] ||
        [[ "$expected" == "list" && "$height" -gt "$input_height" ]] ||
        [[ "$expected" == "eight rows" && "$height" == "$((input_height + eight_rows))" ]]; then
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

# Prints what assistive technology reads of the launcher. With no more
# arguments, a fact to a line:
#   input=<what the input holds>
#   drawn=<how many rows the page has drawn>
# and, when rows are drawn:
#   whole=<how many of them are in the window from top to bottom>
#   first=<the name in the first of those>
#   selected=<the name in the selected row, or nothing when it is not drawn>
#   selected_whole=<1 when the selected row is in the window from top to bottom, or 0>
# With "row <name>", the middle of that row, and with "padding", a point in the
# list's padding left of the first row in the window, each as "<x> <y>" in
# points from the top left of the screens.
cat >"$workdir/list.swift" <<'SWIFT'
import ApplicationServices
import Foundation

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func children(_ element: AXUIElement) -> [AXUIElement] {
    attribute(element, "AXChildren") as? [AXUIElement] ?? []
}

func frame(_ element: AXUIElement) -> CGRect {
    var position = CGPoint.zero
    var size = CGSize.zero
    if let value = attribute(element, "AXPosition") { AXValueGetValue(value as! AXValue, .cgPoint, &position) }
    if let value = attribute(element, "AXSize") { AXValueGetValue(value as! AXValue, .cgSize, &size) }
    return CGRect(origin: position, size: size)
}

func find(_ role: String, in element: AXUIElement, depth: Int = 0) -> AXUIElement? {
    if attribute(element, "AXRole") as? String == role { return element }
    if depth == 20 { return nil }
    for child in children(element) {
        if let found = find(role, in: child, depth: depth + 1) { return found }
    }
    return nil
}

// A row holds the icon and the name, and the name may be read on the row or
// only on the text inside it.
func name(_ row: AXUIElement) -> String {
    for key in ["AXTitle", "AXValue", "AXDescription"] {
        if let words = attribute(row, key) as? String, !words.isEmpty { return words }
    }
    return children(row).lazy.map(name).first { !$0.isEmpty } ?? ""
}

// The page is not there to read the first time anything asks for it. The
// script asks again until it is.
let app = AXUIElementCreateApplication(pid_t(CommandLine.arguments[1])!)
guard let window = children(app).first(where: { find("AXTextField", in: $0) != nil }),
      let input = find("AXTextField", in: window)
else { exit(0) }
let rows = find("AXList", in: window).map(children) ?? []
let bounds = frame(window)
let top = frame(input).maxY

func isWhole(_ row: AXUIElement) -> Bool {
    frame(row).minY >= top - 0.5 && frame(row).maxY <= bounds.maxY + 0.5
}

func isSelected(_ row: AXUIElement) -> Bool {
    attribute(row, "AXSelected") as? Bool == true
}

let arguments = Array(CommandLine.arguments.dropFirst(2))
switch arguments.first ?? "" {
case "row":
    if let row = rows.first(where: { name($0) == arguments[1] }) {
        print(Int(frame(row).midX), Int(frame(row).midY))
    }
case "padding":
    // The rows start 8 points in from the edge of the window.
    if let row = rows.first(where: isWhole) {
        print(Int(bounds.minX) + 4, Int(frame(row).midY))
    }
default:
    print("input=\(attribute(input, "AXValue") as? String ?? "")")
    print("drawn=\(rows.count)")
    if rows.isEmpty { break }
    let whole = rows.filter(isWhole)
    let selected = rows.first(where: isSelected)
    print("whole=\(whole.count)")
    print("first=\(whole.first.map(name) ?? "")")
    print("selected=\(selected.map(name) ?? "")")
    print("selected_whole=\(selected.map(isWhole) == true ? 1 : 0)")
}
SWIFT
swiftc -O "$workdir/list.swift" -o "$workdir/list"

# Waits until what assistive technology reads of the launcher says each fact
# ("selected=HakoCheck30").
wait_for_list() {
  local step="$1" facts="" fact met
  shift
  for _ in $(seq 1 30); do
    kill -0 "$pid" 2>/dev/null || fail "$step: Hako is no longer running"
    facts="$("$workdir/list" "$pid")"
    met=1
    for fact in "$@"; do
      grep -Fxq -- "$fact" <<<"$facts" || met=0
    done
    if ((met)); then
      echo "ok: $step"
      return
    fi
    sleep 0.5
  done
  fail "$step (read: $(tr '\n' ' ' <<<"$facts"))"
}

# Moves the pointer to a point on the screen, then clicks there ("click"),
# turns the wheel by as many pixels ("wheel") or does nothing more ("move").
cat >"$workdir/pointer.swift" <<'SWIFT'
import CoreGraphics
import Foundation

let point = CGPoint(x: Double(CommandLine.arguments[2])!, y: Double(CommandLine.arguments[3])!)

func post(_ event: CGEvent?) {
    event!.post(tap: .cghidEventTap)
    usleep(150_000)
}

func mouse(_ type: CGEventType) {
    post(CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left))
}

// The move says how far the pointer went, as a mouse's does. The page lights
// the row under the pointer only on a move that went somewhere.
let from = CGEvent(source: nil)!.location
let move = CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: point, mouseButton: .left)!
move.setIntegerValueField(.mouseEventDeltaX, value: Int64((point.x - from.x).rounded()))
move.setIntegerValueField(.mouseEventDeltaY, value: Int64((point.y - from.y).rounded()))
post(move)
switch CommandLine.arguments[1] {
case "click":
    mouse(.leftMouseDown)
    mouse(.leftMouseUp)
case "wheel":
    let pixels = Int32(CommandLine.arguments[4])!
    post(CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: pixels, wheel2: 0, wheel3: 0))
case "move":
    break
default:
    fatalError("unknown action: \(CommandLine.arguments[1])")
}
SWIFT
swiftc -O "$workdir/pointer.swift" -o "$workdir/pointer"

# Clicks in the launcher ("click"), turns the wheel there by as many pixels
# ("wheel <pixels>") or moves the pointer there ("move"), at the place the last
# words name to `list.swift`.
pointer() {
  local action="$1" pixels="" x y
  shift
  if [[ "$action" == "wheel" ]]; then
    pixels="$1"
    shift
  fi
  read -r x y <<<"$("$workdir/list" "$pid" "$@")"
  [[ -n "$y" ]] || fail "not in the launcher: $*"
  "$workdir/pointer" "$action" "$x" "$y" $pixels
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

# Prints the numbers of the test apps that were opened, as "02 30".
opened() {
  local marker numbers=""
  for marker in "$workdir"/opened-*; do
    if [[ -e "$marker" ]]; then numbers="$numbers ${marker##*-}"; fi
  done
  echo "${numbers# }"
}

# Waits until the test apps that were opened are the ones with these numbers.
wait_for_opened() {
  local expected="$1" step="$2"
  for _ in $(seq 1 30); do
    if [[ "$(opened)" == "$expected" ]]; then
      echo "ok: $step"
      return
    fi
    sleep 0.5
  done
  fail "$step (opened: $(opened))"
}

# Records the screen for a number of seconds, one line for each frame that
# changed: the time, how bright the input of the launcher is on average, and
# how many pixels of its text area are an edge of a letter. The text area
# starts past the placeholder and the caret of an empty input, so an empty
# input has no letters there. Points are pixels on the runner's display.
# usage: frames <seconds> <left> <top> <width>
cat >"$workdir/frames.swift" <<'SWIFT'
import CoreMedia
import Foundation
import ScreenCaptureKit

let args = CommandLine.arguments.dropFirst().map { Int($0)! }
let (seconds, left, top, width) = (args[0], args[1], args[2], args[3])

final class Recorder: NSObject, SCStreamOutput {
    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let info = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let status = info.first?[.status] as? Int, SCFrameStatus(rawValue: status) == .complete,
              let buffer = CMSampleBufferGetImageBuffer(sample)
        else { return }
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        let row = CVPixelBufferGetBytesPerRow(buffer)
        let base = CVPixelBufferGetBaseAddress(buffer)!.assumingMemoryBound(to: UInt8.self)
        func luminance(_ x: Int, _ y: Int) -> Int {
            let pixel = base + y * row + x * 4
            return (Int(pixel[2]) * 299 + Int(pixel[1]) * 587 + Int(pixel[0]) * 114) / 1000
        }
        var sum = 0, count = 0, edges = 0
        for y in (top + 4)..<(top + 56) {
            for x in (left + 4)..<(left + width - 4) {
                sum += luminance(x, y)
                count += 1
            }
        }
        for y in (top + 12)..<(top + 48) {
            for x in (left + 90)..<(left + width - 24) where abs(luminance(x, y) - luminance(x + 2, y)) > 80 {
                edges += 1
            }
        }
        print(String(format: "%.3f", Date().timeIntervalSince1970), sum / count, edges)
        fflush(stdout)
    }
}

let recorder = Recorder()
var stream: SCStream?
Task {
    do {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
        let display = content.displays.first!
        let configuration = SCStreamConfiguration()
        configuration.width = display.width
        configuration.height = display.height
        configuration.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        configuration.pixelFormat = kCVPixelFormatType_32BGRA
        configuration.showsCursor = false
        let recording = SCStream(filter: SCContentFilter(display: display, excludingWindows: []), configuration: configuration, delegate: nil)
        try recording.addStreamOutput(recorder, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
        try await recording.startCapture()
        stream = recording
    } catch {
        FileHandle.standardError.write("cannot record the screen: \(error)\n".data(using: .utf8)!)
        exit(1)
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + .seconds(seconds)) { exit(0) }
RunLoop.main.run()
SWIFT
swiftc -O "$workdir/frames.swift" -o "$workdir/frames"

# A frame shows the launcher when its input is brighter than this on average:
# the desktop behind it on the runner is dark. A frame shows text in the input
# when it has at least this many edges of letters.
shown_brightness=128
text_edges=20

# Hides the launcher one way ("enter", "escape", "hotkey" or "another app")
# while it shows typed text, then shows it again, recording the screen all the
# while. Passes when no frame of the launcher shown again has text in the
# input. The recording has to see the text before the launcher is hidden, and
# the dark desktop while it is hidden, or the check could pass blind.
reopen_without_text() {
  local way="$1" left width top recording
  press "key code 49 using option down"
  wait_for_launcher 1 "Option+Space shows the launcher to type before it is hidden by $way"
  press 'keystroke "hakocheck"'
  wait_for_height "eight rows" "the test apps are listed before the launcher is hidden by $way"
  read -r left width <<<"$("$workdir/windows" "$pid" left)"
  top="$shown_top"
  recording="$workdir/frames-${way// /-}.txt"
  "$workdir/frames" 15 "$left" "$top" "$width" >"$recording" &
  local recorder=$!
  sleep 2
  case "$way" in
    enter) osascript -e 'tell application "System Events" to key code 36' ;;
    escape) osascript -e 'tell application "System Events" to key code 53' ;;
    hotkey) osascript -e 'tell application "System Events" to key code 49 using option down' ;;
    # The Finder takes the keyboard without opening a window. A click on the
    # desktop would do the same, but macOS then moves windows aside to show it.
    "another app") osascript -e 'tell application "Finder" to activate' ;;
  esac
  wait_for_launcher 0 "$way hides the launcher while it shows typed text"
  sleep 2
  osascript -e 'tell application "System Events" to key code 49 using option down'
  wait_for_launcher 1 "Option+Space shows the launcher again after $way"
  wait "$recorder" || fail "the screen could not be recorded"

  # Before: the launcher with the text. Hidden: the dark desktop, without a
  # letter. After: the launcher again. From the time it is hidden, no frame may
  # have text, the dimmer frames of the launcher fading in included.
  local verdict
  verdict="$(awk -v shown="$shown_brightness" -v text="$text_edges" '
    phase == 0 && $2 >= shown && $3 >= text { phase = 1; next }
    phase == 1 && $2 < shown && $3 < text { phase = 2; next }
    phase < 2 { next }
    $3 >= text { seen++ }
    $2 >= shown { phase = 3; frames++ }
    END { print phase, frames + 0, seen + 0 }' "$recording")"
  local phase frames seen
  read -r phase frames seen <<<"$verdict"
  ((phase == 3)) || fail "the recording did not see the text, then the desktop, then the launcher, for $way (reached $phase of 3; brightness and edges, frame by frame: $(awk '{ k = $2 " " $3; if (k != last && n) { printf "%s x%d, ", last, n; n = 0 } last = k; n++ } END { printf "%s x%d", last, n }' "$recording"))"
  ((seen == 0)) || fail "the launcher shown again after $way had the text it was hidden with, in $seen frames, with $frames frames of the launcher recorded after it was shown again"
  echo "ok: the launcher shown again after $way has an empty input from its first frame ($frames frames recorded)"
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

# Presses ctrl and a key as many times, as fast as a held key repeats.
press_with_control() {
  local key="$1" times="$2"
  sleep 1
  osascript <<OSA
tell application "System Events"
  repeat $times times
    key code $key using control down
    delay 0.03
  end repeat
end tell
OSA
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

# The licenses of the libraries Hako is built with come with the app.
"$(dirname "$0")/check-licenses.sh" "$app/Contents/Resources/licenses"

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

# Finding and opening apps, with Japanese as the language. The thirty test
# apps, more than the list shows at once, have the same score for "hakocheck",
# so the shorter-then-alphabetical order lists them from 01 to 30. The first
# has an icon and the others have none.
make_test_app HakoCheck01 "$workdir/opened-01" magenta
for number in $(seq -w 2 30); do
  make_test_app "HakoCheck$number" "$workdir/opened-$number"
done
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
wait_for_height "eight rows" "the test apps are listed, and the launcher stops growing at eight rows as tall as rows without icons were"
wait_for_icon "the icon of the first test app is drawn in its row"
press "key code 45 using control down"
press "key code 36"
wait_for_opened "02" "ctrl+n then Enter opens the app in the second row"
wait_for_launcher 0 "opening a test app hides the launcher"

# A list longer than the window: the window stops growing at eight rows, the
# list scrolls, and the selected row stays in the window.
press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher for a long list"
press 'keystroke "hakocheck"'
wait_for_list "a long list starts at its first app, with eight apps in the window" \
  whole=8 first=HakoCheck01 selected=HakoCheck01 selected_whole=1
drawn="$("$workdir/list" "$pid" | sed -n 's/^drawn=//p')"
[[ "$drawn" -ge 8 && "$drawn" -lt 30 ]] || fail "only the apps near the window are drawn (drawn: $drawn)"
echo "ok: only the apps near the window are drawn"

press_with_control 45 29
wait_for_list "ctrl+n reaches the last app, and the list follows it" \
  whole=8 selected=HakoCheck30 selected_whole=1
press_with_control 35 29
wait_for_list "ctrl+p reaches the first app, and the list follows it" \
  whole=8 first=HakoCheck01 selected=HakoCheck01 selected_whole=1

# A click takes the keyboard from the input unless the page stops it. The
# pointer over a row leaves the selection where it is, and the keys move the
# selected row: from HakoCheck05, ten would reach HakoCheck15.
pointer click padding
pointer move row HakoCheck05
wait_for_list "the pointer over an app leaves the selection where it is" \
  whole=8 selected=HakoCheck01 selected_whole=1
press_with_control 45 10
wait_for_list "ctrl+n moves the selection from the selected app after a click on the list, with the pointer over another app" \
  whole=8 selected=HakoCheck11 selected_whole=1

# The wheel may turn either way: the selected app is eight rows or more from
# both ends of the list.
pointer wheel -2000 row HakoCheck11
wait_for_list "the wheel scrolls the list away from the selected app" whole=8 selected_whole=0
press "key code 45 using control down"
wait_for_list "ctrl+n brings the list back to the selected app" \
  whole=8 selected=HakoCheck12 selected_whole=1

press 'keystroke "0"'
wait_for_list "more typing reaches the input after the click, and the list starts at the top again" \
  input=hakocheck0 whole=8 first=HakoCheck01 selected=HakoCheck01 selected_whole=1
press "key code 53"
wait_for_launcher 0 "Escape hides the launcher after a click on the list"

press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher for the last app"
press 'keystroke "hakocheck"'
wait_for_list "the long list is there again" whole=8 selected=HakoCheck01
press_with_control 45 29
wait_for_list "ctrl+n reaches the last app again" selected=HakoCheck30 selected_whole=1
press "key code 36"
wait_for_opened "02 30" "Enter opens the last app of a long list"
wait_for_launcher 0 "opening the last app hides the launcher"

# A click on a row opens its app, whichever app is selected.
press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher to click an app"
press 'keystroke "hakocheck"'
wait_for_list "the test apps are listed to click one" whole=8 first=HakoCheck01 selected=HakoCheck01
pointer click row HakoCheck05
wait_for_opened "02 05 30" "a click on the row of the fifth app opens it"
wait_for_launcher 0 "opening an app with a click hides the launcher"

# Shown again, the launcher has nothing in it from the time it was hidden,
# not even for a frame: whichever way it was hidden, the page empties itself
# before it is shown again. The Finder's windows are closed, so the launcher
# is hidden to the dark desktop.
osascript -e 'tell application "Finder" to close every window'
for way in enter escape hotkey "another app"; do
  reopen_without_text "$way"
  press "key code 53"
  wait_for_launcher 0 "Escape hides the launcher after the recording of $way"
done

press "key code 49 using option down"
wait_for_launcher 1 "Option+Space shows the launcher once more"
press 'keystroke "finder"'
wait_for_height list "the Finder is listed"
press "key code 36"
wait_for_front Finder "Enter opens the Finder"
wait_for_launcher 0 "opening the Finder hides the launcher"
# macOS says it opened after the launcher is hidden, and the record keeps
# that, as it does for every app before.
wait_for_log 'opened .*Finder\.app' 1 "the record says the Finder opened"

# The record keeps nothing typed into the launcher.
[[ -f "$log_file" ]] || fail "there is no record at $log_file"
if grep -q 'テキスト' "$log_file"; then
  fail "the record has the text typed into the launcher"
fi
echo "ok: the record does not have the text typed into the launcher"

# The page's content security policy blocked nothing it needs once it ran:
# not the icons, nor its calls to Rust, which would quietly take another way.
# A blocked script or style comes before the page can record it, and the
# launcher then fails the checks above.
blocked="$(log_lines 'content security policy blocked')"
((blocked == 0)) || fail "the content security policy blocked what the page needs ($(grep 'content security policy blocked' "$log_file"))"
echo "ok: the content security policy blocked nothing the page needs"
stop_app

# Every app opened so far said it opened: macOS reports the end of a launch
# after Enter has hidden the launcher, so a failure shows only in the record.
failed="$(log_lines 'failed to open an app')"
((failed == 0)) || fail "an app that opened was recorded as failed ($(grep 'failed to open an app' "$log_file"))"
echo "ok: every app opened so far is recorded as opened"

# An app that is gone by the time Enter is pressed cannot be opened, and the
# record keeps that twice: Rust saying so, and the page not handling it. The
# launcher hides on Enter all the same, and as no app takes the keyboard, Hako
# gives it back. The app is removed only once the rebuild that listed it is
# done; the one the start asks for is the only one, as the launcher is shown
# while it runs.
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
wait_for_launcher 0 "an app that could not be opened hides the launcher"
# Hako is "hako" or "Hako", as it was started from its executable.
hako_in_front() {
  local front
  front="$(frontmost_app)" || fail "the app in front could not be read"
  [[ -n "$front" ]] || fail "the app in front could not be read"
  [[ "$(tr '[:upper:]' '[:lower:]' <<<"$front")" == hako ]]
}
for _ in $(seq 1 30); do
  hako_in_front || break
  sleep 0.5
done
! hako_in_front || fail "an app that could not be opened leaves Hako in front ($(frontmost_app))"
echo "ok: an app that could not be opened gives the keyboard back"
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
