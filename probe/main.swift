// A probe, not for merge: whether macOS asks the user when an app reads the files on the
// clipboard itself, right after they were pasted in a web page of the app.
import AppKit
import WebKit

setvbuf(stdout, nil, _IOLBF, 0)
let args = Array(CommandLine.arguments.dropFirst())

func windows() -> String {
  let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]
  let names = (list ?? []).compactMap { window -> String? in
    guard let owner = window[kCGWindowOwnerName as String] as? String,
      let layer = window[kCGWindowLayer as String] as? Int
    else { return nil }
    return "\(owner)/\(layer)"
  }
  return names.joined(separator: " ")
}

final class App: NSObject, NSApplicationDelegate, WKScriptMessageHandler {
  let mode: String
  let log: FileHandle
  var window: NSWindow!
  var page: WKWebView!

  init(mode: String, log: String) {
    self.mode = mode
    FileManager.default.createFile(atPath: log, contents: nil)
    self.log = FileHandle(forWritingAtPath: log)!
  }

  func say(_ text: String) {
    let at = String(format: "%.2f", ProcessInfo.processInfo.systemUptime)
    log.write(Data("\(at) \(text)\n".utf8))
  }

  func behavior() -> String {
    ["default", "ask", "alwaysAllow", "alwaysDeny"][
      safe: NSPasteboard.general.accessBehavior.rawValue] ?? "?"
  }

  func read(_ why: String) {
    say(why)
    say("\(why): reading, access \(behavior())")
    let start = Date()
    let urls = NSPasteboard.general.pasteboardItems?.compactMap { $0.string(forType: .fileURL) }
    let took = Int(Date().timeIntervalSince(start) * 1000)
    say("\(why): read \(urls ?? []) in \(took) ms, access \(behavior())")
  }

  func applicationDidFinishLaunching(_: Notification) {
    let menu = NSMenu()
    let first = NSMenuItem()
    first.submenu = NSMenu(title: "App")
    menu.addItem(first)
    let edit = NSMenuItem()
    edit.submenu = NSMenu(title: "Edit")
    let paste =
      mode == "menu"
      ? NSMenuItem(title: "Paste", action: #selector(own), keyEquivalent: "v")
      : NSMenuItem(title: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
    if mode == "menu" { paste.target = self }
    edit.submenu!.addItem(paste)
    menu.addItem(edit)
    NSApp.mainMenu = menu

    let settings = WKWebViewConfiguration()
    settings.userContentController.add(self, name: "pasted")
    settings.userContentController.add(self, name: "ready")
    window = NSWindow(
      contentRect: NSRect(x: 200, y: 200, width: 400, height: 200), styleMask: [.titled],
      backing: .buffered, defer: false)
    window.title = mode
    page = WKWebView(frame: .zero, configuration: settings)
    window.contentView = page
    window.makeKeyAndOrderFront(nil)
    window.makeFirstResponder(page)
    NSApp.activate(ignoringOtherApps: true)
    let wait = mode == "late" ? 1000 : 0
    page.loadHTMLString(
      """
      <div id=a contenteditable style="height:100px">x</div><script>
      a.focus();
      requestAnimationFrame(() => webkit.messageHandlers.ready.postMessage(""));
      a.addEventListener("paste", (event) => {
        event.preventDefault();
        const seen = [...event.clipboardData.types].join() + " files " + event.clipboardData.files.length;
        setTimeout(() => webkit.messageHandlers.pasted.postMessage(seen), \(wait));
      });
      </script>
      """, baseURL: nil)
    say("start, access \(behavior())")
    if mode == "timer" {
      DispatchQueue.main.asyncAfter(deadline: .now() + 2) { self.read("nobody pasted") }
    }
  }

  @objc func own() {
    read("own menu item")
    page.window!.makeFirstResponder(page)
    NSApp.sendAction(#selector(NSText.paste(_:)), to: nil, from: self)
    say("own menu item: gave it to the page")
  }

  func userContentController(_: WKUserContentController, didReceive message: WKScriptMessage) {
    if message.name == "ready" { return say("the page is ready") }
    say("the page saw: \(message.body)")
    read("after the paste of the page")
  }
}

extension Array {
  subscript(safe index: Int) -> Element? { indices.contains(index) ? self[index] : nil }
}

switch args.first {
case "copy":
  NSPasteboard.general.clearContents()
  let urls = args.dropFirst().map { URL(fileURLWithPath: $0) as NSURL }
  print("copied: \(NSPasteboard.general.writeObjects(urls)), access here \(NSPasteboard.general.accessBehavior.rawValue)")
  sleep(1)
case "key":
  // ⌘V, Escape or Return.
  let isPaste = args[1] == "paste"
  let other: CGKeyCode = args[1] == "return" ? 36 : 53
  let source = CGEventSource(stateID: .hidSystemState)
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: source, virtualKey: isPaste ? 9 : other, keyDown: down)!
    event.flags = isPaste ? .maskCommand : []
    event.post(tap: .cghidEventTap)
    usleep(60_000)
  }
case "windows":
  print("in front: \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?"); \(windows())")
default:
  let app = App(mode: args[0], log: args[1])
  NSApplication.shared.setActivationPolicy(.regular)
  NSApplication.shared.delegate = app
  NSApplication.shared.run()
}
