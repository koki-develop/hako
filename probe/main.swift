// A probe, not for merge: what listing, capturing and bringing forward the
// windows of other apps needs, for DEV-502.
import AppKit
import ApplicationServices
import Carbon
import ScreenCaptureKit

let args = Array(CommandLine.arguments.dropFirst())
setvbuf(stdout, nil, _IOLBF, 0)

/// Milliseconds of the clock that all processes share.
func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 }
func pause(_ milliseconds: Double) { usleep(useconds_t(milliseconds * 1000)) }
func text(_ value: Double) -> String { String(format: "%.0f", value) }

// MARK: - The functions that are not public

let skylight = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW)
func function<T>(_ name: String, _ type: T.Type) -> T? {
  guard let found = dlsym(UnsafeMutableRawPointer(bitPattern: -2), name) ?? dlsym(skylight, name) else {
    print("  no \(name)")
    return nil
  }
  return unsafeBitCast(found, to: type)
}
typealias Connection = @convention(c) () -> UInt32
typealias ActiveSpace = @convention(c) (UInt32) -> UInt64
typealias SpacesOf = @convention(c) (UInt32, Int32, CFArray) -> Unmanaged<CFArray>?
typealias HardwareCapture = @convention(c) (UInt32, UnsafeMutablePointer<UInt32>, UInt32, UInt32) -> Unmanaged<CFArray>?
typealias ProcessFor = @convention(c) (pid_t, UnsafeMutableRawPointer) -> Int32
typealias SetFront = @convention(c) (UnsafeMutableRawPointer, UInt32, UInt32) -> Int32
typealias PostRecord = @convention(c) (UnsafeMutableRawPointer, UnsafeMutablePointer<UInt8>) -> Int32
typealias WindowOf = @convention(c) (AXUIElement, UnsafeMutablePointer<UInt32>) -> Int32
typealias FromToken = @convention(c) (CFData) -> Unmanaged<AXUIElement>?
typealias DisplaySpaces = @convention(c) (UInt32) -> Unmanaged<CFArray>?
typealias WindowsIn = @convention(c) (
  UInt32, UInt32, CFArray, UInt32, UnsafeMutablePointer<UInt64>, UnsafeMutablePointer<UInt64>
) -> Unmanaged<CFArray>?
typealias Query = @convention(c) (UInt32, CFArray, Int32) -> Unmanaged<CFTypeRef>?
typealias Results = @convention(c) (CFTypeRef) -> Unmanaged<CFTypeRef>?
typealias Advance = @convention(c) (CFTypeRef) -> Bool
typealias Read32 = @convention(c) (CFTypeRef) -> UInt32
typealias Read64 = @convention(c) (CFTypeRef) -> UInt64
typealias DockNotify = @convention(c) (CFString, Int32) -> Int32

let connection = function("CGSMainConnectionID", Connection.self)?() ?? 0
let activeSpaceOf = function("CGSGetActiveSpace", ActiveSpace.self)
let spacesOf = function("CGSCopySpacesForWindows", SpacesOf.self)
let hardwareCapture = function("CGSHWCaptureWindowList", HardwareCapture.self)
let processFor = function("GetProcessForPID", ProcessFor.self)
let setFront = function("_SLPSSetFrontProcessWithOptions", SetFront.self)
let postRecord = function("SLPSPostEventRecordTo", PostRecord.self)
let windowOf = function("_AXUIElementGetWindow", WindowOf.self)
let fromToken = function("_AXUIElementCreateWithRemoteToken", FromToken.self)
let dockNotify = function("CoreDockSendNotification", DockNotify.self)

let displaySpaces = function("SLSCopyManagedDisplaySpaces", DisplaySpaces.self)
let windowsIn = function("SLSCopyWindowsWithOptionsAndTags", WindowsIn.self)
let query = function("SLSWindowQueryWindows", Query.self)
let results = function("SLSWindowQueryResultCopyWindows", Results.self)
let advance = function("SLSWindowIteratorAdvance", Advance.self)
let parentOf = function("SLSWindowIteratorGetParentID", Read32.self)
let idOf = function("SLSWindowIteratorGetWindowID", Read32.self)
let levelOf = function("SLSWindowIteratorGetLevel", Read32.self)
let tagsOf = function("SLSWindowIteratorGetTags", Read64.self)
let attributesOf = function("SLSWindowIteratorGetAttributes", Read64.self)

/// Every desktop, with its type: 0 for an ordinary one, 4 for full screen.
func desktops() -> [(id: UInt64, type: Int)] {
  let displays = displaySpaces?(connection)?.takeRetainedValue() as? [[String: Any]] ?? []
  return displays.flatMap { $0["Spaces"] as? [[String: Any]] ?? [] }.map {
    (($0["id64"] as? NSNumber)?.uint64Value ?? 0, ($0["type"] as? NSNumber)?.intValue ?? -1)
  }
}
/// The windows of the desktops as the window server has them, as yabai asks for them.
func windows(on spaces: [UInt64], _ options: UInt32) -> [UInt32] {
  var set: UInt64 = 0, clear: UInt64 = 0
  let list = spaces.map { NSNumber(value: $0) } as CFArray
  let found = windowsIn?(connection, 0, list, options, &set, &clear)?.takeRetainedValue()
  return (found as? [NSNumber] ?? []).map(\.uint32Value)
}
/// What the window server has of a window: parent, level, attributes and tags.
func facts(_ ids: [UInt32]) -> [UInt32: String] {
  var found: [UInt32: String] = [:]
  guard let asked = query?(connection, ids.map { NSNumber(value: $0) } as CFArray, Int32(ids.count))?.takeRetainedValue(),
    let each = results?(asked)?.takeRetainedValue()
  else { return found }
  while advance?(each) == true {
    guard let id = idOf?(each) else { break }
    let tags = tagsOf?(each) ?? 0, attributes = attributesOf?(each) ?? 0
    // Whether yabai takes it for a window to a person, and whether it does when minimized ones count.
    let shape = tags & 0x1 != 0 || (tags & 0x2 != 0 && tags & 0x8000_0000 != 0)
    let real = (attributes & 0x2 != 0 || tags & 0x400_0000_0000_0000 != 0) && shape
    let away = attributes <= 1 && (tags & 0x1000_0000_0000_0000 != 0 || tags & 0x300_0000_0000_0000 != 0) && shape
    found[id] = "parent \(parentOf?(each) ?? 0), level \(Int32(bitPattern: levelOf?(each) ?? 0)), attributes \(String(attributes, radix: 16)), tags \(String(tags, radix: 16)), yabai \(real ? "window" : away ? "minimized" : "no")"
  }
  return found
}

func activeSpace() -> UInt64 { activeSpaceOf?(connection) ?? 0 }
func spaces(_ id: UInt32) -> [UInt64] {
  guard let found = spacesOf?(connection, 7, [NSNumber(value: id)] as CFArray)?.takeRetainedValue() else { return [] }
  return (found as? [NSNumber] ?? []).map(\.uint64Value)
}

// MARK: - The targets: ordinary apps whose windows each have a color

let colors: [String: (CGFloat, CGFloat, CGFloat)] = [
  "a": (1, 0, 0), "b": (0, 1, 0), "c": (0, 0, 1), "d": (1, 1, 0), "e": (1, 0, 1), "f": (0, 1, 1),
]
let commands = Notification.Name("me.koki.hako.probe.command")

final class Target: NSObject, NSApplicationDelegate, NSWindowDelegate, NSTextFieldDelegate {
  let name: String, log: UnsafeMutablePointer<FILE>
  var windows: [String: NSWindow] = [:]
  init(_ name: String, _ path: String) {
    self.name = name
    log = fopen(path, "a")
  }
  func write(_ line: String) {
    fputs("\(text(now())) \(name)/\(line)\n", log)
    fflush(log)
  }
  func applicationDidFinishLaunching(_: Notification) {
    DistributedNotificationCenter.default().addObserver(
      forName: commands, object: name, queue: .main
    ) { note in
      let words = (note.userInfo?["do"] as? String ?? "").split(separator: " ").map(String.init)
      self.obey(words)
    }
    write("ready \(getpid())")
  }
  func obey(_ words: [String]) {
    let key = words.count > 1 ? words[1] : ""
    switch words.first {
    case "new":
      let color = colors[key] ?? (0.5, 0.5, 0.2)
      let window = NSWindow(
        contentRect: NSRect(x: Double(words[2])!, y: Double(words[3])!, width: 700, height: 450),
        styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
      window.title = "\(name) \(key)"
      window.isReleasedWhenClosed = false
      window.collectionBehavior = [.fullScreenPrimary]
      window.delegate = self
      let view = NSView()
      view.wantsLayer = true
      view.layer?.backgroundColor = CGColor(srgbRed: color.0, green: color.1, blue: color.2, alpha: 1)
      window.contentView = view
      let field = NSTextField(frame: NSRect(x: 10, y: 10, width: 200, height: 24))
      field.identifier = .init(key)
      field.delegate = self
      view.addSubview(field)
      window.initialFirstResponder = field
      windows[key] = window
      // On the desktop that shows, without bringing the app to the front.
      window.orderFrontRegardless()
      write("\(key) made \(window.windowNumber)")
    case "secure": print(key == "on" ? EnableSecureEventInput() : DisableSecureEventInput())
    case "hide-app": NSApp.hide(nil)
    case "hide": windows[key]?.orderOut(nil)
    case "tab": windows[key]?.addTabbedWindow(windows[words[2]]!, ordered: .above)
    case "minimize": windows[key]?.miniaturize(nil)
    case "restore": windows[key]?.deminiaturize(nil)
    case "full":
      NSApp.activate(ignoringOtherApps: true)
      windows[key]?.makeKeyAndOrderFront(nil)
      windows[key]?.toggleFullScreen(nil)
    default: write("cannot \(words)")
    }
  }
  func key(_ note: Notification) -> String {
    windows.first { $0.value === note.object as? NSWindow }?.key ?? "?"
  }
  func windowDidBecomeKey(_ note: Notification) { write("\(key(note)) key") }
  func windowDidMiniaturize(_ note: Notification) { write("\(key(note)) minimized") }
  func windowDidDeminiaturize(_ note: Notification) { write("\(key(note)) restored") }
  func windowDidEnterFullScreen(_ note: Notification) { write("\(key(note)) full") }
  func controlTextDidChange(_ note: Notification) {
    let field = note.object as! NSTextField
    write("\(field.identifier!.rawValue) typed \(field.stringValue)")
  }
}

/// The same under a name that a method does not hide.
func global(_ app: String, _ what: String) { tell(app, what) }
func tell(_ app: String, _ what: String) {
  DistributedNotificationCenter.default().postNotificationName(
    commands, object: app, userInfo: ["do": what], deliverImmediately: true)
}

// MARK: - What the targets wrote

struct Line { let at: Double, what: String }
func lines() -> [Line] {
  let whole = (try? String(contentsOfFile: args[1], encoding: .utf8)) ?? ""
  return whole.split(separator: "\n").compactMap { line in
    let parts = line.split(separator: " ", maxSplits: 1)
    guard parts.count == 2, let at = Double(parts[0]) else { return nil }
    return Line(at: at, what: String(parts[1]))
  }
}
/// The time of the first line since then that starts so, or nothing when it does not come.
func heard(_ start: String, since: Double, within limit: Double) -> Double? {
  let end = now() + limit
  while true {
    if let line = lines().first(where: { $0.at >= since - 1 && $0.what.hasPrefix(start) }) { return line.at }
    if now() > end { return nil }
    pause(10)
  }
}
func number(_ name: String) -> UInt32 {
  let start = "\(name) made "
  return lines().last { $0.what.hasPrefix(start) }.flatMap { UInt32($0.what.dropFirst(start.count)) } ?? 0
}
func process(_ app: String) -> pid_t {
  let start = "\(app)/ready "
  return lines().last { $0.what.hasPrefix(start) }.flatMap { pid_t($0.what.dropFirst(start.count)) } ?? 0
}

// MARK: - Accessibility and Mission Control

func value(_ element: AXUIElement, _ name: String) -> AnyObject? {
  var found: CFTypeRef?
  return AXUIElementCopyAttributeValue(element, name as CFString, &found) == .success ? found : nil
}
func children(_ element: AXUIElement) -> [AXUIElement] { value(element, "AXChildren") as? [AXUIElement] ?? [] }
func window(_ element: AXUIElement) -> UInt32 {
  var id: UInt32 = 0
  _ = windowOf?(element, &id)
  return id
}
func listed(_ pid: pid_t) -> [UInt32: AXUIElement] {
  let app = AXUIElementCreateApplication(pid)
  AXUIElementSetMessagingTimeout(app, 1)
  let windows = value(app, "AXWindows") as? [AXUIElement] ?? []
  return Dictionary(windows.map { (window($0), $0) }, uniquingKeysWith: { first, _ in first })
}
/// The element of a window the app does not list, by trying the numbers of its elements.
func searched(_ pid: pid_t, _ id: UInt32, within limit: Double = 1000) -> (AXUIElement, UInt64)? {
  let end = now() + limit
  var token = [UInt8](repeating: 0, count: 20)
  withUnsafeBytes(of: pid) { token.replaceSubrange(0..<4, with: $0) }
  withUnsafeBytes(of: Int32(0x636f_636f)) { token.replaceSubrange(8..<12, with: $0) }
  var element: UInt64 = 0
  while now() < end {
    withUnsafeBytes(of: element) { token.replaceSubrange(12..<20, with: $0) }
    if let one = fromToken?(Data(token) as CFData)?.takeRetainedValue(),
      window(one) == id, value(one, "AXRole") as? String == "AXWindow"
    {
      return (one, element)
    }
    element += 1
  }
  return nil
}

/// The apps that draw Mission Control: the Dock, and on macOS 27 the window manager.
let drawers = ["com.apple.dock", "com.apple.WindowManager"].flatMap {
  NSRunningApplication.runningApplications(withBundleIdentifier: $0)
}
func missionControl(_ identifier: String) -> AXUIElement? {
  func find(_ element: AXUIElement, _ depth: Int) -> AXUIElement? {
    if value(element, "AXIdentifier") as? String == identifier { return element }
    guard depth > 0 else { return nil }
    for child in children(element) { if let found = find(child, depth - 1) { return found } }
    return nil
  }
  return drawers.lazy.compactMap { find(AXUIElementCreateApplication($0.processIdentifier), 8) }.first
}
/// What Mission Control is made of, for when what it is looked for is not there.
func tellMissionControl() {
  func tell(_ element: AXUIElement, _ depth: Int) {
    let words = ["AXRole", "AXSubrole", "AXIdentifier", "AXDescription", "AXTitle"].map { value(element, $0) as? String ?? "-" }
    print("  \(String(repeating: " ", count: depth * 2))\(words.joined(separator: " | "))")
    guard depth < 8 else { return }
    for child in children(element).prefix(12) { tell(child, depth + 1) }
  }
  for app in drawers {
    print("  \(app.bundleIdentifier ?? "-"):")
    tell(AXUIElementCreateApplication(app.processIdentifier), 0)
  }
  let front = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  for one in front.prefix(30) {
    print("  on screen: \(one[kCGWindowOwnerName as String] ?? "-") \(one[kCGWindowName as String] ?? "-") layer \(one[kCGWindowLayer as String] ?? "-")")
  }
}
func toggleMissionControl() {
  _ = dockNotify?("com.apple.expose.awake" as CFString, 0)
  pause(1500)
}
func move(_ x: Double, _ y: Double) {
  CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: x, y: y), mouseButton: .left)?
    .post(tap: .cghidEventTap)
  pause(100)
}
func addDesktop() {
  let before = desktops().count
  toggleMissionControl()
  // The bar of the desktops opens under the pointer.
  move(500, 40)
  move(500, 5)
  pause(700)
  if let add = missionControl("mc.spaces.add") {
    print("  a desktop added: \(AXUIElementPerformAction(add, "AXPress" as CFString).rawValue)")
  } else {
    print("  no button to add a desktop")
    tellMissionControl()
    let shot = Process()
    shot.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    shot.arguments = ["-x", "-t", "jpg", (ProcessInfo.processInfo.environment["PROBE_DIR"] ?? "/tmp") + "/mission.jpg"]
    try? shot.run()
    shot.waitUntilExit()
    // Where it is on the screen.
    let wide = CGDisplayBounds(CGMainDisplayID()).width
    for y in [55.0, 40, 70] where desktops().count == before {
      move(wide - 30, y)
      for kind in [CGEventType.leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: source, mouseType: kind, mouseCursorPosition: CGPoint(x: wide - 30, y: y), mouseButton: .left)?
          .post(tap: .cghidEventTap)
        pause(60)
      }
      pause(600)
      print("  clicked at \(wide - 30), \(y): \(before) → \(desktops().count) desktops")
    }
  }
  pause(800)
  toggleMissionControl()
  print("  the desktops now: \(desktops())")
}
/// Goes to the desktop beside, as ⌃→ and ⌃← do.
func arrows(to index: Int) {
  for _ in 0..<6 {
    guard let here = desktops().firstIndex(where: { $0.id == activeSpace() }), here != index else { break }
    let key: CGKeyCode = here < index ? 124 : 123
    press(59, true, .maskControl)
    press(key, true, [.maskControl, .maskSecondaryFn, .maskNumericPad])
    pause(20)
    press(key, false, [.maskControl, .maskSecondaryFn, .maskNumericPad])
    press(59, false)
    pause(1800)
  }
}
func missionControlShows() -> Bool {
  let front = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  return front.contains { $0[kCGWindowOwnerName as String] as? String == "WindowManager" && $0[kCGWindowLayer as String] as? Int == 14 }
}
/// Goes to the desktop with this place in Mission Control.
func goToDesktop(_ index: Int) {
  let before = activeSpace()
  toggleMissionControl()
  let all = missionControl("mc.spaces.list").map(children) ?? []
  if index < all.count {
    let pressed = AXUIElementPerformAction(all[index], "AXPress" as CFString).rawValue
    pause(1500)
    if all.count == desktops().count, activeSpace() != desktops()[index].id {
      print("  still on \(activeSpace()) after pressing, so with the arrows")
      pause(500)
      if !missionControlShows() { arrows(to: index) } else { toggleMissionControl(); arrows(to: index) }
    }
    print("  to desktop \(index) of \(all.count), pressed \(pressed): \(before) → \(activeSpace())")
  } else {
    toggleMissionControl()
    arrows(to: index)
    print("  with the arrows to desktop \(index) of \(desktops().count): \(before) → \(activeSpace())")
  }
}

// MARK: - Bringing a window forward

/// As the public functions allow it.
func focusPublicly(_ pid: pid_t, _ id: UInt32) {
  let element = listed(pid)[id]
  if let element, value(element, "AXMinimized") as? Bool == true {
    AXUIElementSetAttributeValue(element, "AXMinimized" as CFString, kCFBooleanFalse)
  }
  NSRunningApplication(processIdentifier: pid)?.activate(options: [])
  if let element { AXUIElementPerformAction(element, "AXRaise" as CFString) }
}
/// As AltTab does it.
func focusPrivately(_ pid: pid_t, _ id: UInt32) { focusPrivately(pid, id, asking: false) }
/// The same, but a window the app does not list is the one it says it uses once it is in front.
func focusAsking(_ pid: pid_t, _ id: UInt32) { focusPrivately(pid, id, asking: true) }
func focusPrivately(_ pid: pid_t, _ id: UInt32, asking: Bool) {
  let element = listed(pid)[id]
  if let element, value(element, "AXMinimized") as? Bool == true {
    AXUIElementSetAttributeValue(element, "AXMinimized" as CFString, kCFBooleanFalse)
  }
  var serial = [UInt32](repeating: 0, count: 2)
  _ = processFor?(pid, &serial)
  _ = setFront?(&serial, id, 0x200)
  var record = [UInt8](repeating: 0, count: 0x100)
  record[0x04] = 0xf8
  record[0x3a] = 0x10
  withUnsafeBytes(of: CGPoint(x: 300_000, y: 300_000)) {
    record.replaceSubrange(0x10..<0x20, with: $0)
    record.replaceSubrange(0x20..<0x30, with: $0)
  }
  withUnsafeBytes(of: id) { record.replaceSubrange(0x3c..<0x40, with: $0) }
  for kind: UInt8 in [1, 2] {
    record[0x08] = kind
    _ = postRecord?(&serial, &record)
  }
  var found = element
  if found == nil, asking {
    let since = now(), app = AXUIElementCreateApplication(pid)
    while found == nil, now() - since < 600 {
      if let used = value(app, "AXFocusedWindow"), window(used as! AXUIElement) == id { found = (used as! AXUIElement) } else { pause(5) }
    }
    print("  asked the app: \(found != nil) after \(text(now() - since)) ms")
  }
  if let element = found ?? (asking ? nil : searched(pid, id, within: 250)?.0) {
    AXUIElementPerformAction(element, "AXRaise" as CFString)
  }
}

/// Writes when macOS tells that another app or another window is used, on the main thread.
final class Watch {
  var kept: [AXObserver] = []
  static func write(_ line: String) {
    guard let log = fopen(args[1], "a") else { return }
    fputs("\(text(now())) Watch/\(line)\n", log)
    fclose(log)
  }
  init() {
    NSWorkspace.shared.notificationCenter.addObserver(
      forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
    ) { note in
      let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
      var name = "-"
      if let app, let focused = value(AXUIElementCreateApplication(app.processIdentifier), "AXFocusedWindow") {
        name = "\(window(focused as! AXUIElement))"
      }
      Watch.write("app \(app?.localizedName ?? "-"), its window \(name)")
    }
    for app in ["One", "Two"] {
      var observer: AXObserver?
      AXObserverCreate(process(app), { _, element, name, _ in
        Watch.write("\(name) \(window(element))")
      }, &observer)
      guard let observer else { continue }
      for name in ["AXFocusedWindowChanged", "AXMainWindowChanged"] {
        let status = AXObserverAddNotification(
          observer, AXUIElementCreateApplication(process(app)), name as CFString, nil)
        if status != .success { print("  \(app) \(name): \(status.rawValue)") }
      }
      CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer), .commonModes)
      kept.append(observer)
    }
  }
}

let source = CGEventSource(stateID: .hidSystemState)
func press(_ key: CGKeyCode, _ down: Bool, _ flags: CGEventFlags = []) {
  let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)
  event?.flags = flags
  event?.post(tap: .cghidEventTap)
}
func option(_ down: Bool) { press(58, down, down ? .maskAlternate : []) }
func tab(_ shift: Bool = false) {
  press(48, true, shift ? [.maskAlternate, .maskShift] : .maskAlternate)
  pause(8)
  press(48, false, shift ? [.maskAlternate, .maskShift] : .maskAlternate)
}
func frontApp() -> String {
  // Asked of macOS, as this process does not always run its main loop.
  let front = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
  let first = front.first { $0[kCGWindowLayer as String] as? Int == 0 }
  return "\(first?[kCGWindowOwnerName as String] ?? "nobody") \(first?[kCGWindowName as String] ?? "")"
}

let every = ["One/a", "One/b", "Two/c", "Two/d", "Two/e", "Two/f"]
func owner(_ name: String) -> pid_t { process(String(name.split(separator: "/")[0])) }

// MARK: - The steps

func setup() {
  print("  screen \(CGPreflightScreenCaptureAccess()), accessibility \(AXIsProcessTrusted())")
  print("  the desktop at first: \(activeSpace())")
  tell("One", "new a 80 300")
  tell("One", "new b 160 240")
  tell("Two", "new c 240 180")
  tell("Two", "new d 320 120")
  pause(1000)
  // What is no window to a person: one that is put away but kept, and the tab behind another.
  tell("One", "new g 120 200")
  tell("One", "new h 140 160")
  tell("One", "new i 140 160")
  pause(500)
  tell("One", "hide g")
  tell("One", "tab h i")
  tell("Two", "minimize d")
  print("  minimized: \(heard("Two/d minimized", since: 0, within: 5000) != nil)")
  addDesktop()
  goToDesktop(1)
  tell("Two", "new e 200 200")
  pause(800)
  goToDesktop(0)
  tell("Two", "new f 300 200")
  pause(500)
  tell("Two", "full f")
  print("  full screen: \(heard("Two/f full", since: 0, within: 8000) != nil)")
  pause(800)
  goToDesktop(0)
  for name in every { print("  \(name) is \(number(name)), on \(spaces(number(name)))") }
}

/// Each thing the steps rest on, once. What it tells is whether the probe works, not what macOS can do.
func rehearse() {
  var wrong: [String] = []
  func need(_ what: String, _ good: Bool) {
    print("  \(good ? "ok" : "FAILED"): \(what)")
    if !good { wrong.append(what) }
  }
  need("the screen may be read", CGPreflightScreenCaptureAccess())
  need("accessibility", AXIsProcessTrusted())
  for name in every { need("\(name) has a number", number(name) != 0) }
  let first = Set(spaces(number("One/a")))
  need("Two/e is on another desktop", !spaces(number("Two/e")).isEmpty && first.isDisjoint(with: spaces(number("Two/e"))))
  need("Two/f is on a desktop of its own", !spaces(number("Two/f")).isEmpty && first.isDisjoint(with: spaces(number("Two/f"))))
  need("the first desktop shows", first.contains(activeSpace()))
  need("One lists its windows with their numbers", listed(process("One"))[number("One/b")] != nil)
  let windows = shareableWindows()
  need("ScreenCaptureKit lists One/b", windows[number("One/b")] != nil)
  if let window = windows[number("One/b")] {
    let done = DispatchSemaphore(value: 0)
    var seen = "no answer"
    screenshot(window, width: 480) { picture, error in
      seen = picture.map { right($0, "b") } ?? "none, \(error.map { "\($0)" } ?? "no error")"
      done.signal()
    }
    _ = done.wait(timeout: .now() + 10)
    need("a picture of One/b: \(seen)", seen.hasSuffix("right"))
  }
  let since = now()
  focusPublicly(owner("One/b"), number("One/b"))
  need("One/b has the keyboard", heard("One/b key", since: since, within: 3000) != nil)
  pause(500)
  let typing = now()
  press(6, true)
  pause(10)
  press(6, false)
  need("a key arrives in One/b", heard("One/b typed", since: typing, within: 2000) != nil)
  if !wrong.isEmpty { exit(3) }
}

func desktopsOf(_ id: UInt32) -> [UInt64] { spaces(id) }

func list() {
  let all = CGWindowListCopyWindowInfo([.optionAll, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
  var began = now()
  let done = DispatchSemaphore(value: 0)
  var shareable: [UInt32: SCWindow] = [:]
  SCShareableContent.getExcludingDesktopWindows(false, onScreenWindowsOnly: false) { content, error in
    for one in content?.windows ?? [] { shareable[one.windowID] = one }
    if let error { print("  \(error)") }
    done.signal()
  }
  _ = done.wait(timeout: .now() + 10)
  print("  ScreenCaptureKit lists \(shareable.count) in \(text(now() - began)) ms, the window list \(all.count)")
  for name in every {
    let id = number(name), pid = owner(name)
    let info = all.first { $0[kCGWindowNumber as String] as? UInt32 == id }
    let place = all.firstIndex { $0[kCGWindowNumber as String] as? UInt32 == id } ?? -1
    let window = shareable[id]
    let inApp = listed(pid)[id] != nil
    began = now()
    let found = searched(pid, id)
    print(
      "  \(name): in the window list \(info != nil), place \(place), on screen \(info?[kCGWindowIsOnscreen as String] ?? "-"),",
      "title \(info?[kCGWindowName as String] ?? "-");",
      "ScreenCaptureKit \(window != nil), on screen \(window?.isOnScreen ?? false), title \(window?.title ?? "-");",
      "the app lists it \(inApp), found by number \(found.map { "\($0.1)" } ?? "no") in \(text(now() - began)) ms")
  }
  for app in ["One", "Two"] {
    print("  \(app) lists \(listed(process(app)).values.map { value($0, "AXTitle") as? String ?? "-" }.sorted())")
  }
  let spaces = desktops()
  print("  the desktops: \(spaces)")
  let ids = spaces.map(\.id)
  let shown = Set(windows(on: ids, 0x2)), whole = Set(windows(on: ids, 0x7))
  let numbers = every.map(number) + ["g", "h", "i"].map { number("One/\($0)") }
  let told = facts(numbers)
  for (name, id) in zip(every + ["One/g, put away", "One/h, a tab", "One/i, a tab"], numbers) {
    print(
      "  \(name): on \(desktopsOf(id)), in the list of the desktops \(shown.contains(id)), with those away \(whole.contains(id));",
      told[id] ?? "nothing known")
  }
  // What else of the targets is there, that is not a window to a person.
  for one in all where ["One", "Two"].contains(one[kCGWindowOwnerName as String] as? String ?? "") {
    let id = one[kCGWindowNumber as String] as? UInt32 ?? 0
    guard !every.contains(where: { number($0) == id }) else { continue }
    print("  also \(id): layer \(one[kCGWindowLayer as String] ?? "-"), alpha \(one[kCGWindowAlpha as String] ?? "-"), title \(one[kCGWindowName as String] ?? "-"), \(one[kCGWindowBounds as String] ?? "-")")
  }
}

/// The color in the middle.
func middle(_ image: CGImage) -> (Int, Int, Int) {
  var pixels = [UInt8](repeating: 0, count: 20 * 20 * 4)
  let context = CGContext(
    data: &pixels, width: 20, height: 20, bitsPerComponent: 8, bytesPerRow: 80,
    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
  context?.draw(image, in: CGRect(x: 0, y: 0, width: 20, height: 20))
  let at = (8 * 20 + 10) * 4
  return (Int(pixels[at]), Int(pixels[at + 1]), Int(pixels[at + 2]))
}
func right(_ image: CGImage, _ key: String) -> String {
  let seen = middle(image), wanted = colors[key] ?? (0.5, 0.5, 0.2)
  let far = max(
    abs(seen.0 - Int(wanted.0 * 255)), abs(seen.1 - Int(wanted.1 * 255)), abs(seen.2 - Int(wanted.2 * 255)))
  return "\(image.width)×\(image.height) \(far < 70 ? "right" : "WRONG \(seen)")"
}
func shareableWindows() -> [UInt32: SCWindow] {
  let done = DispatchSemaphore(value: 0)
  var found: [UInt32: SCWindow] = [:]
  SCShareableContent.getExcludingDesktopWindows(true, onScreenWindowsOnly: false) { content, _ in
    for one in content?.windows ?? [] { found[one.windowID] = one }
    done.signal()
  }
  _ = done.wait(timeout: .now() + 10)
  return found
}
func screenshot(_ window: SCWindow, width: Int, _ then: @escaping (CGImage?, Error?) -> Void) {
  let height = Int(Double(width) * window.frame.height / max(window.frame.width, 1))
  if #available(macOS 26.0, *) {
    let settings = SCScreenshotConfiguration()
    settings.width = width
    settings.height = height
    settings.showsCursor = false
    settings.dynamicRange = .sdr
    SCScreenshotManager.captureScreenshot(
      contentFilter: SCContentFilter(desktopIndependentWindow: window), configuration: settings
    ) { then($0?.sdrImage, $1) }
  }
}
func sample(_ window: SCWindow, width: Int, _ then: @escaping (CGImage?, Error?) -> Void) {
  let settings = SCStreamConfiguration()
  settings.width = width
  settings.height = Int(Double(width) * window.frame.height / max(window.frame.width, 1))
  settings.showsCursor = false
  SCScreenshotManager.captureSampleBuffer(
    contentFilter: SCContentFilter(desktopIndependentWindow: window), configuration: settings
  ) { buffer, error in
    var image: CGImage?
    if let pixels = buffer.flatMap(CMSampleBufferGetImageBuffer) {
      let whole = CIImage(cvPixelBuffer: pixels)
      image = CIContext().createCGImage(whole, from: whole.extent)
    }
    then(image, error)
  }
}

func image(_ window: SCWindow, width: Int, _ then: @escaping (CGImage?, Error?) -> Void) {
  let settings = SCStreamConfiguration()
  settings.width = width
  settings.height = Int(Double(width) * window.frame.height / max(window.frame.width, 1))
  settings.showsCursor = false
  SCScreenshotManager.captureImage(
    contentFilter: SCContentFilter(desktopIndependentWindow: window), configuration: settings, completionHandler: then)
}

func capture() {
  let windows = shareableWindows()
  for name in every {
    let id = number(name), key = String(name.suffix(1))
    for (way, take) in [("captureScreenshot", screenshot), ("captureImage", image), ("captureSampleBuffer", sample)] {
      guard let window = windows[id] else {
        print("  \(name) \(way): not listed")
        continue
      }
      let done = DispatchSemaphore(value: 0), began = now()
      take(window, 480) { picture, error in
        let took = text(now() - began)
        print("  \(name) \(way): \(picture.map { right($0, key) } ?? "none, \(error.map { "\(($0 as NSError).code)" } ?? "no error")"), \(took) ms")
        done.signal()
      }
      if done.wait(timeout: .now() + 5) == .timedOut { print("  \(name) \(way): no answer in 5 s") }
    }
    var ids = [id]
    let began = now()
    // Ignoring the shape and the part that is off the screen, at the plain size.
    let images = hardwareCapture?(connection, &ids, 1, 1 << 11 | 1 << 9)?.takeRetainedValue() as? [CGImage]
    print("  \(name) CGSHWCaptureWindowList: \(images?.first.map { right($0, key) } ?? "none"), \(text(now() - began)) ms")
  }
}

func focus() {
  func start() -> Bool {
    let since = now()
    focusPrivately(owner("One/a"), number("One/a"))
    let there = heard("One/a key", since: since, within: 2500) != nil
    while !spaces(number("One/a")).contains(activeSpace()), now() - since < 4000 { pause(20) }
    pause(700)
    return there || frontApp() == "One One a"
  }
  for name in ["One/b", "Two/c", "Two/d", "Two/e", "Two/f"] {
    for (way, bring) in [("public", focusPublicly), ("asking", focusAsking), ("as AltTab", { focusPrivately($0, $1) })] {
      if name == "Two/d" {
        tell("Two", "minimize d")
        pause(1200)
      }
      let ready = start()
      let from = activeSpace(), since = now()
      bring(owner(name), number(name))
      let called = now()
      let key = heard("\(name) key", since: since, within: 2000)
      let asked = value(AXUIElementCreateApplication(owner(name)), "AXFocusedWindow").map { window($0 as! AXUIElement) }
      let away = !spaces(number(name)).contains(from)
      while away, activeSpace() == from, now() - since < 4000 { pause(5) }
      let moved = now() - since
      pause(away ? 300 : 900)
      let typing = now()
      press(6, true)
      pause(10)
      press(6, false)
      pause(400)
      let landed = lines().filter { $0.at >= typing - 1 && $0.what.contains(" typed ") }.map(\.what)
      print(
        "  \(name) \(way):", ready ? "" : "(did not start from One/a)",
        "key after \(key.map { text($0 - since) } ?? "never") ms, the call took \(text(called - since)) ms,",
        "typed into \(landed), on top \(frontApp()), desktop \(from) → \(activeSpace())\(away ? " after \(text(moved)) ms" : ""),",
        "the app says its window is \(asked == number(name) ? "that one" : "\(asked ?? 0)")")
    }
  }
  // Whether another window of the app is in front once the user goes back, where One/a was.
  if start() {
    focusPrivately(owner("Two/e"), number("Two/e"))
    pause(1500)
    print("  gone to Two/e, on top \(frontApp())")
    goToDesktop(0)
    print("  gone back, on top \(frontApp())")
  }
  // One that is put away on another desktop.
  tell("Two", "minimize e")
  pause(1200)
  if start() {
    let since = now()
    print("  Two/e put away on another desktop, the app lists it \(listed(owner("Two/e"))[number("Two/e")] != nil)")
    focusPrivately(owner("Two/e"), number("Two/e"))
    let key = heard("Two/e key", since: since, within: 2500)
    pause(700)
    print("  key after \(key.map { text($0 - since) } ?? "never") ms, on top \(frontApp()), desktop \(activeSpace())")
  }
  _ = start()
}

// MARK: - The keys

final class Panel: NSPanel { override var canBecomeKey: Bool { true } }

final class Keys: NSObject, NSApplicationDelegate {
  static var shared: Keys!
  var panel: Panel!, monitor: Any?, timer: Timer?, tap: CFMachPort?
  /// When each way told that Option was let go, and what came of the keys.
  var told: [String: Double] = [:], presses: [Double] = [], shown: Double?, inPanel: [String] = []
  var showsPanel = true

  func applicationDidFinishLaunching(_: Notification) {
    Keys.shared = self
    panel = Panel(
      contentRect: NSRect(x: 300, y: 300, width: 500, height: 200),
      styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    panel.level = .popUpMenu
    panel.hidesOnDeactivate = false
    monitor = NSEvent.addLocalMonitorForEvents(matching: [.flagsChanged, .keyDown]) { event in
      if event.type == .flagsChanged {
        if !event.modifierFlags.contains(.option) { self.tell("panel") }
      } else {
        self.inPanel.append("\(event.keyCode)\(event.modifierFlags.contains(.shift) ? " with shift" : "")")
      }
      return nil
    }
    hotkeys()
    listen()
    Thread.detachNewThread {
      pause(500)
      self.script()
      exit(0)
    }
  }
  func tell(_ way: String) { if told[way] == nil { told[way] = now() } }

  func hotkeys() {
    var types = [
      EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed)),
      EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyReleased)),
    ]
    InstallEventHandler(
      GetApplicationEventTarget(),
      { _, event, _ in
        if GetEventKind(event) == UInt32(kEventHotKeyPressed) { Keys.shared.pressed(GetEventTime(event)) }
        return noErr
      }, 2, &types, nil, nil)
    var kept: EventHotKeyRef?
    let status = RegisterEventHotKey(
      48, UInt32(optionKey), EventHotKeyID(signature: 0x7072_6f62, id: 1), GetApplicationEventTarget(), 0, &kept)
    print("  ⌥Tab registered: \(status)")
  }
  /// Only listens, for the modifiers alone.
  func listen() {
    tap = CGEvent.tapCreate(
      tap: .cgSessionEventTap, place: .headInsertEventTap, options: .listenOnly,
      eventsOfInterest: 1 << CGEventType.flagsChanged.rawValue,
      callback: { _, _, event, _ in
        if !event.flags.contains(.maskAlternate) {
          Keys.shared.tell("tap")
          Keys.shared.letGoTimes.append(Double(event.timestamp) / 1e9)
        }
        return Unmanaged.passUnretained(event)
      }, userInfo: nil)
    guard let tap else { return print("  no tap") }
    CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil, tap, 0), .commonModes)
  }
  /// Hears every key, on a thread of its own: what it is, and when macOS says it was.
  let lock = NSLock()
  var heardKeys: [(what: String, at: Double)] = []
  var ear: CFMachPort?, earLoop: CFRunLoop?, earTook = 0.0
  func openEar() {
    let ready = DispatchSemaphore(value: 0), began = now()
    Thread.detachNewThread {
      self.ear = CGEvent.tapCreate(
        tap: .cgSessionEventTap, place: .headInsertEventTap, options: .listenOnly,
        eventsOfInterest: 1 << CGEventType.flagsChanged.rawValue | 1 << CGEventType.keyDown.rawValue,
        callback: { _, type, event, _ in
          let key = event.getIntegerValueField(.keyboardEventKeycode)
          let held = event.flags.contains(.maskAlternate) ? "⌥" : "", shift = event.flags.contains(.maskShift) ? "⇧" : ""
          Keys.shared.lock.lock()
          Keys.shared.heardKeys.append((type == .keyDown ? "\(shift)\(held)key \(key)" : "mods \(shift)\(held)", Double(event.timestamp) / 1e6))
          Keys.shared.lock.unlock()
          return Unmanaged.passUnretained(event)
        }, userInfo: nil)
      self.earLoop = CFRunLoopGetCurrent()
      if let ear = self.ear { CFRunLoopAddSource(CFRunLoopGetCurrent(), CFMachPortCreateRunLoopSource(nil, ear, 0), .commonModes) }
      self.earTook = now() - began
      ready.signal()
      CFRunLoopRun()
    }
    _ = ready.wait(timeout: .now() + 2)
  }
  func closeEar() {
    if let ear { CFMachPortInvalidate(ear) }
    if let earLoop { CFRunLoopStop(earLoop) }
    ear = nil
  }
  func whatEarHeard() -> String {
    lock.lock()
    defer { heardKeys = []; lock.unlock() }
    let start = heardKeys.first?.at ?? 0
    return heardKeys.map { "\($0.what) @\(text($0.at - start))" }.joined(separator: ", ")
  }
  var opensLate = false

  func look() {
    if !CGEventSource.flagsState(.combinedSessionState).contains(.maskAlternate) { tell("state") }
    if !NSEvent.modifierFlags.contains(.option) { tell("NSEvent") }
  }
  /// When macOS says each press and each letting go of Option was, in seconds since the start of the Mac.
  var pressTimes: [Double] = [], letGoTimes: [Double] = []

  func pressed(_ time: Double) {
    pressTimes.append(time)
    presses.append(now())
    look()
    guard presses.count == 1 else { return }
    if opensLate { openEar() }
    timer = Timer.scheduledTimer(withTimeInterval: 0.005, repeats: true) { _ in self.look() }
    if showsPanel {
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
        guard self.told["state"] == nil else { return }
        self.panel.makeKeyAndOrderFront(nil)
        self.shown = now()
      }
    }
  }
  func clear() {
    DispatchQueue.main.sync {
      timer?.invalidate()
      panel.orderOut(nil)
      told = [:]
      presses = []
      shown = nil
      inPanel = []
    }
    pause(150)
  }

  /// ⌥Tab once, held long enough for the list.
  func rehearse() -> Bool {
    clear()
    option(true)
    pause(12)
    tab()
    pause(400)
    option(false)
    pause(500)
    return DispatchQueue.main.sync {
      print("  the hotkey came \(presses.count) times, the list showed \(shown != nil), told by \(told.keys.sorted())")
      return presses.count == 1 && shown != nil && told["tap"] != nil && told["panel"] != nil
    }
  }

  func script() {
    guard rehearse() else {
      print("  FAILED: the hotkey, the list or the tap")
      exit(3)
    }
    if args.last == "once" { return }
    for hold in [0.0, 15, 40, 70, 90, 110, 200, 400] {
      for _ in 1...4 {
        clear()
        option(true)
        pause(12)
        press(48, true, .maskAlternate)
        let began = now()
        pause(hold)
        option(false)
        let let_go = now()
        pause(5)
        press(48, false)
        pause(500)
        DispatchQueue.main.sync {
          let ways = ["state", "NSEvent", "tap", "panel"].map { way in
            "\(way) \(told[way].map { text($0 - let_go) } ?? "-")"
          }
          print(
            "  held \(text(let_go - began)) ms: hotkey after \(presses.first.map { text($0 - began) } ?? "-"),",
            "list after \(shown.map { text($0 - began) } ?? "never"), told after letting go: \(ways.joined(separator: ", "))")
        }
      }
    }
    // Everything below is heard by the second tap as well.
    openEar()
    print("  a tap on a thread of its own took \(text(earTook)) ms")
    _ = whatEarHeard()
    // With the main thread busy, whether the times tell what came first: Tab twice under one hold, then once more.
    clear()
    DispatchQueue.main.sync { self.pressTimes = []; self.letGoTimes = [] }
    DispatchQueue.main.async { pause(600) }
    pause(50)
    for tabs in [2, 1] {
      option(true)
      pause(12)
      for _ in 0..<tabs { tab(false); pause(30) }
      option(false)
      pause(60)
    }
    pause(900)
    DispatchQueue.main.sync {
      let start = min(pressTimes.min() ?? 0, letGoTimes.min() ?? 0)
      let ms = { (times: [Double]) in times.map { text(($0 - start) * 1000) } }
      print("  busy: pressed at \(ms(self.pressTimes)), let go at \(ms(self.letGoTimes)) ms")
      print("  the tap heard: \(whatEarHeard())")
    }
    // Tab again and again, before the list shows and while it shows.
    for (what, gap) in [("fast", 30.0), ("slow", 200)] {
      clear()
      option(true)
      pause(12)
      for shift in [false, false, false, true] {
        if shift { press(56, true, [.maskAlternate, .maskShift]) }
        tab(shift)
        if shift { press(56, false, .maskAlternate) }
        pause(gap)
      }
      option(false)
      pause(400)
      DispatchQueue.main.sync {
        print("  Tab 3 times and ⇧Tab, \(what): the hotkey came \(presses.count) times, the panel got \(inPanel), front \(frontApp())")
        print("  the tap heard: \(whatEarHeard())")
      }
    }
    // The tap opened by the first press alone, and how much of the rest it hears.
    closeEar()
    opensLate = true
    for gap in [5.0, 20, 60] {
      clear()
      _ = whatEarHeard()
      option(true)
      pause(12)
      for _ in 1...3 { tab(); pause(gap) }
      option(false)
      pause(500)
      DispatchQueue.main.sync {
        print("  opened by the first press, \(text(gap)) ms between: took \(text(earTook)) ms, the hotkey came \(presses.count) times, the tap heard: \(whatEarHeard())")
        closeEar()
      }
    }
    opensLate = false
    openEar()
    // While another app has a password typed.
    focusPrivately(owner("Two/c"), number("Two/c"))
    pause(700)
    global("Two", "secure on")
    pause(500)
    clear()
    _ = whatEarHeard()
    option(true)
    pause(12)
    tab()
    pause(250)
    tab()
    press(124, true, .maskAlternate)
    press(124, false, .maskAlternate)
    pause(60)
    option(false)
    pause(400)
    DispatchQueue.main.sync {
      print("  while a password is typed (\(IsSecureEventInputEnabled())): the hotkey came \(presses.count) times, the list showed \(shown != nil), the panel got \(inPanel), told by \(told.keys.sorted()), the tap heard: \(whatEarHeard())")
    }
    global("Two", "secure off")
    pause(300)
    closeEar()
    // All of it: ⌥Tab, the list, let go, and another app has the keyboard.
    for name in ["Two/c", "Two/e", "One/a"] {
      clear()
      option(true)
      pause(12)
      tab()
      pause(250)
      option(false)
      let let_go = now()
      while DispatchQueue.main.sync(execute: { told["panel"] == nil && told["state"] == nil }), now() - let_go < 500 { pause(2) }
      DispatchQueue.main.sync { panel.orderOut(nil) }
      focusPrivately(owner(name), number(name))
      let key = heard("\(name) key", since: let_go, within: 2500)
      pause(900)
      let typing = now()
      press(7, true)
      pause(10)
      press(7, false)
      pause(400)
      let landed = lines().filter { $0.at >= typing - 1 && $0.what.contains(" typed ") }.map(\.what)
      print("  the whole way to \(name): key \(key.map { text($0 - let_go) } ?? "never") ms after letting go, typed into \(landed)")
    }
  }
}

// MARK: - Many windows

func many() {
  for index in 0..<20 { tell("Two", "new w\(index) \(60 + index * 12) \(80 + index * 10)") }
  pause(2500)
  let ids = (0..<20).map { number("Two/w\($0)") }
  for round in 1...2 {
    for at_once in [1, 2, 4, 8] {
      let began = now()
      let windows = shareableWindows()
      let listed = now()
      let wanted = ids.compactMap { windows[$0] }
      let slots = DispatchSemaphore(value: at_once), group = DispatchGroup(), lock = NSLock()
      var good = 0, first = 0.0
      for window in wanted {
        guard slots.wait(timeout: .now() + 5) == .success else { break }
        group.enter()
        screenshot(window, width: 480) { image, _ in
          lock.lock()
          if let image, right(image, "w").hasSuffix("right") { good += 1 }
          if first == 0 { first = now() }
          lock.unlock()
          slots.signal()
          group.leave()
        }
      }
      _ = group.wait(timeout: .now() + 10)
      print("  round \(round), \(at_once) at once: list \(text(listed - began)) ms, first picture \(text(first - listed)) ms, all \(wanted.count) \(text(now() - listed)) ms, right \(good)")
    }
  }
}

/// An app hidden with ⌘H, whose windows are off the screen too.
func hidden() {
  for name in ["Two/e", "Two/f"] {
    let began = now()
    let found = searched(owner(name), number(name), within: 5000)
    print("  \(name) found by number \(found.map { "\($0.1)" } ?? "no") in \(text(now() - began)) ms, now that it was in front once")
  }
  tell("Two", "hide-app now")
  pause(800)
  let names = ["Two/c", "Two/d", "Two/e", "Two/f"]
  let told = facts(names.map(number))
  let all = CGWindowListCopyWindowInfo([.optionAll, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
  for name in names {
    let info = all.first { $0[kCGWindowNumber as String] as? UInt32 == number(name) }
    print(
      "  \(name): on \(spaces(number(name))), on screen \(info?[kCGWindowIsOnscreen as String] ?? "-"), the app lists it \(listed(owner(name))[number(name)] != nil);",
      told[number(name)] ?? "nothing known")
  }
  if let window = shareableWindows()[number("Two/c")] {
    let done = DispatchSemaphore(value: 0)
    screenshot(window, width: 480) { picture, error in
      print("  Two/c hidden: \(picture.map { right($0, "c") } ?? "none, \(error.map { "\(($0 as NSError).code)" } ?? "no error")")")
      done.signal()
    }
    _ = done.wait(timeout: .now() + 5)
  }
  let since = now()
  focusPrivately(owner("Two/c"), number("Two/c"))
  print("  Two/c key after \(heard("Two/c key", since: since, within: 2000).map { text($0 - since) } ?? "never") ms, on top \(frontApp())")
}

// MARK: - An app that is allowed by itself

func own() {
  print("  screen \(CGPreflightScreenCaptureAccess()), accessibility \(AXIsProcessTrusted())")
  let all = CGWindowListCopyWindowInfo([.optionAll, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
  let others = all.filter { ["One", "Two"].contains($0[kCGWindowOwnerName as String] as? String ?? "") }
  print("  titles of others: \(others.filter { $0[kCGWindowName as String] != nil }.count) of \(others.count)")
  let began = now()
  let windows = shareableWindows()
  print("  ScreenCaptureKit lists \(windows.count) in \(text(now() - began)) ms")
  guard let one = windows.values.first(where: { $0.title == "One a" }) else { return print("  no One a") }
  let done = DispatchSemaphore(value: 0)
  screenshot(one, width: 480) { image, error in
    print("  a picture: \(image.map { right($0, "a") } ?? "none, \(String(describing: error))"), \(text(now() - began)) ms")
    done.signal()
  }
  if done.wait(timeout: .now() + 20) == .timedOut { print("  no picture in 20 s") }
}

func run(_ delegate: NSApplicationDelegate, _ policy: NSApplication.ActivationPolicy) {
  let app = NSApplication.shared
  app.setActivationPolicy(policy)
  app.delegate = delegate
  withExtendedLifetime(delegate) { app.run() }
}

switch args.first {
case "target": run(Target(args[1], args[2]), .regular)
case "keys": run(Keys(), .accessory)
case let step?:
  // Off the main thread, so that what macOS answers on it gets through.
  Thread.detachNewThread {
    switch step {
    case "setup": setup()
    case "rehearse": rehearse()
    case "list": list()
    case "capture": capture()
    case "focus": focus()
    case "many": many()
    case "hidden": hidden()
    case "own": own()
    default: print("no step \(step)")
    }
    exit(0)
  }
  let watch = step == "focus" ? Watch() : nil
  NSApplication.shared.setActivationPolicy(.accessory)
  withExtendedLifetime(watch) { NSApplication.shared.run() }
default: print("no step")
}
