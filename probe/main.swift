// A probe, not for merge: how editors for the web take Japanese in WebKit.
import AppKit
import Carbon
import WebKit

setvbuf(stdout, nil, _IOLBF, 0)
let folder = CommandLine.arguments[1]
let began = Date()
let codes: [Character: CGKeyCode] = ["a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "n": 45, "m": 46, "/": 44, " ": 49, "\n": 36, "\t": 48, "<": 51, "!": 53]
func press(_ key: CGKeyCode, _ flags: CGEventFlags = []) {
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: CGEventSource(stateID: .hidSystemState), virtualKey: key, keyDown: down)!
    event.flags = flags
    event.post(tap: .cghidEventTap)
    usleep(25_000)
  }
  usleep(70_000)
}
func type(_ text: String) { for char in text { press(codes[char]!); if " \n\t<!".contains(char) { usleep(300_000) } }; usleep(200_000) }
func onMain<T>(_ work: @escaping () -> T) -> T { DispatchQueue.main.sync(execute: work) }
func js(_ code: String) -> String {
  let done = DispatchSemaphore(value: 0); var out = "?"
  DispatchQueue.main.async { web.evaluateJavaScript(code) { value, error in out = error.map { "ERROR \($0)" } ?? "\(value ?? "")"; done.signal() } }
  return done.wait(timeout: .now() + 5) == .timedOut ? "no answer" : out
}
func say(_ what: String) { print("[\(String(format: "%5.1f", Date().timeIntervalSince(began)))] \(what)") }
func state(_ what: String) { say("  \(what): \(js("probe.state()"))") }
var shots = 0
func shoot(_ name: String) {
  shots += 1
  let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
  p.arguments = ["-x", "-t", "jpg", "-R", "40,60,800,420", String(format: "%@/%02d-%@.jpg", folder, shots, name)]
  try? p.run(); p.waitUntilExit()
}
func source(_ id: String) {
  let status = onMain { () -> String in
    let all = TISCreateInputSourceList([kTISPropertyInputSourceID as String: id] as CFDictionary, true).takeRetainedValue() as! [TISInputSource]
    guard let one = all.first else { return "none" }
    return "enable \(TISEnableInputSource(one)) select \(TISSelectInputSource(one))"
  }
  usleep(700_000)
  let now = onMain { () -> String in
    let one = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
    return Unmanaged<CFString>.fromOpaque(TISGetInputSourceProperty(one, kTISPropertyInputSourceID)).takeUnretainedValue() as String
  }
  say("input source \(id): \(status), now \(now)")
}
let japanese = "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese"
let abc = "com.apple.keylayout.ABC"

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let menu = NSMenu(), item = NSMenuItem(), edit = NSMenu(title: "Edit")
edit.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
item.submenu = edit; menu.addItem(item); app.mainMenu = menu
let window = NSWindow(contentRect: NSRect(x: 60, y: 300, width: 760, height: 300), styleMask: [.titled], backing: .buffered, defer: false)
let web = WKWebView(frame: window.contentView!.bounds)
window.contentView = web
web.loadHTMLString(try! String(contentsOfFile: CommandLine.arguments[2], encoding: .utf8), baseURL: nil)
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(web)
app.activate(ignoringOtherApps: true)

func set(_ parts: String, _ caret: Int) { _ = js("probe.set(\(parts), \(caret))"); usleep(250_000) }

func editor(_ name: String) {
  say("=== \(name)")
  _ = js("probe.open('\(name)')")
  source(japanese)
  set("[]", 0)
  type("nihongo"); state("typed nihongo"); shoot("\(name)-typed")
  type(" "); state("space"); type(" "); state("space again"); shoot("\(name)-candidates")
  type("\n"); state("Enter that ends the composition")
  type("\n"); state("Enter that sends")
  for (what, parts, caret) in [("before a mark", "['前','@','後']", 1), ("after a mark", "['前','@','後']", 2), ("before one that begins", "['@']", 0), ("after one that ends", "['@']", 1), ("between two", "['@','@']", 1)] {
    set(parts, caret)
    type("neko"); state("\(what), typed neko"); if what == "between two" { shoot("\(name)-between") }
    type(" \n"); state("\(what), Space and Enter")
    type("inu\n"); state("\(what), then inu and Enter")
    press(6, .maskCommand); usleep(300_000); state("\(what), Command+Z")
  }
  set("['前','@']", 2)
  type("ka<"); state("after a mark, ka and Backspace"); type("<"); state("Backspace once more, which ends it if it was か")
  type("<"); state("and once more")
  set("['前','@','後']", 1)
  type("ka!!"); state("before a mark, ka and Esc twice")
  set("['前','@','後']", 2); type("<"); state("Backspace after a mark, not composing")
  set("['文']", 1)
  type("nihon\t"); state("Tab while composing"); shoot("\(name)-tab"); type("\n"); state("then Enter"); type("\t"); state("Tab after that")
  set("[]", 0)
  type("/"); state("the key of the slash, in Japanese"); type("\n"); state("then Enter")
  set("[]", 0)
  type("ka/"); state("ka and the slash"); type("\n"); state("then Enter")
  source(abc)
  set("[]", 0); type("/co"); state("/co, not in Japanese"); type("\t"); state("Tab")
}

Thread {
  usleep(2_000_000)
  say("frontmost \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?"), trusted \(AXIsProcessTrusted()), \(js("navigator.userAgent"))")
  _ = onMain {
    for id in ["com.apple.inputmethod.Kotoeri.RomajiTyping"] {
      for one in TISCreateInputSourceList([kTISPropertyInputSourceID as String: id] as CFDictionary, true).takeRetainedValue() as! [TISInputSource] { say("enable \(id): \(TISEnableInputSource(one))") }
    }
  }
  _ = js("probe.open('proseMirror')")
  source(japanese)
  set("['前','@','後']", 2); shoot("caret-after-mark"); set("['前','@']", 2); shoot("caret-at-the-end")
  set("['前','@','後']", 2); type("nihongo"); shoot("typed"); type("  "); shoot("candidates"); press(53); press(53); press(53)
  set("['@','@']", 1); type("neko"); shoot("between-two"); press(53); press(53); press(53)
  set("[]", 0)
  type("neko\n"); state("neko and Enter"); type("\n"); state("Enter alone"); type("\n"); state("Enter alone again")
  type("neko \n\n"); state("neko, Space, Enter, Enter"); type("\n"); state("Enter alone"); press(6, .maskCommand); usleep(300_000); state("Command+Z")
  say("=== name")
  _ = js("probe.open('name')")
  set("['\(String(repeating: "あ", count: 39))']", 0)
  type("nihongo"); state("39 and nihongo"); type("\n"); state("Enter"); type("neko\n"); state("neko and Enter at 40"); shoot("name")
  say("done"); exit(0)
}.start()
DispatchQueue.main.asyncAfter(deadline: .now() + 240) { say("too long"); exit(1) }
app.run()
