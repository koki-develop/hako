import AppKit
import ApplicationServices

setbuf(stdout, nil)
let pid = pid_t(CommandLine.arguments[1])!
let name = CommandLine.arguments[2]
let logPath = CommandLine.arguments[3]
let isArea = CommandLine.arguments[4] == "area"
let family = CommandLine.arguments[5]  // what ps shows of its processes

func now() -> Double { Date().timeIntervalSince1970 * 1000 }
func rest(_ ms: Double) { usleep(UInt32(ms * 1000)) }
func get(_ e: AXUIElement, _ a: String) -> CFTypeRef? {
  var v: CFTypeRef?
  return AXUIElementCopyAttributeValue(e, a as CFString, &v) == .success ? v : nil
}
func get(_ e: AXUIElement, _ a: String, _ p: CFTypeRef) -> CFTypeRef? {
  var v: CFTypeRef?
  return AXUIElementCopyParameterizedAttributeValue(e, a as CFString, p, &v) == .success ? v : nil
}
func rect(_ v: CFTypeRef?) -> CGRect? {
  guard let v, CFGetTypeID(v) == AXValueGetTypeID() else { return nil }
  var r = CGRect.zero
  return AXValueGetValue(v as! AXValue, .cgRect, &r) ? r : nil
}
func asElement(_ v: CFTypeRef?) -> AXUIElement? {
  guard let v, CFGetTypeID(v) == AXUIElementGetTypeID() else { return nil }
  return (v as! AXUIElement)
}
func role(_ e: AXUIElement) -> String { get(e, "AXRole") as? String ?? "?" }
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, 1)

func byRange(_ e: AXUIElement) -> CGRect? {
  guard let r = get(e, "AXSelectedTextRange") else { return nil }
  return rect(get(e, "AXBoundsForRange", r))
}
func byMarker(_ e: AXUIElement) -> CGRect? {
  guard let r = get(e, "AXSelectedTextMarkerRange") else { return nil }
  return rect(get(e, "AXBoundsForTextMarkerRange", r))
}
func area(_ e: AXUIElement, _ depth: Int = 0) -> AXUIElement? {
  if role(e) == "AXWebArea" { return e }
  if depth > 14 { return nil }
  for c in get(e, "AXChildren") as? [AXUIElement] ?? [] {
    if let found = area(c, depth + 1) { return found }
  }
  return nil
}
typealias Read = () -> CGRect?
func find(_ say: String) -> (String, Read)? {
  let focused = asElement(get(app, "AXFocusedUIElement"))
  let window = asElement(get(app, "AXFocusedWindow")) ?? asElement(get(app, "AXMainWindow"))
  var tried: [String] = []
  for (who, e) in [("focused", focused), ("web area", window.flatMap { area($0) })] {
    guard let e else {
      tried.append("\(who): none")
      continue
    }
    let text =
      (get(e, "AXSelectedText") as? String).map { "\($0.count) chars" } ?? "no AXSelectedText"
    let a = byRange(e)
    let b = byMarker(e)
    tried.append(
      "\(who) \(role(e)): \(text), range \(a.map { "\($0)" } ?? "-"), marker \(b.map { "\($0)" } ?? "-")"
    )
    if let b, b.width > 1, !isArea {
      print("  \(say): \(tried.joined(separator: " | "))")
      return ("marker of \(who)", { byMarker(e) })
    }
    if let a, a.width > 1 {
      print("  \(say): \(tried.joined(separator: " | "))")
      return ("range of \(who)", { byRange(e) })
    }
    if let b, b.width > 1 {
      print("  \(say): \(tried.joined(separator: " | "))")
      return ("marker of \(who)", { byMarker(e) })
    }
  }
  print("  \(say): \(tried.joined(separator: " | "))")
  return nil
}
func middle(_ xs: [Double], _ q: Double = 0.5) -> Double {
  let s = xs.sorted()
  return s.isEmpty ? .nan : s[min(s.count - 1, Int(Double(s.count) * q))]
}
func f(_ x: Double) -> String { String(format: "%.1f", x) }
func wheel(_ dy: Int32) {
  CGEvent(
    scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: dy, wheel2: 0, wheel3: 0)?
    .post(tap: .cghidEventTap)
}
func cpuOfApp() -> Double {
  let p = Process()
  let out = Pipe()
  p.executableURL = URL(fileURLWithPath: "/bin/ps")
  p.arguments = ["-axo", "time=,command="]
  p.standardOutput = out
  try? p.run()
  let text = String(decoding: out.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
  var sum = 0.0
  for line in text.split(separator: "\n") where line.contains(family) && !line.contains("/probe ") {
    let t = line.trimmingCharacters(in: .whitespaces).split(separator: " ")[0].split(separator: ":")
    sum += t.reduce(0.0) { $0 * 60 + (Double($1) ?? 0) }
  }
  return sum * 1000
}
func cpuOfMe() -> Double {
  var u = rusage()
  getrusage(RUSAGE_SELF, &u)
  return Double(u.ru_utime.tv_sec + u.ru_stime.tv_sec) * 1000 + Double(
    u.ru_utime.tv_usec + u.ru_stime.tv_usec) / 1000
}

let awake = ProcessInfo.processInfo.beginActivity(
  options: [.userInteractive, .latencyCritical], reason: "measuring")
print("== \(name) \(isArea ? "(text field)" : "") pid \(pid) trusted \(AXIsProcessTrusted())")
NSRunningApplication(processIdentifier: pid)?.activate()
rest(1000)
if name == "TextEdit", let text = asElement(get(app, "AXFocusedUIElement")) {
  var range = CFRange(location: 900, length: 80)
  AXUIElementSetAttributeValue(
    text, "AXSelectedTextRange" as CFString, AXValueCreate(.cfRange, &range)!)
  rest(300)
}
var found = find("as it is")
if found == nil {
  for key in ["AXManualAccessibility", "AXEnhancedUserInterface"] {
    let status = AXUIElementSetAttributeValue(app, key as CFString, kCFBooleanTrue)
    let start = now()
    var tries = 0
    while found == nil && now() - start < (key == "AXEnhancedUserInterface" ? 9000 : 2500) {
      rest(250)
      tries += 1
      found =
        tries % 4 == 0 ? find("with \(key) (\(status.rawValue)) after \(f(now() - start)) ms") : nil
    }
    if found != nil { break }
  }
}
guard let (how, read) = found, let first = read() else {
  if let w = asElement(get(app, "AXFocusedWindow")) ?? asElement(get(app, "AXMainWindow")) {
    print("  window: \(get(w, "AXTitle") as? String ?? "?")")
    if let a = area(w) {
      var names: CFArray?
      AXUIElementCopyParameterizedAttributeNames(a, &names)
      print(
        "  web area \(get(a, "AXTitle") as? String ?? "?") \(String(describing: get(a, "AXURL"))): \(names as? [String] ?? [])"
      )
      func leaf(_ e: AXUIElement, _ d: Int) {
        if d > 7 { return }
        for c in (get(e, "AXChildren") as? [AXUIElement] ?? []).prefix(60) {
          if let r = get(c, "AXSelectedTextRange") {
            var v = CFRange()
            AXValueGetValue(r as! AXValue, .cfRange, &v)
            if v.length > 0 {
              print(
                "    \(role(c)) depth \(d): range \(v), bounds \(String(describing: byRange(c)))")
              return
            }
          }
          leaf(c, d + 1)
        }
      }
      leaf(a, 0)
    }
  }
  print("  RESULT: no bounds")
  exit(0)
}
print("  bounds from \(how): \(first)")

// 1. How long one read takes.
var costs: [Double] = []
for _ in 0..<200 {
  let t = now()
  _ = read()
  costs.append(now() - t)
}
print("  one read at rest: median \(f(middle(costs))) ms, p95 \(f(middle(costs, 0.95))) ms")

// 2. CPU of reading 60 times a second for 5 s, against not reading.
let a0 = cpuOfApp()
rest(5000)
let a1 = cpuOfApp()
let m1 = cpuOfMe()
let end = now() + 5000
var reads = 0
while now() < end {
  let t = now()
  _ = read()
  reads += 1
  rest(max(0, 16.7 - (now() - t)))
}
let m2 = cpuOfMe()
let a2 = cpuOfApp()
print(
  "  CPU at rest: app \(f((a1 - a0) / 50))% without reading, \(f((a2 - a1) / 50))% with \(reads / 5) reads/s; reader \(f((m2 - m1) / 50))%"
)

// 3. Scrolls 480 px down and back while reading, and compares with where the page says it is.
let size = NSScreen.main!.frame.size
let home = CGPoint(x: first.midX, y: min(first.maxY + 60, size.height - 40))
CGWarpMouseCursorPosition(home)
CGEvent(
  mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: home, mouseButton: .left)?
  .post(tap: .cghidEventTap)
rest(300)
var notices: [String: Int] = [:]
var observer: AXObserver?
AXObserverCreate(pid, { _, _, n, _ in notices[n as String, default: 0] += 1 }, &observer)
if let observer {
  for n in [
    "AXValueChanged", "AXLayoutChanged", "AXMoved", "AXResized", "AXSelectedTextChanged",
    "AXWindowMoved",
  ] { AXObserverAddNotification(observer, app, n as CFString, nil) }
  CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer), .defaultMode)
}
var seen: [(Double, Double)] = []
var busy: [Double] = []
var stop = false
let scroller = Thread {
  for dy: Int32 in [-6, 6] {
    for _ in 0..<80 {
      wheel(dy)
      rest(16)
    }
    rest(600)
  }
  stop = true
}
var turned: [(Double, Double)] = []
let tap = CGEvent.tapCreate(
  tap: .cgSessionEventTap, place: .headInsertEventTap, options: .listenOnly,
  eventsOfInterest: CGEventMask(1 << CGEventType.scrollWheel.rawValue),
  callback: { _, _, event, _ in
    turned.append((now(), event.getDoubleValueField(.scrollWheelEventPointDeltaAxis1)))
    return Unmanaged.passUnretained(event)
  }, userInfo: nil)
if let tap {
  CFRunLoopAddSource(
    CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil, tap, 0), .defaultMode)
}
let c0 = cpuOfApp()
let t0 = now()
scroller.start()
while !stop {
  let t = now()
  if let r = read() {
    let e = now()
    seen.append(((t + e) / 2, Double(r.minY)))
    busy.append(e - t)
  }
  CFRunLoopRunInMode(.defaultMode, 0.001, true)
  rest(3)
}
let c1 = cpuOfApp()
let places = Set(seen.map { Int($0.1) }).count
print(
  "  while scrolling: read median \(f(middle(busy))) ms, p95 \(f(middle(busy, 0.95))) ms, max \(f(busy.max() ?? .nan)) ms; \(places) places over \(f((seen.map(\.1).max() ?? 0) - (seen.map(\.1).min() ?? 0))) px; app CPU \(f((c1 - c0) / (now() - t0) * 100))%"
)
print("  notices while scrolling: \(notices)")
rest(900)

var page: [(Double, Double)] = []
if let text = try? String(contentsOfFile: logPath, encoding: .utf8) {
  for line in text.split(separator: "\n") {
    guard let o = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any],
      o["app"] as? String == name,
      o["area"] as? Bool == isArea, let log = o["log"] as? [[Double]]
    else { continue }
    page += log.map { ($0[0], $0[1]) }.filter { $0.0 >= t0 - 50 }
  }
}
if page.count > 10, let lastSeen = seen.last, let lastPage = page.last {
  let off = lastSeen.1 - lastPage.1
  func at(_ t: Double) -> Double {
    guard let i = page.firstIndex(where: { $0.0 > t }), i > 0 else {
      return t < page[0].0 ? page[0].1 : lastPage.1
    }
    return page[i - 1].1
  }
  // The delay that fits best, and how far off a read is.
  var best = (0.0, Double.infinity)
  for d in stride(from: -40.0, through: 900, by: 4) {
    let e = seen.map { abs($0.1 - off - at($0.0 - d)) }.reduce(0, +) / Double(seen.count)
    if e < best.1 { best = (d, e) }
  }
  let moving = seen.filter { s in page.contains { abs($0.0 - s.0) < 20 } }
  let errors = moving.map { abs($0.1 - off - at($0.0)) }
  print(
    "  against the page (\(page.count) scroll events): delay \(f(best.0)) ms (left over \(f(best.1)) px), off while moving: median \(f(middle(errors))) px, p95 \(f(middle(errors, 0.95))) px"
  )
  // Going by the wheel instead: where it would be by the sum of the deltas so far.
  var sum = 0.0
  var guess: [(Double, Double)] = []
  for (t, d) in turned {
    sum += d
    guess.append((t, sum))
  }
  var off2: [Double] = []
  for (t, y) in page {
    if let g = guess.last(where: { $0.0 <= t }) {
      off2.append(abs(g.1 - (y - page[0].1) - (guess.first?.1 ?? 0)))
    }
  }
  print(
    "  by the wheel: \(turned.count) events, off from the page: median \(f(middle(off2))) px, p95 \(f(middle(off2, 0.95))) px, at the end \(f(abs(sum - (lastPage.1 - page[0].1) - (guess.first?.1 ?? 0)))) px"
  )
} else {
  print("  the page told of \(page.count) scroll events")
}

// 4. Out of sight and back.
for _ in 0..<60 {
  wheel(-30)
  rest(16)
}
rest(700)
print("  1800 px further, out of sight: \(read().map { "\($0)" } ?? "nil")")
for _ in 0..<60 {
  wheel(30)
  rest(16)
}
rest(700)
print("  back: \(read().map { "\($0)" } ?? "nil"), at first \(first)")

// 4b. The window dragged by its title bar with the mouse.
func windowFrame() -> CGRect? {
  let list =
    CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  for w in list
  where w[kCGWindowOwnerPID as String] as? pid_t == pid && w[kCGWindowLayer as String] as? Int == 0
  {
    if let b = w[kCGWindowBounds as String] as? NSDictionary,
      let r = CGRect(dictionaryRepresentation: b as CFDictionary), r.height > 200
    {
      return r
    }
  }
  return nil
}
func mouse(_ type: CGEventType, _ p: CGPoint) {
  CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)?.post(
    tap: .cghidEventTap)
}
if let w0 = windowFrame(), let r0 = read() {
  let from = CGPoint(x: w0.maxX - (name == "Chrome" ? 120 : 20), y: w0.minY + 12)
  mouse(.mouseMoved, from)
  rest(200)
  mouse(.leftMouseDown, from)
  rest(200)
  var gaps: [Double] = []
  for i in 1...60 {
    mouse(.leftMouseDragged, CGPoint(x: from.x + Double(i) * 2, y: from.y + Double(i)))
    rest(16)
    if let r = read(), let w = windowFrame() {
      gaps.append(
        Double(hypot(r.minX - r0.minX - (w.minX - w0.minX), r.minY - r0.minY - (w.minY - w0.minY))))
    }
  }
  let held = windowFrame()
  mouse(.leftMouseUp, CGPoint(x: from.x + 120, y: from.y + 60))
  rest(600)
  print(
    "  dragged: window went \(f(Double((held?.minX ?? w0.minX) - w0.minX))) px right while held; text behind its window: median \(f(middle(gaps))) px, max \(f(gaps.max() ?? .nan)) px; after: \(read().map { "\($0.origin)" } ?? "nil")"
  )
}

// 5. The window moved.
if let w = asElement(get(app, "AXFocusedWindow")) ?? asElement(get(app, "AXMainWindow")) {
  let before = read()
  var p = CGPoint(x: 140, y: 110)
  notices = [:]
  if let observer {
    for n in ["AXWindowMoved", "AXMoved", "AXWindowMiniaturized"] {
      AXObserverAddNotification(observer, w, n as CFString, nil)
    }
  }
  AXUIElementSetAttributeValue(w, "AXPosition" as CFString, AXValueCreate(.cgPoint, &p)!)
  let t = now()
  while read() == before && now() - t < 1000 {}
  print(
    "  window moved: from \(before.map { "\($0.origin)" } ?? "nil") to \(read().map { "\($0.origin)" } ?? "nil") after \(f(now() - t)) ms"
  )
  CFRunLoopRunInMode(.defaultMode, 0.3, false)
  AXUIElementSetAttributeValue(w, "AXMinimized" as CFString, kCFBooleanTrue)
  rest(1200)
  CFRunLoopRunInMode(.defaultMode, 0.3, false)
  print("  minimized: \(read().map { "\($0)" } ?? "nil"); notices \(notices)")
}
