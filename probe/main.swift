// A probe, not for merge: what two panes of System Settings look like in Japanese.
import AppKit
import ApplicationServices
import WebKit

let args = Array(CommandLine.arguments.dropFirst())
setvbuf(stdout, nil, _IOLBF, 0)
let began = DispatchTime.now()
func milliseconds(_ from: DispatchTime) -> Double {
  Double(DispatchTime.now().uptimeNanoseconds - from.uptimeNanoseconds) / 1e6
}
func say(_ text: String) { print(String(format: "%7.2f  ", milliseconds(began) / 1000) + text) }

func pressPaste() {
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: nil, virtualKey: 9, keyDown: down)
    event?.flags = .maskCommand
    event?.post(tap: .cgSessionEventTap)
  }
}

/// What a process of its own answers, started by this one.
func child(_ argument: String) -> String {
  let process = Process(), pipe = Pipe()
  process.executableURL = Bundle.main.executableURL
  process.arguments = [argument]
  process.standardOutput = pipe
  guard (try? process.run()) != nil else { return "did not start" }
  let data = pipe.fileHandleForReading.readDataToEndOfFile()
  process.waitUntilExit()
  return String(decoding: data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
}

func trust() -> String { "ax \(AXIsProcessTrusted()) post \(CGPreflightPostEventAccess())" }

func access() -> String {
  switch NSPasteboard.general.accessBehavior {
  case .default: "default"
  case .ask: "ask"
  case .alwaysAllow: "alwaysAllow"
  case .alwaysDeny: "alwaysDeny"
  @unknown default: "unknown"
  }
}

func onSignal(_ number: Int32, _ run: @escaping () -> Void) -> Any {
  signal(number, SIG_IGN)
  let source = DispatchSource.makeSignalSource(signal: number, queue: .main)
  source.setEventHandler(handler: run)
  source.resume()
  return source
}

final class Panel: NSPanel { override var canBecomeKey: Bool { true } }

/// SIGUSR1 and SIGUSR2 show a panel; Return in it pastes, from this process or
/// from a child. Says so whenever the answers about the permission change.
final class Pasting: NSObject, NSApplicationDelegate {
  var panel: Panel!, kept: [Any] = [], byChild = false, last = "", round = 0
  func applicationDidFinishLaunching(_: Notification) {
    panel = Panel(
      contentRect: NSRect(x: 200, y: 300, width: 400, height: 80),
      styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    panel.level = .popUpMenu
    panel.hidesOnDeactivate = false
    NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
      guard event.keyCode == 36 else { return event }
      self.go()
      return nil
    }
    NotificationCenter.default.addObserver(
      forName: NSWindow.didResignKeyNotification, object: panel, queue: nil
    ) { _ in
      if self.byChild { _ = child("press") } else { pressPaste() }
    }
    kept = [
      onSignal(SIGUSR1) { self.byChild = false; self.panel.makeKeyAndOrderFront(nil) },
      onSignal(SIGUSR2) { self.byChild = true; self.panel.makeKeyAndOrderFront(nil) },
    ]
    say("ready \(getpid())")
    Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { _ in self.look() }
  }
  func look() {
    let now = "this process: \(trust()) | child: \(child("trust"))"
    if now != last { say(now) }
    last = now
  }
  func go() {
    round += 1
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString("pasted\(round)", forType: .string)
    panel.orderOut(nil)
  }
}

/// SIGUSR1 reads the clipboard off the main thread, while the main thread
/// counts its changes ten times a second, as the watch does.
final class Reading: NSObject, NSApplicationDelegate {
  var kept: [Any] = [], beat = DispatchTime.now(), gap = 0.0, count = 0.0, asked = 0.0, last = ""
  func applicationDidFinishLaunching(_: Notification) {
    kept = [
      onSignal(SIGUSR1) { self.read() },
      onSignal(SIGUSR2) {
        say(String(
          format: "main thread: longest gap %.0f ms, count at most %.0f ms, access at most %.0f ms",
          self.gap, self.count, self.asked))
        (self.gap, self.count, self.asked) = (0, 0, 0)
      },
    ]
    say("ready \(getpid())")
    let timer = Timer(timeInterval: 0.1, repeats: true) { _ in self.look() }
    RunLoop.main.add(timer, forMode: .common)
    beat = .now()
  }
  func look() {
    gap = max(gap, milliseconds(beat))
    var from = DispatchTime.now()
    _ = NSPasteboard.general.changeCount
    count = max(count, milliseconds(from))
    from = .now()
    let now = access()
    asked = max(asked, milliseconds(from))
    if now != last { say("access \(now)") }
    last = now
    beat = .now()
  }
  func read() {
    say("reads")
    Thread.detachNewThread {
      let from = DispatchTime.now()
      let text = NSPasteboard.general.string(forType: .string)
      let after = milliseconds(from)
      DispatchQueue.main.async {
        say(String(format: "read %@ after %.0f ms", text ?? "nothing", after))
      }
    }
  }
}

/// Copies a text that it never gives.
final class Hanging: NSObject, NSPasteboardItemDataProvider, NSApplicationDelegate {
  func applicationDidFinishLaunching(_: Notification) {
    let item = NSPasteboardItem()
    item.setDataProvider(self, forTypes: [.string])
    NSPasteboard.general.clearContents()
    NSPasteboard.general.writeObjects([item])
    say("holds the clipboard")
  }
  func pasteboard(_: NSPasteboard?, item: NSPasteboardItem, provideDataForType: NSPasteboard.PasteboardType) {
    say("asked for the text, hangs")
    sleep(600)
  }
}

func value(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
  var value: CFTypeRef?
  AXUIElementCopyAttributeValue(element, name as CFString, &value)
  return value
}
func words(_ element: AXUIElement) -> String {
  ["AXTitle", "AXDescription", "AXValue", "AXIdentifier"].compactMap { value(element, $0) }
    .map { "\($0)" }.filter { !$0.isEmpty }.joined(separator: " / ")
}
func place(_ element: AXUIElement) -> CGRect {
  var point = CGPoint.zero, size = CGSize.zero
  if let at = value(element, "AXPosition") { AXValueGetValue(at as! AXValue, .cgPoint, &point) }
  if let of = value(element, "AXSize") { AXValueGetValue(of as! AXValue, .cgSize, &size) }
  return CGRect(origin: point, size: size)
}
func all(_ element: AXUIElement, _ depth: Int = 30) -> [AXUIElement] {
  guard depth > 0 else { return [] }
  let children = value(element, "AXChildren") as? [AXUIElement] ?? []
  return [element] + children.flatMap { all($0, depth - 1) }
}
func role(_ element: AXUIElement) -> String { value(element, "AXRole") as? String ?? "" }
func click(_ rect: CGRect) {
  let at = CGPoint(x: rect.midX, y: rect.midY)
  for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?
      .post(tap: .cghidEventTap)
    usleep(60_000)
  }
}
func post(_ key: CGKeyCode, _ down: Bool) {
  CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down)?.post(tap: .cghidEventTap)
}

/// A picture of a page in the fonts of the Mac.
final class Snapping: NSObject, NSApplicationDelegate, WKNavigationDelegate {
  var window: NSWindow!, web: WKWebView!
  func applicationDidFinishLaunching(_: Notification) {
    let size = NSRect(x: 0, y: 0, width: 440, height: 1080)
    web = WKWebView(frame: size)
    web.navigationDelegate = self
    window = NSWindow(contentRect: size, styleMask: [.borderless], backing: .buffered, defer: false)
    window.contentView = web
    window.appearance = NSAppearance(named: .darkAqua)
    window.orderFrontRegardless()
    let page = URL(fileURLWithPath: args[1])
    web.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())
  }
  func webView(_: WKWebView, didFinish _: WKNavigation!) {
    let wide = "[...document.querySelectorAll('li')].filter(e => e.scrollWidth > e.clientWidth).length + ' of ' + document.querySelectorAll('li').length + ' too wide, heights ' + [...document.querySelectorAll('main')].map(e => e.offsetHeight)"
    web.evaluateJavaScript(wide) { said, _ in
      print(said ?? "nothing")
      self.web.takeSnapshot(with: nil) { image, _ in
        try? image?.tiffRepresentation?.write(to: URL(fileURLWithPath: args[2]))
        exit(0)
      }
    }
  }
}

func run(_ delegate: NSApplicationDelegate) {
  let app = NSApplication.shared
  app.setActivationPolicy(.accessory)
  app.delegate = delegate
  withExtendedLifetime(delegate) { app.run() }
}

switch args.first {
case "paste": run(Pasting())
case "read": run(Reading())
case "snap": run(Snapping())
case "hang": run(Hanging())
case "trust": print(trust())
case "press": pressPaste(); usleep(50_000)
case "copy":
  NSPasteboard.general.clearContents()
  if args.count > 1 { NSPasteboard.general.setString(args[1], forType: .string) }
case "enter":
  // Shows the panel of the app and presses Return, and says what TextEdit holds.
  kill(pid_t(args[1])!, args[2] == "child" ? SIGUSR2 : SIGUSR1)
  usleep(400_000)
  post(36, true); usleep(60_000); post(36, false)
  usleep(1_000_000)
  let editor = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit").first
  var held = "no document"
  if let editor,
    let area = all(AXUIElementCreateApplication(editor.processIdentifier), 6).first(where: { role($0) == "AXTextArea" })
  {
    held = (value(area, "AXValue") as? String ?? "nothing it tells").debugDescription
  }
  print("  \(args[2]): TextEdit holds \(held)")
case "click": click(CGRect(x: Double(args[1])!, y: Double(args[2])!, width: 0, height: 0))
case "row":
  // Waits until System Settings lists Hako, then presses what is left or right of its name.
  let until = Date().addingTimeInterval(40)
  while Date() < until {
    if let app = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.systempreferences").first {
      let everything = all(AXUIElementCreateApplication(app.processIdentifier))
      if let row = everything.first(where: { role($0) == "AXStaticText" && words($0).contains("Hako") }).map(place) {
        print("  listed at \(row)")
        for one in everything where place(one).minX > 370 && abs(place(one).midY - row.midY) < 24 {
          print("    \(role(one)) \(place(one)) \(words(one))")
        }
        let named = args[1] == "open" ? ["AXDisclosureTriangle"] : ["AXPopUpButton", "AXMenuButton"]
        if let one = everything.first(where: { named.contains(role($0)) && abs(place($0).midY - row.midY) < 24 }) {
          print("  pressed \(role(one)): \(AXUIElementPerformAction(one, "AXPress" as CFString).rawValue)")
        } else if args[1] == "open" {
          click(CGRect(x: row.minX - 41, y: row.midY, width: 0, height: 0))
        }
        exit(0)
      }
    }
    usleep(500_000)
  }
  print("  never listed")
case "settings":
  // In System Settings: `switch` or `remove` for the app in the list, or `show`.
  guard
    let app = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.systempreferences").first
  else { print("no System Settings"); exit(1) }
  let everything = all(AXUIElementCreateApplication(app.processIdentifier))
  let name = everything.first { role($0) == "AXStaticText" && words($0).contains("Hako") }
  if args[1] == "show" || name == nil {
    for one in everything where ["AXCheckBox", "AXButton", "AXStaticText", "AXSwitch", "AXSheet"].contains(role(one)) {
      let at = place(one)
      if at.minX > 400 || role(one) == "AXSheet" { print("    \(role(one)) \(Int(at.minX)),\(Int(at.minY)) \(words(one))") }
    }
  }
  guard let row = name.map(place) else { print("  the app is not in the list"); exit(1) }
  if args[1] == "switch" {
    let switches = everything.filter { ["AXCheckBox", "AXSwitch"].contains(role($0)) }
    guard
      let near = switches.min(by: { abs(place($0).midY - row.midY) < abs(place($1).midY - row.midY) })
    else { print("  no switch"); exit(1) }
    print("  switch \(words(near)) at \(place(near)), pressed: \(AXUIElementPerformAction(near, "AXPress" as CFString).rawValue)")
  } else if args[1] == "remove" {
    click(row)
    usleep(500_000)
    let buttons = everything.filter { role($0) == "AXButton" }
    guard let button = buttons.first(where: { words($0).lowercased().contains("remove") }) else { print("  no remove button"); exit(1) }
    print("  remove \(words(button)), pressed: \(AXUIElementPerformAction(button, "AXPress" as CFString).rawValue)")
  }
case "alert":
  // The windows that are not of an app, and with a word, the press of the button that starts with it.
  let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  var pressed = false
  for window in windows {
    let owner = window["kCGWindowOwnerName"] as? String ?? "", pid = window["kCGWindowOwnerPID"] as? pid_t ?? 0
    let layer = window["kCGWindowLayer"] as? Int ?? 0
    if ["Window Server", "Dock", "Control Center", "Wallpaper", "Finder", "Notification Center", "SystemUIServer"].contains(owner) { continue }
    let buttons = all(AXUIElementCreateApplication(pid), 8).filter { role($0) == "AXButton" }
    print("  window of \(owner), layer \(layer), buttons: \(buttons.map(words))")
    if args.count > 1, !pressed, let button = buttons.first(where: { words($0).hasPrefix(args[1]) }) {
      print("  pressed \(words(button)): \(AXUIElementPerformAction(button, "AXPress" as CFString).rawValue)")
      pressed = true
    }
  }
default: fatalError("no such case")
}
