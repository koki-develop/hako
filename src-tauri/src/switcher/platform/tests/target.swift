// An app for the tests to switch to. It does what the lines on its standard input say,
// each the name of a deed and that of a window, and writes a line for what came of it.

import AppKit

final class Target: NSObject, NSApplicationDelegate, NSWindowDelegate {
  private var windows: [String: NSWindow] = [:]

  func applicationDidFinishLaunching(_: Notification) {
    Thread.detachNewThread {
      while let line = readLine() {
        let words = line.split(separator: " ").map(String.init)
        DispatchQueue.main.async { self.obey(words[0], words[1]) }
      }
      // The test is over.
      exit(0)
    }
  }

  func applicationDidBecomeActive(_: Notification) {
    if let window = NSApp.keyWindow { write("in", window) }
  }
  func windowDidBecomeKey(_ note: Notification) {
    if NSApp.isActive { write("in", note.object) }
  }
  func windowDidMiniaturize(_ note: Notification) { write("docked", note.object) }
  func windowDidEnterFullScreen(_ note: Notification) { write("filled", note.object) }
  func applicationDidHide(_: Notification) { write("hidden", nil) }

  private func obey(_ deed: String, _ title: String) {
    let window = windows[title]
    switch deed {
    case "open": open(title)
    case "dock": window?.miniaturize(nil)
    case "fill": window?.toggleFullScreen(nil)
    case "put-away":
      window?.orderOut(nil)
      write("put-away", window)
    case "hide": NSApp.hide(nil)
    default: fatalError("no deed \(deed)")
    }
  }

  private func open(_ title: String) {
    let place = NSRect(x: 80 + 60 * windows.count, y: 120, width: 700, height: 450)
    let window = NSWindow(
      contentRect: place, styleMask: [.titled, .closable, .miniaturizable, .resizable],
      backing: .buffered, defer: false)
    window.title = title
    window.isReleasedWhenClosed = false
    window.collectionBehavior = .fullScreenPrimary
    window.delegate = self
    window.contentView?.wantsLayer = true
    window.contentView?.layer?.backgroundColor = CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)
    windows[title] = window
    // Without bringing the app to the front.
    window.orderFrontRegardless()
    write("open", window)
  }

  private func write(_ what: String, _ window: Any?) {
    let window = window as? NSWindow
    print(what, window?.title ?? "-", window?.windowNumber ?? 0)
    fflush(stdout)
  }
}

let app = NSApplication.shared
let target = Target()
app.delegate = target
app.setActivationPolicy(.regular)
app.run()
