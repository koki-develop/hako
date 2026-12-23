import AppKit
import ApplicationServices
import Foundation
import HakoDriver
import Testing

// PROBE, not for merge (DEV-508).
private func mark(_ what: String) {
  let front = NSWorkspace.shared.frontmostApplication?.localizedName ?? "-"
  say("\(Date().timeIntervalSince1970) >>> \(what) [front: \(front)]")
}

/// Hears what Hako tells assistive technology, on a thread of its own.
private func hear(_ pid: pid_t) {
  Thread.detachNewThread {
    var observer: AXObserver?
    let made = AXObserverCreateWithInfoCallback(
      pid, { _, element, name, info, _ in
        var role: AnyObject?
        AXUIElementCopyAttributeValue(element, "AXRole" as CFString, &role)
        let more = (info as NSDictionary).allKeys.map { "\($0)" }.sorted().joined(separator: ",")
        let text = (info as NSDictionary)["AXAnnouncementKey"] ?? ""
        say("\(Date().timeIntervalSince1970)   AX: \(name) on \(role ?? "-" as NSString) \(text) {\(more)}")
      }, &observer)
    guard let observer else { return say("no observer: \(made.rawValue)") }
    let app = AXUIElementCreateApplication(pid)
    for name in [
      "AXAnnouncementRequested", "AXLiveRegionChanged", "AXLiveRegionCreated",
      "AXFocusedUIElementChanged", "AXSelectedChildrenChanged", "AXExpandedChanged",
      "AXApplicationActivated", "AXFocusedWindowChanged",
    ] {
      var added = AXObserverAddNotification(observer, app, name as CFString, nil)
      // The app may be too busy to answer for a moment.
      for _ in 0..<20 where added != .success {
        usleep(300_000)
        added = AXObserverAddNotification(observer, app, name as CFString, nil)
      }
      if added != .success { say("cannot hear \(name): \(added.rawValue)") }
    }
    CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer), .defaultMode)
    CFRunLoopRun()
  }
}

extension Checks {
  @Suite struct Probe {
    @Test("what VoiceOver says", arguments: [6, 1, 0, 2, 3, 5, 7])
    func says(way: Int) async throws {
      try await withHako(japanese + ["--probe-way=\(way)"]) { hako in
        _ = try await showAgain(hako)
        hear(hako.pid)
        for opening in 1...2 {
          let name = "way \(way) opening \(opening)"
          try await pause(.seconds(2))
          try await Keyboard.type("s")
          try await pause(.seconds(3))
          mark("\(name): from candidates to nothing")
          try await Keyboard.type("zz")
          try await pause(.seconds(4))
          mark("\(name): one more letter, still nothing")
          try await Keyboard.type("z")
          try await pause(.seconds(4))
          mark("\(name): back to candidates")
          for _ in 1...3 { try await Keyboard.press(.delete) }
          try await pause(.seconds(3))
          mark("\(name): nothing, and candidates again before it is said")
          try await Keyboard.type("zz")
          try await pause(.milliseconds(500))
          for _ in 1...2 { try await Keyboard.press(.delete) }
          try await pause(.seconds(4))
          mark("\(name): end")
          try await Keyboard.press(.escape)
          try await pause(.seconds(2))
          try await Keyboard.optionSpace()
        }
      }
    }
  }
}
