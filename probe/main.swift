// A probe, not for merge (DEV-398): each thing in System Settings that has an
// address, whether it opens, and whether opening it changes anything; and where
// the search of System Settings gets what the files do not have.
import AppKit
import ApplicationServices
import UniformTypeIdentifiers

setvbuf(stdout, nil, _IOLBF, 0)
let fm = FileManager.default
typealias Dict = [String: Any]
func plist(_ path: String) -> Any? {
  guard let data = fm.contents(atPath: path) else { return nil }
  return try? PropertyListSerialization.propertyList(from: data, format: nil)
}
func attribute(_ e: AXUIElement, _ n: String) -> AnyObject? {
  var v: AnyObject?
  return AXUIElementCopyAttributeValue(e, n as CFString, &v) == .success ? v : nil
}
func text(_ e: AXUIElement, _ n: String) -> String { attribute(e, n) as? String ?? "" }
func children(_ e: AXUIElement) -> [AXUIElement] {
  attribute(e, "AXChildren") as? [AXUIElement] ?? []
}
func frame(_ e: AXUIElement) -> CGRect {
  var p = CGPoint.zero
  var s = CGSize.zero
  if let v = attribute(e, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
  if let v = attribute(e, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
  return CGRect(origin: p, size: s)
}
let settingsID = "com.apple.systempreferences"
func window() -> AXUIElement? {
  guard let app = NSRunningApplication.runningApplications(withBundleIdentifier: settingsID).first
  else { return nil }
  let all =
    attribute(AXUIElementCreateApplication(app.processIdentifier), "AXWindows") as? [AXUIElement]
    ?? []
  return all.first { text($0, "AXIdentifier") == "Main" } ?? all.first
}
func running() -> NSRunningApplication? {
  NSRunningApplication.runningApplications(withBundleIdentifier: settingsID).first
}
func walk(_ e: AXUIElement, _ depth: Int = 0, _ visit: (AXUIElement) -> Void) {
  if depth > 40 { return }
  visit(e)
  for c in children(e) { walk(c, depth + 1, visit) }
}
/// The words in the window right of the sidebar, each with whether it is in sight.
func words() -> [String: Bool] {
  guard let w = window() else { return [:] }
  let bounds = frame(w)
  var out: [String: Bool] = [:]
  walk(w) { e in
    let f = frame(e)
    guard f.minX > bounds.minX + 215, f.width > 0 else { return }
    for n in ["AXValue", "AXTitle", "AXDescription"] {
      let t = text(e, n)
      if !t.isEmpty, t.count < 120 {
        out[t] = (out[t] ?? false) || bounds.contains(CGPoint(x: f.midX, y: f.midY))
      }
    }
  }
  return out
}
func sheets() -> Int {
  window().map { children($0).filter { text($0, "AXRole") == "AXSheet" }.count } ?? 0
}
func open(_ address: String) -> String {
  guard let url = URL(string: address) else { return "bad address" }
  let done = DispatchSemaphore(value: 0)
  var said = "no answer"
  NSWorkspace.shared.open(url, configuration: NSWorkspace.OpenConfiguration()) { app, error in
    said =
      error.map { "\(($0 as NSError).domain) \(($0 as NSError).code)" }
      ?? (app == nil ? "no app" : "ok")
    done.signal()
  }
  _ = done.wait(timeout: .now() + 2)
  return said
}
func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e9 }
/// The title of the window once it is `wanted`, or what it is after so long.
func title(_ wanted: String, _ seconds: Double) -> (String, Int) {
  let start = now()
  var last = ""
  while now() - start < seconds {
    last = window().map { text($0, "AXTitle") } ?? ""
    if last == wanted { break }
    usleep(50_000)
  }
  return (last, Int((now() - start) * 1000))
}
var pictures = 0
func picture(_ name: String) {
  guard pictures < 14, let w = window() else { return }
  pictures += 1
  let f = frame(w)
  let file = NSTemporaryDirectory() + "s.jpg"
  let p = Process()
  p.executableURL = URL(filePath: "/bin/bash")
  p.arguments = [
    "-c",
    "screencapture -x -t jpg -R\(Int(f.minX)),\(Int(f.minY)),\(Int(f.width)),\(Int(f.height)) '\(file)' && sips -Z 480 -s formatOptions 35 '\(file)' >/dev/null && echo \"=== picture \(name) $(base64 -i '\(file)')\"",
  ]
  p.standardOutput = FileHandle.standardOutput
  p.standardError = FileHandle.nullDevice
  try? p.run()
  p.waitUntilExit()
}
func sidebar(_ label: String) {
  guard let w = window() else {
    print("no window")
    return
  }
  var rows: [String] = []
  walk(w) { e in
    let i = text(e, "AXIdentifier")
    if i.contains("com.apple."),
      !text(e, "AXValue").isEmpty || !text(e, "AXTitle").isEmpty
        || !text(e, "AXDescription").isEmpty
    {
      rows.append("\(i)=\(text(e, "AXValue"))|\(text(e, "AXTitle"))|\(text(e, "AXDescription"))")
    }
  }
  print("\(label): \(rows.joined(separator: " ; "))")
}

let scheme = "x-apple.systempreferences:"
@discardableResult
func shell(_ line: String) -> String {
  let p = Process()
  let pipe = Pipe()
  p.executableURL = URL(filePath: "/bin/bash")
  p.arguments = ["-c", line]
  p.standardOutput = pipe
  p.standardError = FileHandle.nullDevice
  try? p.run()
  let data = pipe.fileHandleForReading.readDataToEndOfFile()
  p.waitUntilExit()
  return String(decoding: data, as: UTF8.self)
}
/// The changes that are not of the clocks and counts apps keep by themselves.
func telling(_ lines: Set<String>) -> [String] {
  let noise = #/[Tt]imestamp|Time"? = |Date"? = |erialNumber|2026-|bytes = |UUID|Age = |ookmark|Count"? = |etrics|ollout|eployment|moji|^\s*\d+,?$|^\s*"[^"]*",?$/#
  return lines.filter { $0.firstMatch(of: noise) == nil }.sorted().prefix(60).map { String($0.trimmingCharacters(in: .whitespaces).prefix(120)) }
}
/// Every setting there is, a line for each, but what changes by itself.
func settings() -> Set<String> {
  let own =
    "/usr/bin/defaults read | grep -v -E 'NSWindow Frame|LastUsed|lastSeen|Timestamp|Date|NSNav|Recent'"
  let host = "/usr/bin/defaults -currentHost read | sed 's|^|host |'"
  let hidden =
    "for d in com.apple.universalaccess com.apple.Accessibility com.apple.speech.recognition.AppleSpeechRecognition.prefs com.apple.HearingAids com.apple.VoiceOver4/default; do /usr/bin/defaults read $d | sed \"s|^|$d|\"; done"
  return Set((shell(own) + shell(host) + shell(hidden)).split(separator: "\n").map(String.init))
}
/// What else is on the screen or runs: another app, a dialog of macOS.
func others() -> Set<String> {
  let apps = NSWorkspace.shared.runningApplications.compactMap(\.localizedName)
  let shown =
    CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
    as? [Dict] ?? []
  return Set(
    apps.map { "app " + $0 }
      + shown.compactMap { ($0[kCGWindowOwnerName as String] as? String).map { "window of " + $0 } }
  )
}
func stop() {
  running()?.forceTerminate()
  let end = now() + 4
  while running() != nil, now() < end { usleep(50_000) }
}
/// Opens the pane by itself and waits until it is there.
func ready(_ pane: String) -> String {
  _ = open(scheme + pane)
  let end = now() + 8
  while now() < end {
    if let w = window(), !text(w, "AXTitle").isEmpty { break }
    usleep(50_000)
  }
  usleep(400_000)
  return window().map { text($0, "AXTitle") } ?? "no window"
}
func saysOfSheet() -> String {
  guard let w = window(), let sheet = children(w).first(where: { text($0, "AXRole") == "AXSheet" })
  else { return "" }
  var said: [String] = []
  walk(sheet) { e in
    let role = text(e, "AXRole")
    guard ["AXStaticText", "AXButton", "AXHeading"].contains(role) else { return }
    let t =
      [text(e, "AXTitle"), text(e, "AXValue"), text(e, "AXDescription")].first { !$0.isEmpty } ?? ""
    if !t.isEmpty { said.append(role == "AXButton" ? "[\(t.prefix(40))]" : String(t.prefix(60))) }
  }
  return said.prefix(14).joined(separator: " / ")
}

struct Thing {
  let pane: String
  let key: String
  let names: [String]
}
var things: [Thing] = []
let folder = "/System/Library/ExtensionKit/Extensions"
for name in ((try? fm.contentsOfDirectory(atPath: folder)) ?? []).sorted() {
  let path = folder + "/" + name
  guard let info = plist(path + "/Contents/Info.plist") as? Dict,
    let ex = info["EXAppExtensionAttributes"] as? Dict,
    ex["EXExtensionPointIdentifier"] as? String == "com.apple.Settings.extension.ui",
    let own = ex["SettingsExtensionAttributes"] as? Dict,
    let file = own["searchTermsFileName"] as? String,
    let terms = plist(path + "/Contents/Resources/ja.lproj/\(file).searchTerms") as? Dict,
    let id = info["CFBundleIdentifier"] as? String
  else { continue }
  for (key, value) in terms.sorted(by: { $0.key < $1.key }) {
    let strings = (value as? Dict)?["localizableStrings"] as? [Dict] ?? []
    things.append(Thing(pane: id, key: key, names: strings.compactMap { $0["title"] as? String }))
  }
}
_ = NSApplication.shared
let start = now()
let limit = Double(CommandLine.arguments[2])!

func openAll(_ part: String) {
  let half = things.filter { ($0.pane.contains("Accessibility")) == (part == "accessibility") }
  // What the last run did not get to.
  let first = part == "accessibility" ? "AX_SOUND.WhiteNoise" : "Services_BluetoothSharing"
  let mine = Array(half.drop { $0.key != first })
  print("\(mine.count) of \(things.count) things")
  var last = ""
  var before = settings()
  var known = others()
  var batch: [String] = []
  func compare(_ reason: String) {
    let after = settings()
    let new = after.subtracting(before)
    let gone = before.subtracting(after)
    if !new.isEmpty || !gone.isEmpty {
      print(
        "CHANGED \(reason) [\(batch.joined(separator: ", "))]: now \(telling(new)) before \(telling(gone))"
      )
    }
    before = after
    batch = []
  }
  for thing in mine {
    if now() - start > limit {
      print("OUT OF TIME at \(thing.pane) \(thing.key)")
      break
    }
    if thing.pane != last || running() == nil {
      last = thing.pane
      print("AT \(thing.pane): \(ready(thing.pane))")
    }
    let began = now()
    let key = thing.key.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? thing.key
    let said = open(scheme + thing.pane + "?" + key)
    usleep(330_000)
    let title = window().map { text($0, "AXTitle") } ?? "NO WINDOW"
    let sheet = sheets() > 0
    var state = "-"
    if !sheet {
      let seen = words()
      state =
        thing.names.contains { seen[$0] == true }
        ? "IN SIGHT" : thing.names.contains { seen[$0] != nil } ? "out of sight" : "not there"
    }
    let around = others()
    let extra = around.subtracting(known).filter {
      !$0.contains("システム設定") && !$0.contains("System Settings")
    }
    known.formUnion(around)
    batch.append(thing.key)
    print(
      "T \(thing.pane)?\(thing.key) \(thing.names.first ?? ""): \(said), '\(title)', \(state)\(sheet ? ", SHEET " + saysOfSheet() : "")\(extra.isEmpty ? "" : ", OTHERS " + extra.sorted().joined(separator: "; ")), \(Int((now() - began) * 1000)) ms"
    )
    if sheet || !extra.isEmpty || title == "NO WINDOW" || said != "ok" || now() - began > 3 {
      picture("t-" + thing.key)
      compare("after")
      for other in extra where other.hasPrefix("app ") {
        NSWorkspace.shared.runningApplications.first { "app " + ($0.localizedName ?? "") == other }?
          .forceTerminate()
      }
      stop()
    } else if batch.count >= 12 {
      compare("in")
    }
  }
  compare("in")
  print("took \(Int(now() - start)) s")
}

/// Which pane sets NSGlassTintAmount, and whether it does without a thing named.
func tint() {
  func value() -> String {
    shell("/usr/bin/defaults read -g NSGlassTintAmount").trimmingCharacters(in: .whitespacesAndNewlines)
  }
  print("TINT at first '\(value())'")
  for pane in [
    "com.apple.SystemProfiler.AboutExtension", "com.apple.AirDrop-Handoff-Settings.extension",
    "com.apple.systempreferences.AppleIDSettings", "com.apple.Appearance-Settings.extension",
    "com.apple.Appearance-Settings.extension?Main",
  ] {
    stop()
    shell("/usr/bin/defaults write -g NSGlassTintAmount -float 0.5")
    let title = ready(pane)
    usleep(1_500_000)
    print("TINT \(pane) '\(title)': '\(value())'")
  }
  stop()
}

/// The things named like an act that undoes: whether what is not as it was at
/// first is still so once they are opened.
func undo() {
  let listed = shell("/usr/bin/hidutil list | awk '/Keyboard/{print $1, $2}' | sort -u")
  let keyboards = listed.split(separator: "\n").compactMap { line -> String? in
    let ids = line.split(separator: " ").compactMap { Int($0.dropFirst(2), radix: 16) }
    return ids.count == 2 ? "\(ids[0])-\(ids[1])-0" : nil
  }
  print("UNDO keyboards \(keyboards)")
  let map = "'<dict><key>HIDKeyboardModifierMappingSrc</key><integer>30064771129</integer><key>HIDKeyboardModifierMappingDst</key><integer>30064771300</integer></dict>'"
  for id in keyboards + ["0-0-0"] {
    shell("/usr/bin/defaults -currentHost write -g com.apple.keyboard.modifiermapping.\(id) -array \(map)")
  }
  for set in [
    "cursorIsCustomized -bool true", "cursorFill -dict alpha 1 red 1 green 0 blue 0",
    "cursorOutline -dict alpha 1 red 0 green 0 blue 1", "closeViewScrollWheelModifiersInt -int 1048576",
    "closeViewScrollWheelToggle -bool true",
  ] {
    shell("/usr/bin/defaults write com.apple.universalaccess \(set)")
  }
  let commands = "com.apple.speech.recognition.AppleSpeechRecognition.CustomCommands"
  shell("/usr/bin/defaults write \(commands) Custom.1 -dict CustomModifyDate -float 700000000 CustomScope com.apple.speech.SystemWideScope CustomType PasteText CustomTextToPaste probe")
  func kept() -> String {
    let mapped = shell("/usr/bin/defaults -currentHost read -g | grep -c HIDKeyboardModifierMappingDst")
    let rest = shell("for k in cursorIsCustomized cursorFill cursorOutline closeViewScrollWheelModifiersInt closeViewScrollWheelToggle; do echo $k $(/usr/bin/defaults read com.apple.universalaccess $k); done; /usr/bin/defaults read \(commands) | grep -c Custom.1")
    return (mapped + rest).split(whereSeparator: \.isNewline).joined(separator: " | ")
  }
  print("UNDO at first \(kept())")
  let accessibility = "com.apple.Accessibility-Settings.extension"
  for (pane, key) in [
    ("com.apple.Keyboard-Settings.extension", "ModifierKeys"), (accessibility, "AX_POINTER_RESET_COLOR"),
    (accessibility, "AX_ZOOM_RESTORE_SHORTCUT"), (accessibility, "AX_VOICE_OPTION_COMMANDS_DELETE_ALL"),
    (accessibility, "AX_VOICE_OPTION_VOCAB_DELETE_ALL"), (accessibility, "AX_FKA_COMMANDS_RESTORE_DEFAULTS"),
    ("com.apple.Transfer-Reset-Settings.extension", "primary"),
  ] {
    stop()
    let was = kept()
    _ = ready(pane)
    let shown = kept()
    _ = open(scheme + pane + "?" + key)
    usleep(2_000_000)
    let after = kept()
    let title = window().map { text($0, "AXTitle") } ?? ""
    let sheet = sheets() > 0 ? "SHEET " + saysOfSheet() : ""
    print("UNDO \(key): pane alone \(was == shown ? "keeps" : "CHANGES"), the thing \(shown == after ? "keeps" : "CHANGES"), '\(title)' \(sheet)")
    if was != shown || shown != after { print("UNDO   \(was) >> \(shown) >> \(after)") }
    picture("u-" + key)
  }
  stop()
}

switch CommandLine.arguments[1] {
case "tint": tint()
case "undo": undo()
case let part: openAll(part)
}
