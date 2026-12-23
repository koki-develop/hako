// A probe, not for merge (DEV-398): the panes of System Settings, what is in
// them, and whether each opens by its address.
import AppKit
import ApplicationServices

setvbuf(stdout, nil, _IOLBF, 0)
let fm = FileManager.default
typealias Dict = [String: Any]

func plist(_ path: String) -> Any? {
  guard let data = fm.contents(atPath: path) else { return nil }
  return try? PropertyListSerialization.propertyList(from: data, format: nil)
}
func plain(_ v: Any) -> Any {
  if let d = v as? Dict { return d.mapValues(plain) }
  if let a = v as? [Any] { return a.map(plain) }
  if v is String || v is NSNumber { return v }
  return String(describing: v).prefix(60).description
}
/// One line of JSON, gzipped and in base64: the log is read by a machine.
func pack(_ name: String, _ v: Any) {
  let raw = try! JSONSerialization.data(withJSONObject: plain(v), options: [.sortedKeys])
  let file = NSTemporaryDirectory() + name
  try! raw.write(to: URL(filePath: file))
  let p = Process()
  p.executableURL = URL(filePath: "/bin/bash")
  p.arguments = ["-c", "gzip -9 -c '\(file)' | base64 -b 4000 | sed 's/^/@@\(name) /'"]
  p.standardOutput = FileHandle.standardOutput
  try! p.run()
  p.waitUntilExit()
}

struct Pane {
  let path: String
  let id: String
  let en: String
  let info: Dict
  var anchors: [(key: String, en: String)] = []
}
let extensionFolders = [
  "/System/Library/ExtensionKit/Extensions",
  "/System/Applications/System Settings.app/Contents/PlugIns",
  "/System/Applications/System Settings.app/Contents/Extensions",
  "/System/Library/PreferencePanes", "/Library/PreferencePanes",
  NSHomeDirectory() + "/Library/PreferencePanes",
]
func resources(_ bundle: String) -> String { bundle + "/Contents/Resources" }
/// The strings of a table in en and ja, from a .loctable or from the .lproj folders.
func table(_ bundle: String, _ name: String) -> Dict {
  var out: Dict = [:]
  if let loc = plist(resources(bundle) + "/\(name).loctable") as? Dict {
    for l in ["en", "ja", "en_GB"] { out[l] = loc[l] }
    out["from"] = "loctable"
  }
  for l in ["en", "ja", "English", "Japanese", "Base"] where out[l] == nil {
    if let s = plist(resources(bundle) + "/\(l).lproj/\(name).strings") { out[l] = s }
  }
  return out
}
func files(_ folder: String) -> [String] {
  (fm.enumerator(atPath: folder)?.allObjects as? [String] ?? []).sorted()
}
func scan() -> [Pane] {
  var panes: [Pane] = []
  var dump: [Dict] = []
  var points: [String: Int] = [:]
  for folder in extensionFolders {
    let names = ((try? fm.contentsOfDirectory(atPath: folder)) ?? []).sorted()
    print("\(folder): \(names.count)")
    for name in names {
      let path = folder + "/" + name
      guard let info = plist(path + "/Contents/Info.plist") as? Dict else { continue }
      let ex = info["EXAppExtensionAttributes"] as? Dict ?? [:]
      let old = info["NSExtension"] as? Dict ?? [:]
      let point = (ex["EXExtensionPointIdentifier"] ?? old["NSExtensionPointIdentifier"]) as? String ?? "none"
      points[point, default: 0] += 1
      guard point.lowercased().contains("settings") || name.hasSuffix(".prefPane") else { continue }
      let id = info["CFBundleIdentifier"] as? String ?? "?"
      let names = table(path, "InfoPlist")
      let en = names["en"] as? Dict ?? [:]
      let shown = (en["CFBundleDisplayName"] ?? en["CFBundleName"] ?? info["CFBundleDisplayName"] ?? info["CFBundleName"]) as? String ?? ""
      var terms: Dict = [:]
      let all = files(resources(path))
      for file in all where file.contains("searchTerms") {
        guard let v = plist(resources(path) + "/" + file) else { terms[file] = "unreadable"; continue }
        if file.contains(".lproj/") {
          if file.hasPrefix("en.") || file.hasPrefix("ja.") || file.hasPrefix("Base.") { terms[file] = v }
        } else if let d = v as? Dict, d["ja"] != nil {
          terms[file] = ["en": d["en"] ?? "none", "ja": d["ja"] ?? "none"] as Dict
        } else {
          terms[file] = v
        }
      }
      var pane = Pane(path: path, id: id, en: shown, info: info)
      func collect(_ v: Any) {
        for (key, value) in (v as? Dict ?? [:]).sorted(by: { $0.key < $1.key }) {
          guard let value = value as? Dict else { continue }
          if let strings = value["localizableStrings"] as? [Dict] {
            for s in strings { pane.anchors.append((key, s["title"] as? String ?? "")) }
          } else if key == "en" { collect(value) }
        }
      }
      for (file, v) in terms.sorted(by: { $0.key < $1.key }) where !file.hasPrefix("ja.") { collect(v) }
      panes.append(pane)
      dump.append([
        "path": path, "id": id, "point": point, "names": names, "terms": terms,
        "info": info.filter { !$0.key.hasPrefix("DT") && $0.key != "BuildMachineOSBuild" },
        "files": all.filter { !$0.contains(".lproj/") || $0.hasPrefix("ja.lproj/") || $0.hasPrefix("en.lproj/") }.prefix(80).map { $0 },
        "display": fm.displayName(atPath: path),
      ])
    }
  }
  print("extension points with settings: \(points.filter { $0.key.lowercased().contains("settings") })")
  pack("panes", dump)
  let app = "/System/Applications/System Settings.app/Contents/Resources"
  var own: Dict = ["files": files(app).filter { !$0.contains(".lproj/") }]
  for f in files(app) where f.hasSuffix(".plist") { own[f] = plist(app + "/" + f) ?? "unreadable" }
  pack("app", own)
  return panes
}

func attribute(_ e: AXUIElement, _ n: String) -> AnyObject? {
  var v: AnyObject?
  return AXUIElementCopyAttributeValue(e, n as CFString, &v) == .success ? v : nil
}
func text(_ e: AXUIElement, _ n: String) -> String { attribute(e, n) as? String ?? "" }
func children(_ e: AXUIElement) -> [AXUIElement] { attribute(e, "AXChildren") as? [AXUIElement] ?? [] }
func frame(_ e: AXUIElement) -> CGRect {
  var p = CGPoint.zero
  var s = CGSize.zero
  if let v = attribute(e, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
  if let v = attribute(e, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
  return CGRect(origin: p, size: s)
}
let settingsID = "com.apple.systempreferences"
func window() -> AXUIElement? {
  guard let app = NSRunningApplication.runningApplications(withBundleIdentifier: settingsID).first else { return nil }
  let all = attribute(AXUIElementCreateApplication(app.processIdentifier), "AXWindows") as? [AXUIElement] ?? []
  return all.first { text($0, "AXIdentifier") == "Main" } ?? all.first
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
      if !t.isEmpty, t.count < 120 { out[t] = (out[t] ?? false) || bounds.contains(CGPoint(x: f.midX, y: f.midY)) }
    }
  }
  return out
}
func sheets() -> Int { window().map { children($0).filter { text($0, "AXRole") == "AXSheet" }.count } ?? 0 }
func open(_ address: String) -> String {
  guard let url = URL(string: address) else { return "bad address" }
  let done = DispatchSemaphore(value: 0)
  var said = "no answer"
  NSWorkspace.shared.open(url, configuration: NSWorkspace.OpenConfiguration()) { app, error in
    said = error.map { "\(($0 as NSError).domain) \(($0 as NSError).code)" } ?? (app == nil ? "no app" : "ok")
    done.signal()
  }
  _ = done.wait(timeout: .now() + 5)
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
  guard pictures < 40, let w = window() else { return }
  pictures += 1
  let f = frame(w)
  let file = NSTemporaryDirectory() + "s.jpg"
  let p = Process()
  p.executableURL = URL(filePath: "/bin/bash")
  p.arguments = ["-c", "screencapture -x -t jpg -R\(Int(f.minX)),\(Int(f.minY)),\(Int(f.width)),\(Int(f.height)) '\(file)' && sips -Z 480 -s formatOptions 35 '\(file)' >/dev/null && echo \"=== picture \(name) $(base64 -i '\(file)')\""]
  p.standardOutput = FileHandle.standardOutput
  p.standardError = FileHandle.nullDevice
  try? p.run()
  p.waitUntilExit()
}
func sidebar(_ label: String) {
  guard let w = window() else { print("no window"); return }
  var rows: [String] = []
  walk(w) { e in
    let i = text(e, "AXIdentifier")
    if i.contains("com.apple."), !text(e, "AXValue").isEmpty || !text(e, "AXTitle").isEmpty || !text(e, "AXDescription").isEmpty {
      rows.append("\(i)=\(text(e, "AXValue"))|\(text(e, "AXTitle"))|\(text(e, "AXDescription"))")
    }
  }
  print("\(label): \(rows.joined(separator: " ; "))")
}
func icons(_ panes: [Pane]) {
  let side = 64, across = 12
  let rows = (panes.count + across - 1) / across
  let sheet = NSImage(size: NSSize(width: side * across, height: side * rows))
  let start = now()
  sheet.lockFocus()
  for (i, pane) in panes.enumerated() {
    NSWorkspace.shared.icon(forFile: pane.path).draw(
      in: NSRect(x: (i % across) * side + 4, y: (rows - 1 - i / across) * side + 4, width: 56, height: 56))
  }
  sheet.unlockFocus()
  print("icons of \(panes.count) in \(Int((now() - start) * 1000)) ms, in order: \(panes.map(\.id).joined(separator: " "))")
  if let tiff = sheet.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff), let png = rep.representation(using: .png, properties: [:]) {
    print("=== picture icons \(png.base64EncodedString())")
  }
}

_ = NSApplication.shared
let start = now()
let panes = scan()
print("scanned \(panes.count) in \(Int((now() - start) * 1000)) ms, \(panes.map(\.anchors.count).reduce(0, +)) things in them")
guard CommandLine.arguments[1] == "open" else {
  icons(panes)
  exit(0)
}
let language = CommandLine.arguments[2]
let scheme = "x-apple.systempreferences:"
print("cold: \(open(scheme + "com.apple.Displays-Settings.extension")), \(title("Displays", 15))")
usleep(1_500_000)
sidebar("sidebar \(language)")
print(open(scheme + "com.apple.systempreferences.GeneralSettings"), title("General", 3))
usleep(500_000)
sidebar("general \(language)")
picture("general-\(language)")
if language == "en" {
  print("no such pane: \(open(scheme + "com.example.none")), then \(title("-", 1.5))")
  picture("no-such-pane")
  print("no such thing in it: \(open(scheme + "com.apple.Displays-Settings.extension?noSuchThing")), then \(title("Displays", 1.5))")
}
for pane in panes {
  let said = open(scheme + pane.id)
  if language != "en" {
    let (shown, _) = title("-", 0.7)
    print("PANE-\(language) \(pane.id): \(shown)")
    continue
  }
  let (shown, took) = title(pane.en, 1.8)
  usleep(250_000)
  let top = words()
  print("PANE \(pane.id): \(said), named '\(pane.en)', shows '\(shown)' after \(took) ms, \(top.count) words, \(sheets()) sheets, \(pane.anchors.count) things")
  if shown != pane.en { picture(pane.id) }
  // The ones not in sight as the pane opens tell most, so they go first.
  var seen = Set<String>()
  let distinct = pane.anchors.filter { seen.insert($0.key).inserted && !$0.en.isEmpty }
  let hidden = distinct.filter { top[$0.en] != true }
  let chosen = hidden.isEmpty ? [] : Set([0, hidden.count / 2, hidden.count - 1]).sorted().map { hidden[$0] }
  print("  in sight at the top: \(distinct.count - hidden.count) of \(distinct.count)")
  for thing in chosen {
    let key = thing.key.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? thing.key
    let said = open(scheme + pane.id + "?" + key)
    usleep(700_000)
    let after = words()
    let state = after[thing.en].map { $0 ? "IN SIGHT" : "out of sight" } ?? "not there"
    print("  THING \(thing.key) '\(thing.en)': \(said), window '\(window().map { text($0, "AXTitle") } ?? "")', \(sheets()) sheets, \(state) (at the top: \(top[thing.en].map { $0 ? "in sight" : "out of sight" } ?? "not there"))")
    if chosen.first?.key == thing.key, pane.id.contains("Displays") || pane.id.contains("Security") || pane.id.contains("Keyboard") || pane.id.contains("Accessibility") || pane.id.contains("Storage") || pane.id.contains("Desktop") {
      picture("thing-\(pane.id)-\(thing.key)")
    }
  }
}
print("all of it took \(Int(now() - start)) s")
