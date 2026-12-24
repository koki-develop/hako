// A probe, not for merge: whether a second panel can take the keyboard over a
// first one that stays, and what a paste and an input method do then.
import AppKit
import Carbon
import WebKit

setvbuf(stdout, nil, _IOLBF, 0)
let started = DispatchTime.now()
func ms() -> Int {
  Int((DispatchTime.now().uptimeNanoseconds - started.uptimeNanoseconds) / 1_000_000)
}
func say(_ text: String) { print("[\(ms())] \(text)") }
func part(_ text: String) { print("--- \(text) [\(ms())]") }

/// As the panels of Hako: no title bar, the keyboard without the front.
final class KeyPanel: NSPanel {
  override var canBecomeKey: Bool { true }
  override var canBecomeMain: Bool { false }
}

let html = """
  <!doctype html><meta charset=utf-8>
  <style>
  body{margin:0;background:#1c1c1e;color:#eee}
  input{width:90%;margin:14px 20px;font:22px -apple-system;background:transparent;color:#eee;border:0;outline:0}
  </style>
  <input id=i autofocus spellcheck=false autocomplete=off autocorrect=off>
  <script>
  const i = document.getElementById('i');
  let log = [];
  let composing = false;
  const note = (text) => log.push(text);
  window.addEventListener('focus', () => note('win-focus'));
  window.addEventListener('blur', () => note('win-blur'));
  i.addEventListener('focus', () => note('in-focus'));
  i.addEventListener('blur', () => note('in-blur'));
  i.addEventListener('compositionstart', () => { composing = true; note('cstart'); });
  i.addEventListener('compositionupdate', (e) => note('cupdate:' + e.data));
  i.addEventListener('compositionend', (e) => { composing = false; note('cend:' + e.data); });
  i.addEventListener('beforeinput', (e) => note('before:' + e.inputType));
  i.addEventListener('input', (e) => note('input:' + e.inputType + ':' + (e.data ?? '') + ':' + e.isComposing));
  i.addEventListener('paste', () => note('paste'));
  i.addEventListener('keydown', (e) => note('kd:' + e.key + ':' + e.isComposing + ':' + e.keyCode));
  function state() {
    const now = JSON.stringify({
      v: i.value, s: i.selectionStart, e: i.selectionEnd,
      act: document.activeElement && document.activeElement.id,
      foc: document.hasFocus(), comp: composing, log,
    });
    log = [];
    return now;
  }
  </script>
  """

func onMain<T>(_ work: @escaping () -> T) -> T { DispatchQueue.main.sync(execute: work) }
func pause(_ seconds: Double) { usleep(UInt32(seconds * 1_000_000)) }

let app = NSApplication.shared
app.setActivationPolicy(.accessory)

// The launcher, and the history over it: 20 to the right and 72 down. As the
// panels of Hako are made (`panel/platform.rs`).
let screenHeight = NSScreen.screens.first?.frame.height ?? 768
let frameA = NSRect(x: 137, y: screenHeight - 192 - 60, width: 750, height: 60)
let frameB = NSRect(x: 157, y: screenHeight - 192 - 72 - 385, width: 750, height: 385)
let style: NSWindow.StyleMask = [.borderless, .nonactivatingPanel]
let a = KeyPanel(contentRect: frameA, styleMask: style, backing: .buffered, defer: false)
let b = KeyPanel(contentRect: frameB, styleMask: style, backing: .buffered, defer: false)
let webA = WKWebView(frame: NSRect(origin: .zero, size: frameA.size))
let webB = WKWebView(frame: NSRect(origin: .zero, size: frameB.size))
for (panel, web, name, above) in [(a, webA, "A", 2), (b, webB, "B", 3)] {
  panel.isReleasedWhenClosed = false
  panel.level = NSWindow.Level(rawValue: NSWindow.Level.floating.rawValue + above)
  panel.collectionBehavior = [.canJoinAllSpaces]
  panel.hidesOnDeactivate = false
  panel.canHide = false
  panel.animationBehavior = .none
  panel.hasShadow = true
  panel.title = name
  panel.contentView = web
  panel.makeFirstResponder(web)
  web.loadHTMLString(html, baseURL: nil)
  for (what, note) in [
    ("resigned", NSWindow.didResignKeyNotification), ("became", NSWindow.didBecomeKeyNotification),
  ] {
    _ = NotificationCenter.default.addObserver(forName: note, object: panel, queue: nil) { _ in
      say(
        "note: \(name) \(what) key; keyWindow=\(app.keyWindow?.title ?? "nil") A.key=\(a.isKeyWindow) B.key=\(b.isKeyWindow)"
      )
    }
  }
}

func js(_ web: WKWebView, _ code: String) -> String {
  let done = DispatchSemaphore(value: 0)
  var out = "?"
  DispatchQueue.main.async {
    web.evaluateJavaScript(code) { value, error in
      out = error.map { "ERROR \($0)" } ?? "\(value ?? "")"
      done.signal()
    }
  }
  return done.wait(timeout: .now() + 5) == .timedOut ? "no answer" : out
}

func windows(_ label: String) {
  let line = onMain { () -> String in
    let front = NSWorkspace.shared.frontmostApplication?.localizedName ?? "nil"
    return
      "A.vis=\(a.isVisible) A.key=\(a.isKeyWindow) B.vis=\(b.isVisible) B.key=\(b.isKeyWindow) keyWindow=\(app.keyWindow?.title ?? "nil") active=\(app.isActive) front=\(front)"
  }
  say("\(label): \(line)")
}

func report(_ label: String) {
  windows(label)
  say("\(label): A=\(js(webA, "state()"))")
  say("\(label): B=\(js(webB, "state()"))")
}

/// Presses a key by its code, as a keyboard does.
func key(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
  for down in [true, false] {
    let event = CGEvent(
      keyboardEventSource: CGEventSource(stateID: .hidSystemState), virtualKey: code, keyDown: down)
    event?.flags = flags
    event?.post(tap: .cghidEventTap)
    usleep(30_000)
  }
  usleep(60_000)
}

func keys(_ codes: [CGKeyCode]) {
  for code in codes { key(code) }
}

/// Types text whatever the keyboard layout is.
func type(_ text: String) {
  for unit in text.utf16 {
    var character = unit
    for down in [true, false] {
      let event = CGEvent(
        keyboardEventSource: CGEventSource(stateID: .hidSystemState), virtualKey: 0, keyDown: down)
      event?.flags = []
      event?.keyboardSetUnicodeString(stringLength: 1, unicodeString: &character)
      event?.post(tap: .cghidEventTap)
      usleep(30_000)
    }
  }
  usleep(100_000)
}

func setText(_ text: String) {
  onMain {
    let board = NSPasteboard.general
    board.clearContents()
    board.setString(text, forType: .string)
  }
}

func setImage() {
  onMain {
    let image = NSImage(size: NSSize(width: 8, height: 8))
    image.lockFocus()
    NSColor.red.setFill()
    NSBezierPath(rect: NSRect(x: 0, y: 0, width: 8, height: 8)).fill()
    image.unlockFocus()
    let board = NSPasteboard.general
    board.clearContents()
    board.writeObjects([image])
    say("types of an image: \(board.types?.map { $0.rawValue } ?? [])")
  }
}

func setFile() {
  onMain {
    let board = NSPasteboard.general
    board.clearContents()
    board.writeObjects([NSURL(fileURLWithPath: "/etc/hosts")])
    say("types of a file: \(board.types?.map { $0.rawValue } ?? [])")
  }
}

let pasteAction = Selector(("paste:"))
let undoAction = Selector(("undo:"))
let unmarkAction = Selector(("unmarkText"))

/// A paste as the Edit menu does it, to whatever has the keyboard.
func pasteByApp() {
  let sent = onMain { app.sendAction(pasteAction, to: nil, from: nil) }
  say("sendAction paste: \(sent)")
}

/// A paste the view is asked for itself.
func pasteBy(_ web: WKWebView) {
  onMain {
    if web.responds(to: pasteAction) {
      _ = web.perform(pasteAction, with: nil)
    } else {
      say("the view takes no paste:")
    }
  }
}

/// A picture of where the panels are, in the log.
func shot(_ label: String) {
  let path = NSTemporaryDirectory() + "probe-shot.jpg"
  let process = Process()
  process.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
  process.arguments = ["-x", "-t", "jpg", "-R", "127,182,790,200", path]
  do {
    try process.run()
  } catch {
    say("no picture for \(label): \(error.localizedDescription)")
    return
  }
  process.waitUntilExit()
  if let data = FileManager.default.contents(atPath: path) {
    print("=== picture \(label) \(data.base64EncodedString())")
  } else {
    say("no picture for \(label)")
  }
}

func currentInput() -> String {
  onMain { () -> String in
    let one = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
    return Unmanaged<CFString>.fromOpaque(TISGetInputSourceProperty(one, kTISPropertyInputSourceID))
      .takeUnretainedValue() as String
  }
}

func chooseInput(_ id: String) {
  let status = onMain { () -> String in
    let all =
      TISCreateInputSourceList([kTISPropertyInputSourceID as String: id] as CFDictionary, true)
      .takeRetainedValue() as! [TISInputSource]
    guard let one = all.first else { return "none" }
    return "enable \(TISEnableInputSource(one)) select \(TISSelectInputSource(one))"
  }
  usleep(700_000)
  say("input source \(id): \(status), now \(currentInput())")
}

/// Ends what an input method composes in the page, one way or another. On the
/// main thread.
func commit(_ web: WKWebView, _ how: String) {
  let unmarks = web.responds(to: unmarkAction)
  switch how {
  case "unmark":
    if unmarks { _ = web.perform(unmarkAction) }
  case "discard":
    web.inputContext?.discardMarkedText()
  case "both":
    if unmarks { _ = web.perform(unmarkAction) }
    web.inputContext?.discardMarkedText()
  default:
    break
  }
}

var hotkeyFired = 0
var onHotkey: (() -> Void)?

func registerHotkey() -> OSStatus {
  var spec = EventTypeSpec(
    eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
  let installed = InstallEventHandler(
    GetApplicationEventTarget(),
    { _, _, _ in
      hotkeyFired += 1
      say("the hotkey was heard")
      onHotkey?()
      return noErr
    }, 1, &spec, nil, nil)
  var ref: EventHotKeyRef?
  let id = EventHotKeyID(signature: OSType(0x6861_6b6f), id: 1)
  let registered = RegisterEventHotKey(
    UInt32(kVK_ANSI_V), UInt32(cmdKey | shiftKey), id, GetApplicationEventTarget(), 0, &ref)
  return installed != noErr ? installed : registered
}

func showB() { onMain { b.makeKeyAndOrderFront(nil) } }
func hideB(thenKey: Bool) {
  onMain {
    b.orderOut(nil)
    if thenKey { a.makeKey() }
  }
}

func core() {
  part("0 where it runs")
  say("macOS \(ProcessInfo.processInfo.operatingSystemVersionString)")
  say("may post keys: \(CGPreflightPostEventAccess()), input source: \(currentInput())")
  let takes = onMain {
    "paste: \(webA.responds(to: pasteAction)), unmarkText: \(webA.responds(to: unmarkAction)), input context: \(webA.inputContext != nil)"
  }
  say(takes)
  say(js(webA, "navigator.userAgent"))
  windows("0 start")

  part("1 the first panel shows and takes the keyboard")
  onMain { a.makeKeyAndOrderFront(nil) }
  pause(0.8)
  type("npm ")
  pause(0.3)
  report("1 typed 'npm '")

  part("2 the second panel takes the keyboard over it")
  onMain {
    b.makeKeyAndOrderFront(nil)
    say(
      "2 in the same turn: A.vis=\(a.isVisible) A.key=\(a.isKeyWindow) B.key=\(b.isKeyWindow) keyWindow=\(app.keyWindow?.title ?? "nil")"
    )
  }
  pause(0.5)
  report("2 after 500 ms")
  shot("2-caret-1")
  pause(0.55)
  shot("2-caret-2")

  part("3 keys go to the second panel")
  type("zo")
  pause(0.3)
  report("3 typed 'zo'")

  part("4 the second panel hides")
  onMain {
    b.orderOut(nil)
    say(
      "4 in the same turn: A.vis=\(a.isVisible) A.key=\(a.isKeyWindow) B.key=\(b.isKeyWindow) keyWindow=\(app.keyWindow?.title ?? "nil")"
    )
  }
  pause(0.4)
  windows("4 after 400 ms")
  if !onMain({ a.isKeyWindow }) {
    onMain { a.makeKey() }
    pause(0.3)
    windows("4 after makeKey")
  }
  report("4 back")
  type("x")
  pause(0.3)
  report("4 typed 'x'")

  part("5 a paste into the first panel")
  setText("zod")
  pasteByApp()
  pause(0.3)
  report("5 pasted 'zod' at the caret")

  _ = js(webA, "i.setSelectionRange(4, i.value.length); 0")
  setText("react")
  pasteBy(webA)
  pause(0.3)
  report("5 pasted 'react' over a selection, by the view itself")

  let undone = onMain { app.sendAction(undoAction, to: nil, from: nil) }
  pause(0.3)
  report("5 undone (\(undone))")

  _ = js(webA, "i.setSelectionRange(i.value.length, i.value.length); 0")
  setText("a\nb\r\nc\n")
  pasteByApp()
  pause(0.3)
  report("5 pasted three lines")

  setImage()
  pasteByApp()
  pause(0.3)
  report("5 pasted an image")

  setFile()
  pasteByApp()
  pause(0.3)
  report("5 pasted a file")

  part("6 a paste into the first panel while the second has the keyboard")
  _ = js(webA, "i.value = 'npm '; i.setSelectionRange(4, 4); 0")
  showB()
  pause(0.4)
  setText("late")
  pasteBy(webA)
  pause(0.3)
  report("6 pasted 'late' without the keyboard")

  part("7 a selection in the first panel under the second")
  hideB(thenKey: true)
  pause(0.3)
  _ = js(webA, "i.value = 'npm zod'; i.setSelectionRange(4, 7); 0")
  pause(0.2)
  shot("7-selection-with-the-keyboard")
  showB()
  pause(0.5)
  shot("7-selection-under")
  report("7 under")
  hideB(thenKey: true)
  pause(0.3)
  report("7 back")
}

func inputMethod() {
  part("8 an input method")
  let before = currentInput()
  chooseInput("com.apple.inputmethod.Kotoeri.RomajiTyping")
  chooseInput("com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese")
  pause(1.5)
  say("8 hotkey registered: \(onMain { registerHotkey() })")

  func reset() {
    _ = js(webA, "i.value = ''; i.focus(); 0")
    _ = js(webB, "i.value = ''; 0")
    _ = js(webA, "state()")
    _ = js(webB, "state()")
  }
  reset()

  // n i h o n, and k a.
  let nihon: [CGKeyCode] = [45, 34, 4, 31, 45]
  let ka: [CGKeyCode] = [40, 0]

  for how in ["none", "unmark", "discard", "both", "blur", "hotkey"] {
    part("8 \(how)")
    keys(nihon)
    pause(how == "none" ? 1.5 : 0.5)
    say("8 \(how) composing: A=\(js(webA, "state()"))")
    switch how {
    case "blur":
      _ = js(webA, "i.blur(); i.focus(); 0")
      pause(0.3)
      say("8 \(how) ended: A=\(js(webA, "state()"))")
      showB()
    case "hotkey":
      let fired = hotkeyFired
      onMain {
        onHotkey = {
          commit(webA, "both")
          b.makeKeyAndOrderFront(nil)
        }
      }
      key(9, [.maskCommand, .maskShift])
      pause(0.3)
      onMain { onHotkey = nil }
      say("8 \(how) heard: \(hotkeyFired - fired)")
      if !onMain({ b.isKeyWindow }) { showB() }
    default:
      onMain { commit(webA, how) }
      pause(0.3)
      say("8 \(how) ended: A=\(js(webA, "state()"))")
      showB()
    }
    pause(0.5)
    report("8 \(how) the second panel has the keyboard")
    keys(ka)
    pause(0.4)
    report("8 \(how) typed 'ka'")
    key(36)
    pause(0.3)
    report("8 \(how) pressed Return")
    hideB(thenKey: true)
    pause(0.4)
    report("8 \(how) back")
    setText("X")
    pasteByApp()
    pause(0.3)
    report("8 \(how) pasted 'X'")
    key(36)
    pause(0.3)
    report("8 \(how) pressed Return")
    reset()
  }
  chooseInput(before)
}

Thread {
  // Until both pages are there.
  for _ in 0..<50 {
    usleep(100_000)
    if js(webA, "typeof state") == "function" && js(webB, "typeof state") == "function" { break }
  }
  core()
  inputMethod()
  part("end")
  exit(0)
}.start()
DispatchQueue.main.asyncAfter(deadline: .now() + 200) {
  say("too long")
  exit(1)
}
app.run()
