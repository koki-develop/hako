// A probe, not for merge: an app with a panel like the launcher's, which pastes
// into the app before it, and what drives it.
import AppKit
import ApplicationServices

let args = Array(CommandLine.arguments.dropFirst())
setvbuf(stdout, nil, _IOLBF, 0)

func milliseconds(_ from: DispatchTime) -> Double {
  Double(DispatchTime.now().uptimeNanoseconds - from.uptimeNanoseconds) / 1e6
}

/// ⌘V as Hako would press it. The key is told by its code, 9 on this keyboard.
func paste(_ source: CGEventSource?) {
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: source, virtualKey: 9, keyDown: down)
    event?.flags = .maskCommand
    event?.post(tap: .cgSessionEventTap)
  }
}

func source(_ name: String) -> CGEventSource? {
  switch name {
  case "private": CGEventSource(stateID: .privateState)
  case "session": CGEventSource(stateID: .combinedSessionState)
  default: nil
  }
}

/// Puts what the case says on the clipboard, styled forms first.
func put(_ what: String, _ text: String) {
  let board = NSPasteboard.general
  board.clearContents()
  let styled = NSAttributedString(
    string: text, attributes: [.font: NSFont.boldSystemFont(ofSize: 18)])
  switch what {
  case "rtf":
    let item = NSPasteboardItem()
    let rtf = styled.rtf(from: NSRange(location: 0, length: styled.length))!
    item.setData(rtf, forType: .rtf)
    item.setString(text, forType: .string)
    board.writeObjects([item])
  case "png":
    let bitmap = NSBitmapImageRep(
      bitmapDataPlanes: nil, pixelsWide: 40, pixelsHigh: 30, bitsPerSample: 8, samplesPerPixel: 4,
      hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let item = NSPasteboardItem()
    item.setData(bitmap.representation(using: .png, properties: [:])!, forType: .png)
    board.writeObjects([item])
  case "files":
    board.writeObjects(text.split(separator: "|").map { URL(filePath: String($0)) as NSURL })
  default:
    board.setString(text, forType: .string)
  }
}

final class Panel: NSPanel {
  override var canBecomeKey: Bool { true }
}

/// Shows the panel on SIGUSR1. On Return it pastes, in the way `way` says.
/// `way`: turn (at once), next (the next turn of the run loop), key (once the
/// panel has lost the keyboard), or a number of milliseconds.
final class Pasting: NSObject, NSApplicationDelegate {
  let way: String, from: String, what: String, text: String
  var panel: Panel!
  init(_ way: String, _ from: String, _ what: String, _ text: String) {
    (self.way, self.from, self.what, self.text) = (way, from, what, text)
  }

  func applicationDidFinishLaunching(_: Notification) {
    panel = Panel(
      contentRect: NSRect(x: 200, y: 300, width: 400, height: 80),
      styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    panel.level = .popUpMenu
    panel.hidesOnDeactivate = false
    NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
      if event.keyCode == 36 {
        self.go()
        return nil
      }
      return event
    }
    signal(SIGUSR1, SIG_IGN)
    let asked = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
    asked.setEventHandler { self.panel.makeKeyAndOrderFront(nil) }
    asked.resume()
    kept.append(asked)
    print("ready \(getpid()), trusted \(AXIsProcessTrusted()), post \(CGPreflightPostEventAccess())")
  }
  var kept: [Any] = []

  func go() {
    put(what, text)
    let start = DispatchTime.now()
    var lost: Double = -1
    let seen = NotificationCenter.default.addObserver(
      forName: NSWindow.didResignKeyNotification, object: panel, queue: nil
    ) { _ in
      lost = milliseconds(start)
      if self.way == "key" { self.press(start) }
    }
    panel.orderOut(nil)
    switch way {
    case "key": break
    case "turn": press(start)
    case "next": DispatchQueue.main.async { self.press(start) }
    default:
      let wait = DispatchTimeInterval.milliseconds(Int(way) ?? 0)
      DispatchQueue.main.asyncAfter(deadline: .now() + wait) { self.press(start) }
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
      NotificationCenter.default.removeObserver(seen)
      print("lost the keyboard after \(String(format: "%.1f", lost)) ms")
    }
  }

  func press(_ start: DispatchTime) {
    let front = NSWorkspace.shared.frontmostApplication?.localizedName ?? "nobody"
    paste(source(from))
    print("pressed after \(String(format: "%.1f", milliseconds(start))) ms, in front: \(front)")
  }
}

func post(_ key: CGKeyCode, _ flags: CGEventFlags, _ down: Bool) {
  let event = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down)
  event?.flags = flags
  event?.post(tap: .cghidEventTap)
}

/// The text of the document in TextEdit, and how many attachments it has.
func document() -> String {
  let running = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit")
  guard let app = running.first else { return "TextEdit is not there" }
  func find(_ element: AXUIElement, _ depth: Int) -> AXUIElement? {
    var role: CFTypeRef?
    AXUIElementCopyAttributeValue(element, kAXRoleAttribute as CFString, &role)
    if role as? String == "AXTextArea" { return element }
    guard depth > 0 else { return nil }
    var children: CFTypeRef?
    AXUIElementCopyAttributeValue(element, kAXChildrenAttribute as CFString, &children)
    for child in children as? [AXUIElement] ?? [] {
      if let found = find(child, depth - 1) { return found }
    }
    return nil
  }
  guard let area = find(AXUIElementCreateApplication(app.processIdentifier), 5) else { return "no document" }
  var value: CFTypeRef?
  AXUIElementCopyAttributeValue(area, kAXValueAttribute as CFString, &value)
  return value as? String ?? "no value"
}

switch args.first {
case "app":
  let app = NSApplication.shared
  app.setActivationPolicy(.accessory)
  let pasting = Pasting(args[1], args[2], args[3], args[4])
  app.delegate = pasting
  app.run()
case "enter":
  // Shows the panel of the app, presses Return as fingers do, with Shift held
  // through the paste when asked, and says what TextEdit holds after.
  let pid = pid_t(args[1])!, shift = args[2] == "shift"
  kill(pid, SIGUSR1)
  usleep(400_000)
  let flags: CGEventFlags = shift ? .maskShift : []
  if shift { post(56, .maskShift, true); usleep(40_000) }
  post(36, flags, true)
  usleep(250_000)
  post(36, flags, false)
  if shift { usleep(100_000); post(56, [], false) }
  usleep(700_000)
  print("the document: \(document().debugDescription)")
case "trust":
  print("trusted \(AXIsProcessTrusted()), post \(CGPreflightPostEventAccess())")
case "ask":
  let key = kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String
  print("asked, trusted \(AXIsProcessTrustedWithOptions([key: true] as CFDictionary))")
  sleep(8)
default:
  fatalError("no such case")
}
