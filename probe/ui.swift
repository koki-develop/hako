// A probe, not for merge (DEV-406): the Login Items pane of System Settings.
//   ui open | dump | names | toggle <name> | value <name> | remove <name> | quit
import AppKit
import ApplicationServices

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
let id = "com.apple.systempreferences"
func settings() -> AXUIElement? {
  NSRunningApplication.runningApplications(withBundleIdentifier: id).first
    .map { AXUIElementCreateApplication($0.processIdentifier) }
}
func all(_ e: AXUIElement, depth: Int = 0) -> [(AXUIElement, Int)] {
  depth > 40 ? [] : [(e, depth)] + children(e).flatMap { all($0, depth: depth + 1) }
}
/// Everything in the windows but the sidebar's list of panes.
func pane() -> [(AXUIElement, Int)] {
  guard let app = settings() else { return [] }
  let windows = attribute(app, "AXWindows") as? [AXUIElement] ?? []
  return windows.flatMap { all($0) }
}
func words(_ e: AXUIElement) -> String {
  ["AXTitle", "AXDescription", "AXValue", "AXHelp", "AXIdentifier"]
    .compactMap {
      let t = text(e, $0)
      return t.isEmpty ? nil : "\($0.dropFirst(2))=\(t.prefix(80))"
    }
    .joined(separator: " ")
}
func dump() {
  for (e, depth) in pane() {
    let role = text(e, "AXRole")
    let w = words(e)
    if w.isEmpty && ["AXGroup", "AXUnknown", "AXScrollArea", "AXCell"].contains(role) { continue }
    let f = frame(e)
    let value = attribute(e, "AXValue") as? NSNumber
    print(
      String(repeating: " ", count: depth)
        + "\(role)/\(text(e, "AXSubrole")) \(w) \(value.map { "value=\($0)" } ?? "")"
        + " [\(Int(f.minX)),\(Int(f.minY)) \(Int(f.width))x\(Int(f.height))]")
  }
}
func isSwitch(_ e: AXUIElement) -> Bool {
  ["AXCheckBox", "AXSwitch"].contains(text(e, "AXRole"))
}
/// The switch whose own words, or a text on the same line, are the name.
func switchOf(_ name: String) -> AXUIElement? {
  let elements = pane().map(\.0)
  let switches = elements.filter(isSwitch)
  if let own = switches.first(where: { words($0).contains(name) }) { return own }
  let labels = elements.filter {
    !isSwitch($0) && (text($0, "AXValue") == name || text($0, "AXTitle") == name)
  }.map(frame).filter { $0.minX > 200 && $0.height < 80 }
  for label in labels {
    let line = switches.map { ($0, abs(frame($0).midY - label.midY)) }.filter { $0.1 < 24 }
    if let near = line.min(by: { $0.1 < $1.1 }) { return near.0 }
  }
  return nil
}
func click(_ p: CGPoint) {
  for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)?
      .post(tap: .cghidEventTap)
    usleep(150_000)
  }
}
func wait(_ seconds: Double, _ holds: () -> Bool) -> Bool {
  let end = Date().addingTimeInterval(seconds)
  while Date() < end {
    if holds() { return true }
    usleep(300_000)
  }
  return holds()
}
let arguments = CommandLine.arguments
switch arguments[1] {
case "open":
  let process = Process()
  process.executableURL = URL(filePath: "/usr/bin/open")
  process.arguments = ["x-apple.systempreferences:com.apple.LoginItems-Settings.extension"]
  try process.run()
  process.waitUntilExit()
  let there = wait(30) { pane().contains { text($0.0, "AXValue").hasPrefix("Open at Login") } }
  usleep(1_500_000)
  print("the pane shows: \(there)")
case "dump": dump()
case "value":
  let found = wait(5) { switchOf(arguments[2]) != nil }
  print(
    "System Settings, \(arguments[2]): \(found ? "\(attribute(switchOf(arguments[2])!, "AXValue") ?? "?" as AnyObject)" : "no switch")"
  )
case "toggle":
  guard wait(8, { switchOf(arguments[2]) != nil }), let found = switchOf(arguments[2]) else {
    print("no switch for \(arguments[2])")
    exit(1)
  }
  AXUIElementPerformAction(found, "AXScrollToVisible" as CFString)
  let before = "\(attribute(found, "AXValue") ?? "?" as AnyObject)"
  let pressed = AXUIElementPerformAction(found, kAXPressAction as CFString)
  usleep(1_500_000)
  var after =
    switchOf(arguments[2]).map { "\(attribute($0, "AXValue") ?? "?" as AnyObject)" } ?? "gone"
  if after == before, let still = switchOf(arguments[2]) {
    let f = frame(still)
    click(CGPoint(x: f.midX, y: f.midY))
    usleep(1_500_000)
    after =
      switchOf(arguments[2]).map { "\(attribute($0, "AXValue") ?? "?" as AnyObject)" } ?? "gone"
  }
  print("pressed the switch of \(arguments[2]) (\(pressed.rawValue)): \(before) -> \(after)")
case "remove":
  // The row in "Open at Login", then the button with the minus under the list.
  let elements = pane().map(\.0)
  guard
    let label = elements.first(where: {
      [text($0, "AXValue"), text($0, "AXTitle")].contains(arguments[2])
        && !isSwitch($0) && frame($0).minX > 200
    })
  else {
    print("no row for \(arguments[2])")
    exit(1)
  }
  let f = frame(label)
  click(CGPoint(x: f.midX, y: f.midY))
  usleep(700_000)
  let buttons = pane().map(\.0).filter { text($0, "AXRole") == "AXButton" }
  let named = buttons.first { b in
    let w = words(b).lowercased()
    return w.contains("remove") || w.contains("minus") || w.contains("delete")
  }
  let small = buttons.filter {
    let b = frame($0)
    return b.minX > 200 && b.minY > f.minY && b.width < 40 && b.height < 40
  }.sorted { (frame($0).minY, frame($0).minX) < (frame($1).minY, frame($1).minX) }
  print("buttons under the list: \(small.prefix(4).map { "\(words($0)) \(frame($0))" })")
  guard let minus = named ?? small.dropFirst().first else {
    print("no button to remove with")
    exit(1)
  }
  print(
    "pressing \(words(minus)) \(frame(minus)): \(AXUIElementPerformAction(minus, kAXPressAction as CFString).rawValue)"
  )
  usleep(1_500_000)
  let left = pane().contains {
    [text($0.0, "AXValue"), text($0.0, "AXTitle")].contains(arguments[2])
      && abs(frame($0.0).midY - f.midY) < 12
  }
  print("the row is still there: \(left)")
case "quit":
  NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.terminate()
  _ = wait(8) { NSRunningApplication.runningApplications(withBundleIdentifier: id).isEmpty }
default: exit(2)
}
