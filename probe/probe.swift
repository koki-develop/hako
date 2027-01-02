import AppKit
import ApplicationServices
import Carbon.HIToolbox

setbuf(stdout, nil)
let arguments = CommandLine.arguments
let what = arguments[1]

// MARK: small things

nonisolated(unsafe) var takesEvents = false
func now() -> Double { Date().timeIntervalSince1970 * 1000 }
/// Lets what macOS tells this process in, which a plain sleep does not.
func rest(_ ms: Double) {
  let end = now() + ms
  repeat {
    // The hotkeys come as events of the app, which a run loop alone does not take in.
    if takesEvents {
      let until = Date(timeIntervalSinceNow: 0.002)
      while let event = NSApp.nextEvent(
        matching: .any, until: until, inMode: .default, dequeue: true)
      { NSApp.sendEvent(event) }
    } else {
      CFRunLoopRunInMode(.defaultMode, 0.002, false)
    }
    usleep(1000)
  } while now() < end
}
func f(_ x: Double) -> String { String(format: "%.0f", x) }
func middle(_ xs: [Double], _ q: Double = 0.5) -> Double {
  let s = xs.sorted()
  return s.isEmpty ? .nan : s[min(s.count - 1, Int(Double(s.count) * q))]
}
/// How long it took until `done`, or nothing when it never was.
func wait(_ ms: Double, _ done: () -> Bool) -> Double? {
  let start = now()
  while now() - start < ms {
    if done() { return now() - start }
    rest(2)
  }
  return nil
}
func say(_ x: Double?) -> String { x.map { "\(f($0)) ms" } ?? "never" }
func key(_ code: Int, _ flags: CGEventFlags, _ tap: CGEventTapLocation = .cghidEventTap) {
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(code), keyDown: down)!
    event.flags = flags
    event.post(tap: tap)
  }
}

// MARK: accessibility

func code(_ e: AXError) -> String {
  switch e {
  case .success: "ok"
  case .noValue: "noValue"
  case .attributeUnsupported: "unsupported"
  case .cannotComplete: "cannotComplete"
  case .apiDisabled: "apiDisabled"
  case .invalidUIElement: "invalidElement"
  case .notImplemented: "notImplemented"
  case .failure: "failure"
  default: "\(e.rawValue)"
  }
}
func read(_ e: AXUIElement, _ a: String) -> (CFTypeRef?, String) {
  var v: CFTypeRef?
  let error = AXUIElementCopyAttributeValue(e, a as CFString, &v)
  return (v, code(error))
}
func get(_ e: AXUIElement, _ a: String) -> CFTypeRef? { read(e, a).0 }
func bounds(_ e: AXUIElement) -> [String: CGRect] {
  var all: [String: CGRect] = [:]
  for (range, of) in [
    ("AXSelectedTextRange", "AXBoundsForRange"),
    ("AXSelectedTextMarkerRange", "AXBoundsForTextMarkerRange"),
  ] {
    guard let r = get(e, range) else { continue }
    var v: CFTypeRef?
    guard AXUIElementCopyParameterizedAttributeValue(e, of as CFString, r, &v) == .success, let v,
      CFGetTypeID(v) == AXValueGetTypeID()
    else { continue }
    var rect = CGRect.zero
    AXValueGetValue(v as! AXValue, .cgRect, &rect)
    all[range] = rect
  }
  return all
}
func asElement(_ v: CFTypeRef?) -> AXUIElement? {
  guard let v, CFGetTypeID(v) == AXUIElementGetTypeID() else { return nil }
  return (v as! AXUIElement)
}
func settable(_ e: AXUIElement, _ a: String) -> String {
  var yes: DarwinBoolean = false
  let error = AXUIElementIsAttributeSettable(e, a as CFString, &yes)
  return error == .success ? "\(yes)" : code(error)
}
func children(_ e: AXUIElement) -> [AXUIElement] { get(e, "AXChildren") as? [AXUIElement] ?? [] }
func all(_ e: AXUIElement, _ depth: Int, _ found: inout [AXUIElement]) {
  found.append(e)
  if depth > 0, found.count < 6000 { for c in children(e) { all(c, depth - 1, &found) } }
}

struct App {
  let pid: pid_t
  let element: AXUIElement
  init(_ pid: pid_t) {
    self.pid = pid
    element = AXUIElementCreateApplication(pid)
    AXUIElementSetMessagingTimeout(element, 1)
  }
  var focused: AXUIElement? { asElement(get(element, "AXFocusedUIElement")) }

  /// What the part that has the keyboard answers.
  func tell(_ when: String) {
    let start = now()
    let (v, error) = read(element, "AXFocusedUIElement")
    guard let e = asElement(v) else {
      print("  [\(when)] focused element: \(error) (\(f(now() - start)) ms)")
      return
    }
    let (text, textError) = read(e, "AXSelectedText")
    let (range, rangeError) = read(e, "AXSelectedTextRange")
    let (_, markerError) = read(e, "AXSelectedTextMarkerRange")
    var r = CFRange()
    if let range { AXValueGetValue(range as! AXValue, .cfRange, &r) }
    let took = now() - start
    let role = get(e, "AXRole") as? String ?? "?"
    let sub = get(e, "AXSubrole") as? String ?? "-"
    let places = bounds(e).map {
      "\($0.key == "AXSelectedTextRange" ? "range" : "marker") \($0.value)"
    }
    print(
      "  [\(when)] \(role)/\(sub): AXSelectedText \(textError) \((text as? String).map { "\"\($0.prefix(40))\" \($0.count)" } ?? ""), range \(rangeError) \(r.location)+\(r.length), marker \(markerError), places \(places), value \(read(e, "AXValue").1) settable \(settable(e, "AXValue")), selected text settable \(settable(e, "AXSelectedText")), editable \(String(describing: get(e, "AXEditable") ?? "-" as CFString)) (\(f(took)) ms)"
    )
  }

  /// The item of the menu bar for ⌘ and the letter.
  func item(_ letter: String) -> AXUIElement? {
    guard let bar = asElement(get(element, "AXMenuBar")) else { return nil }
    for menu in children(bar) {
      for list in children(menu) {
        for item in children(list)
        where get(item, "AXMenuItemCmdChar") as? String == letter
          && get(item, "AXMenuItemCmdModifiers") as? Int == 0
        {
          return item
        }
      }
    }
    return nil
  }

  /// How long a copy takes to arrive, by the menu and by the key.
  func copy(_ when: String) {
    let board = NSPasteboard.general
    for way in ["menu", "key"] {
      var times: [Double?] = []
      var types: [String] = []
      var enabled = "-"
      var found = 0.0
      for _ in 0..<5 {
        board.clearContents()
        board.setString("before", forType: .string)
        rest(60)
        let count = board.changeCount
        if way == "menu" {
          let start = now()
          let item = self.item("C")
          found = now() - start
          guard let item else {
            print("  [\(when)] no menu item for copying")
            break
          }
          enabled = String(describing: get(item, "AXEnabled") ?? "?" as CFString)
          AXUIElementPerformAction(item, "AXPress" as CFString)
        } else {
          key(kVK_ANSI_C, .maskCommand)
        }
        times.append(wait(1500) { board.changeCount != count })
        rest(30)
        types = (board.types ?? []).map(\.rawValue)
      }
      let arrived = times.compactMap { $0 }
      print(
        "  [\(when)] copy by \(way): \(arrived.count) of \(times.count) came, median \(f(middle(arrived))) ms, longest \(f(arrived.max() ?? .nan)) ms\(way == "menu" ? ", enabled \(enabled), item found in \(f(found)) ms" : "")"
      )
      if !arrived.isEmpty {
        let text = board.string(forType: .string).map { "\"\($0.prefix(50))\"" } ?? "no text"
        print("    \(text) types \(types)")
        if let custom = board.data(
          forType: NSPasteboard.PasteboardType("org.chromium.web-custom-data"))
        {
          let plain = (String(data: custom, encoding: .utf16LittleEndian) ?? "").unicodeScalars.filter {
            $0.value > 31 && $0.value < 127
          }
          print("    custom data: \(String(String.UnicodeScalarView(plain)).prefix(400))")
        }
      }
    }
  }

  func front() {
    NSRunningApplication(processIdentifier: pid)?.activate(options: [.activateIgnoringOtherApps])
    let took = wait(5000) { NSWorkspace.shared.frontmostApplication?.processIdentifier == pid }
    if took == nil {
      print(
        "  not in front: \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "nobody") is")
    }
    rest(300)
  }
}

// MARK: asking the page

let sayPath = ProcessInfo.processInfo.environment["PROBE_SAY"] ?? "/dev/null"
let logPath = ProcessInfo.processInfo.environment["PROBE_LOG"] ?? "/dev/null"
var saidSoFar = 0
func log() -> [String] {
  ((try? String(contentsOfFile: logPath, encoding: .utf8)) ?? "").split(separator: "\n").map(
    String.init)
}
func ask(_ what: String) {
  saidSoFar += 1
  let said = "\(what) \(ProcessInfo.processInfo.processIdentifier).\(saidSoFar)"
  try? said.write(toFile: sayPath, atomically: true, encoding: .utf8)
  let took = wait(4000) { log().contains { $0.contains(said) } }
  if took == nil { print("  the page did not do: \(what)") }
  rest(150)
}

// MARK: the measurements

/// Registers ⌘J as Hako would.
final class Hotkey {
  nonisolated(unsafe) static var pressed: () -> Void = {}
  var ref: EventHotKeyRef?
  init() {
    var type = EventTypeSpec(
      eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
    InstallEventHandler(
      GetEventDispatcherTarget(),
      { _, _, _ in
        Hotkey.pressed()
        return noErr
      }, 1, &type, nil, nil)
    hold()
  }
  func hold() {
    let error = RegisterEventHotKey(
      UInt32(kVK_ANSI_J), UInt32(cmdKey), EventHotKeyID(signature: 1, id: 1),
      GetEventDispatcherTarget(), 0, &ref)
    if error != noErr { print("  could not register: \(error)") }
  }
  func letGo() {
    if let ref { UnregisterEventHotKey(ref) }
    ref = nil
  }
}
/// Presses a key as a person does: ⌘ down, J down, J up, ⌘ up.
func pressByHand(_ held: Double) {
  func post(_ code: Int, _ down: Bool, _ flags: CGEventFlags) {
    let source = CGEventSource(stateID: .hidSystemState)
    let event = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(code), keyDown: down)!
    event.flags = flags
    event.post(tap: .cghidEventTap)
  }
  post(kVK_Command, true, .maskCommand)
  rest(20)
  post(kVK_ANSI_J, true, .maskCommand)
  rest(held)
  post(kVK_ANSI_J, false, .maskCommand)
  rest(20)
  post(kVK_Command, false, [])
}

func passOn(_ pid: pid_t, _ name: String, _ arrived: () -> [Double]) {
  print("== passing ⌘J on to \(name)")
  NSApplication.shared.setActivationPolicy(.accessory)
  NSApp.finishLaunching()
  takesEvents = true
  let hotkey = Hotkey()
  let target = App(pid)
  for way in [
    "without", "to the process", "let go, session", "let go, annotated", "let go, hid",
    "let go, session, hold again at once",
  ] {
    target.front()
    var heard: [Double] = []
    var done: [Double] = []
    Hotkey.pressed = {
      heard.append(now())
      switch way {
      case "without": break
      case "to the process":
        for down in [true, false] {
          let event = CGEvent(
            keyboardEventSource: nil, virtualKey: CGKeyCode(kVK_ANSI_J), keyDown: down)!
          event.flags = .maskCommand
          event.postToPid(pid)
        }
      default:
        // Once only, or it would go round when it comes back.
        guard heard.count <= done.count + 1 else { return }
        hotkey.letGo()
        key(
          kVK_ANSI_J, .maskCommand,
          way.contains("hid")
            ? .cghidEventTap
            : way.contains("annotated") ? .cgAnnotatedSessionEventTap : .cgSessionEventTap)
        if way.contains("at once") { hotkey.hold() }
      }
      done.append(now())
    }
    let before = arrived().count
    var delays: [Double] = []
    var wrong = 0
    for round in 0..<10 {
      let had = arrived().count
      let heardBefore = heard.count
      pressByHand(round % 2 == 0 ? 40 : 250)
      rest(250)
      if hotkey.ref == nil { hotkey.hold() }
      let got = arrived()
      if got.count == had + 1, let pressed = heard.last { delays.append(got[had] - pressed) }
      if got.count != had + 1 || heard.count != heardBefore + 1 { wrong += 1 }
      rest(50)
    }
    print(
      "  \(way): heard \(heard.count) of 10, arrived \(arrived().count - before), rounds not 1:1 \(wrong), from the hotkey to the app: median \(f(middle(delays))) ms, longest \(f(delays.max() ?? .nan)) ms"
    )
  }
  hotkey.letGo()
  Hotkey.pressed = {}
}

func reading(_ app: App, page: Bool, web: Bool) {
  app.front()
  if page { ask("text") }
  app.tell("first, as it is")
  app.copy("first")
  app.tell("after copying")
  if web {
    let start = now()
    for name in ["AXManualAccessibility", "AXEnhancedUserInterface"] {
      let error = AXUIElementSetAttributeValue(app.element, name as CFString, kCFBooleanTrue)
      let took = wait(name == "AXManualAccessibility" ? 4000 : 8000) {
        guard let e = app.focused else { return false }
        return (get(e, "AXSelectedText") as? String)?.isEmpty == false
          || bounds(e).contains { $0.value.width > 1 }
      }
      print("  asked with \(name): \(code(error)), a selection after \(say(took))")
      if took != nil { break }
      if page {
        // Firefox may tell only of what is selected from then on.
        ask("other")
        ask("text")
        app.tell("selected again")
      }
    }
    print("  (\(f(now() - start)) ms in all)")
    app.tell("when it answers")
  }
}

func changes(_ app: App) {
  ask("area")
  rest(300)
  app.tell("in an input")
  nonisolated(unsafe) var notices: [(Double, String)] = []
  var observer: AXObserver?
  withUnsafeMutablePointer(to: &notices) { pointer in
    AXObserverCreate(
      app.pid,
      { _, _, name, into in
        into!.assumingMemoryBound(to: [(Double, String)].self).pointee.append(
          (now(), name as String))
      }, &observer)
    guard let observer else { return }
    for n in ["AXSelectedTextChanged", "AXValueChanged", "AXFocusedUIElementChanged"] {
      AXObserverAddNotification(observer, app.element, n as CFString, pointer)
    }
    CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer), .defaultMode)
    func selected() -> String? { app.focused.flatMap { get($0, "AXSelectedText") as? String } }
    func value() -> String? { app.focused.flatMap { get($0, "AXValue") as? String } }

    for (to, expected) in [("other", "Another"), ("area", "The second"), ("caret", "")] {
      pointer.pointee = []
      let start = now()
      try? "\(to) c\(start)".write(toFile: sayPath, atomically: true, encoding: .utf8)
      let took = wait(4000) {
        expected.isEmpty ? selected()?.isEmpty != false : selected()?.hasPrefix(expected) == true
      }
      let page = log().last { $0.contains("c\(start)") }.flatMap {
        ((try? JSONSerialization.jsonObject(with: Data($0.utf8))) as? [String: Any])?["at"]
          as? Double
      }
      rest(300)
      print(
        "  selection to \(to): read \(say(took.map { $0 + start - (page ?? start) })) after the page did it; notices \(pointer.pointee.map(\.1))"
      )
    }

    // Replacing, and taking it back.
    ask("area")
    let board = NSPasteboard.general
    for round in 1...3 {
      let old = value()
      board.clearContents()
      board.setString("ROUND \(round)", forType: .string)
      pointer.pointee = []
      key(kVK_ANSI_V, .maskCommand)
      let took = wait(6000) { value() != old }
      print("  pasted: the value changed after \(say(took)); notices \(pointer.pointee.map(\.1))")
      print("    \"\(value() ?? "nil")\" selected \"\(selected() ?? "nil")\"")
      let pasted = value()
      key(kVK_ANSI_Z, .maskCommand)
      let back = wait(6000) { value() != pasted }
      print(
        "  ⌘Z: changed after \(say(back)), as before \(value() == old), selected \"\(selected() ?? "nil")\""
      )
      rest(200)
      ask("area")
    }
  }
}

/// What is told of the place of the text while the wheel turns, to be played back in a
/// test: down, back, and on past the end of the page.
func trace(_ app: App) {
  ask("text")
  guard let first = app.focused.map(bounds), let way = first.first(where: { $0.value.width > 1 })
  else {
    print("  trace: no place")
    return
  }
  let home = CGPoint(x: way.value.midX, y: way.value.midY)
  CGWarpMouseCursorPosition(home)
  CGEvent(
    mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: home, mouseButton: .left)?
    .post(tap: .cghidEventTap)
  rest(300)
  for (name, steps) in [
    ("down and back", Array(repeating: -12, count: 40) + Array(repeating: 12, count: 40)),
    ("to the top and on", Array(repeating: 12, count: 30)),
    ("fast", Array(repeating: -60, count: 12) + Array(repeating: 60, count: 12)),
  ] {
    let start = now()
    var reads: [String] = []
    var last = Double.nan
    var wheel: [String] = []
    var sum = 0
    var step = 0
    var next = start
    while now() < start + Double(steps.count) * 16 + 900 {
      if step < steps.count, now() >= next {
        CGEvent(
          scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: Int32(steps[step]),
          wheel2: 0, wheel3: 0)?.post(tap: .cghidEventTap)
        sum += steps[step]
        wheel.append("\(f(now() - start)):\(sum)")
        step += 1
        next += 16
      }
      if let y = app.focused.flatMap({ bounds($0)[way.key] })?.minY, Double(y) != last {
        last = Double(y)
        reads.append("\(f(now() - start)):\(f(last))")
      }
      usleep(2000)
    }
    rest(300)
    let page = log().compactMap {
      ((try? JSONSerialization.jsonObject(with: Data($0.utf8))) as? [String: Any])?["scrolled"]
        as? [[Double]]
    }.flatMap { $0 }.filter { $0[0] >= start }.map { "\(f($0[0] - start)):\(f($0[1]))" }
    print("  TRACE \(name) by \(way.key)")
    print("    wheel \(wheel.joined(separator: " "))")
    print("    read \(reads.joined(separator: " "))")
    print("    page \(page.joined(separator: " "))")
  }
}

func frame(_ e: AXUIElement) -> String {
  var at = CGPoint.zero
  var size = CGSize.zero
  if let v = get(e, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &at) }
  if let v = get(e, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &size) }
  return "\(f(at.x)),\(f(at.y)) \(f(size.width))x\(f(size.height))"
}

/// What the part with the selection is in, and what it says while another tab shows.
func tabs(_ app: App, tabbed: Bool) {
  ask("text")
  guard let part = app.focused else {
    print("  tabs: no focused part")
    return
  }
  var chain: [String] = []
  var next: AXUIElement? = part
  while let e = next, chain.count < 40 {
    let role = get(e, "AXRole") as? String ?? "?"
    chain.append("\(role) \(frame(e))")
    next = asElement(get(e, "AXParent"))
  }
  print("  inside: \(chain.joined(separator: " < "))")
  /// Whether what is at the middle of the selection is in the part.
  func hit() -> String {
    guard let at = bounds(part).values.first(where: { $0.width > 1 }) else { return "no place" }
    let start = now()
    var found: AXUIElement?
    let error = AXUIElementCopyElementAtPosition(
      app.element, Float(at.midX), Float(at.midY), &found)
    var next = found
    var climbed = 0
    while let e = next, !CFEqual(e, part), climbed < 60 {
      next = asElement(get(e, "AXParent"))
      climbed += 1
    }
    return
      "\(code(error)) \(found.map { get($0, "AXRole") as? String ?? "?" } ?? "-"), in the part \(next != nil && climbed < 60) after \(climbed) steps, \(f(now() - start)) ms"
  }
  func marked() -> String {
    guard let range = get(part, "AXSelectedTextMarkerRange") else { return "no range" }
    var v: CFTypeRef?
    let error = AXUIElementCopyParameterizedAttributeValue(
      part, "AXStringForTextMarkerRange" as CFString, range, &v)
    return "\(code(error)) \((v as? String).map { "\"\($0.prefix(30))\" \($0.count)" } ?? "-")"
  }
  func look(_ when: String) {
    print("  [\(when)] hit \(hit()); by the marker \(marked())")
    let (window, error) = read(part, "AXWindow")
    let front = get(app.element, "AXFocusedWindow")
    let same = window.flatMap { w in front.map { CFEqual(w, $0) } }
    let focus = app.focused
    print(
      "  [\(when)] the part: selected \((get(part, "AXSelectedText") as? String).map { "\"\($0.prefix(30))\"" } ?? "nil \(read(part, "AXSelectedText").1)"), places \(bounds(part).values.map { "\($0)" }), frame \(frame(part)), window \(error) the focused one: \(same.map { "\($0)" } ?? "-"), parent \(read(part, "AXParent").1); focused now \(focus.map { get($0, "AXRole") as? String ?? "?" } ?? "-") the same part: \(focus.map { CFEqual($0, part) } ?? false)"
    )
  }
  look("before")
  guard tabbed else { return }
  key(kVK_ANSI_L, .maskCommand)
  rest(800)
  look("the address has the keyboard")
  key(kVK_ANSI_T, .maskCommand)
  rest(2500)
  look("another tab")
  key(kVK_ANSI_W, .maskCommand)
  rest(1500)
  look("back")
  // Firefox leaves the keyboard with the address.
  for (type, pause) in [(CGEventType.leftMouseDown, 30.0), (.leftMouseUp, 300.0)] {
    CGEvent(
      mouseEventSource: nil, mouseType: type, mouseCursorPosition: CGPoint(x: 500, y: 640),
      mouseButton: .left)?.post(tap: .cghidEventTap)
    rest(pause)
  }
}

func owner(_ app: App) {
  print("== who has the keyboard")
  let whole = AXUIElementCreateSystemWide()
  AXUIElementSetMessagingTimeout(whole, 1)
  func tell(_ when: String) {
    func name(_ v: CFTypeRef?) -> String {
      guard let e = asElement(v) else { return "-" }
      var pid: pid_t = 0
      AXUIElementGetPid(e, &pid)
      return NSRunningApplication(processIdentifier: pid)?.localizedName ?? "pid \(pid)"
    }
    let (appOf, e1) = read(whole, "AXFocusedApplication")
    let (partOf, e2) = read(whole, "AXFocusedUIElement")
    let windows =
      (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? [])
      .filter { ($0[kCGWindowLayer as String] as? Int ?? 0) > 0 }
      .compactMap { w in
        (w[kCGWindowOwnerName as String] as? String).map {
          "\($0):\(w[kCGWindowLayer as String] as? Int ?? 0)"
        }
      }
    print(
      "  [\(when)] frontmost \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "-"); system-wide app \(name(appOf)) \(e1); part of \(name(partOf)) \(e2); the app in front says \(app.focused.map { get($0, "AXRole") as? String ?? "?" } ?? "-"), its AXFrontmost \(String(describing: get(app.element, "AXFrontmost") ?? "-" as CFString)); above: \(Set(windows).sorted())"
    )
  }
  app.front()
  tell("text in front")
  for _ in 0..<2 {
    key(kVK_Space, .maskCommand)
    rest(1200)
    tell("Spotlight open")
    key(kVK_Escape, [])
    rest(1000)
    key(kVK_Escape, [])
    rest(600)
    tell("Spotlight closed")
  }
}

func picture(_ name: String) {
  let p = Process()
  p.executableURL = URL(fileURLWithPath: "/bin/bash")
  p.arguments = [
    "-c",
    "screencapture -x /tmp/p.png && sips -Z 1000 -s format jpeg -s formatOptions 45 /tmp/p.png --out /tmp/p.jpg >/dev/null && echo \"PICTURE \(name) $(base64 -i /tmp/p.jpg | tr -d '\\n')\"",
  ]
  try? p.run()
  p.waitUntilExit()
}

func code(_ app: App) {
  // The file that VS Code is started with does not open there.
  app.front()
  key(kVK_ANSI_N, .maskCommand)
  rest(3000)
  let board = NSPasteboard.general
  board.clearContents()
  board.setString(
    (1...40).map { "Line \($0). Most people open a new tool." }.joined(separator: "\n"),
    forType: .string)
  key(kVK_ANSI_V, .maskCommand)
  rest(1000)
  key(kVK_UpArrow, .maskCommand)
  rest(500)
  func look(_ when: String) {
    app.tell(when)
    var found: [AXUIElement] = []
    if let w = asElement(get(app.element, "AXFocusedWindow")) { all(w, 40, &found) }
    let says = found.flatMap { e in
      ["AXValue", "AXTitle", "AXDescription"].compactMap { get(e, $0) as? String }
    }.filter { $0.lowercased().contains("screen reader") || $0.contains("accessib") }
    print(
      "  [\(when)] \(found.count) parts, of a screen reader: \(Set(says).map { String($0.prefix(120)) })"
    )
    picture("code-\(when.replacingOccurrences(of: " ", with: "-"))")
  }
  app.front()
  key(kVK_ANSI_1, .maskCommand)
  rest(500)
  key(kVK_UpArrow, .maskCommand)
  rest(300)
  look("caret, as it is")
  app.copy("caret")
  key(kVK_DownArrow, [.maskShift])
  key(kVK_DownArrow, [.maskShift])
  rest(400)
  app.tell("two lines selected")
  app.copy("two lines")
  for name in ["AXManualAccessibility", "AXEnhancedUserInterface"] {
    print(
      "  asked with \(name): \(code(AXUIElementSetAttributeValue(app.element, name as CFString, kCFBooleanTrue)))"
    )
    rest(5000)
    look("with \(name)")
    print(
      "  asked back: \(code(AXUIElementSetAttributeValue(app.element, name as CFString, kCFBooleanFalse)))"
    )
    rest(5000)
    look("without \(name)")
  }
}

let pid = arguments.count > 2 ? pid_t(arguments[2]) ?? 0 : 0
let name = arguments.count > 3 ? arguments[3] : ""
print(
  "== \(what) \(name) pid \(pid) trusted \(AXIsProcessTrusted()) pasteboard access \(NSPasteboard.general.accessBehavior.rawValue)"
)
switch what {
case "keys":
  let file = arguments[4]
  passOn(pid, name) {
    ((try? String(contentsOfFile: file, encoding: .utf8)) ?? "").split(separator: "\n").compactMap {
      Double($0.split(separator: " ")[0])
    }
  }
case "keys-page":
  let app = App(pid)
  app.front()
  ask("text")
  passOn(pid, name) {
    log().filter { $0.contains("\"key\"") && $0.contains("\"\(name)\"") }.compactMap {
      ((try? JSONSerialization.jsonObject(with: Data($0.utf8))) as? [String: Any])?["at"] as? Double
    }
  }
case "page":
  let app = App(pid)
  reading(app, page: true, web: true)
  ask("none")
  app.tell("nothing selected")
  app.copy("nothing selected")
  tabs(app, tabbed: name != "Electron")
  trace(app)
  changes(app)
case "native":
  let app = App(pid)
  app.front()
  app.tell("as it is")
  app.copy("as it is")
case "textedit":
  let app = App(pid)
  app.front()
  key(kVK_UpArrow, .maskCommand)
  app.tell("caret")
  app.copy("caret")
  key(kVK_DownArrow, .maskShift)
  rest(300)
  app.tell("a line selected")
  var inside: [String] = []
  var next = app.focused
  while let e = next {
    inside.append("\(get(e, "AXRole") as? String ?? "?") \(frame(e))")
    next = asElement(get(e, "AXParent"))
  }
  print("  inside: \(inside.joined(separator: " < "))")
  app.copy("a line")
  let board = NSPasteboard.general
  for round in 1...3 {
    func value() -> String? {
      app.focused.flatMap { get($0, "AXValue") as? String }.map { String($0.prefix(200)) }
    }
    let old = value()
    board.clearContents()
    board.setString("ROUND \(round)\n", forType: .string)
    key(kVK_ANSI_V, .maskCommand)
    let took = wait(6000) { value() != old }
    let pasted = value()
    key(kVK_ANSI_Z, .maskCommand)
    let back = wait(6000) { value() != pasted }
    print(
      "  pasted after \(say(took)); ⌘Z after \(say(back)), as before \(value() == old)")
    app.tell("after ⌘Z")
    key(kVK_UpArrow, .maskCommand)
    key(kVK_DownArrow, .maskShift)
    rest(300)
  }
  owner(app)
case "code":
  code(App(pid))
default:
  print("unknown")
}
