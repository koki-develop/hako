import ApplicationServices
import Foundation
import HakoDriver
import Testing

/// What the keyboard works on in Hako, with the error when macOS gives nothing.
private func focused(_ hako: Hako) -> String {
  let app = AXUIElementCreateApplication(hako.pid)
  var value: AnyObject?
  let error = AXUIElementCopyAttributeValue(app, "AXFocusedUIElement" as CFString, &value)
  guard error == .success, let value else { return "nothing(\(error.rawValue))" }
  let element = value as! AXUIElement
  func text(_ name: String) -> String {
    var held: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &held) == .success
      ? held as? String ?? "" : ""
  }
  let words = ["AXTitle", "AXValue", "AXDescription"].map(text).first { !$0.isEmpty } ?? ""
  return "\(text("AXRole")):\(words)"
}

/// Follows it for as long, and gives each change with when it was seen.
private func follow(_ hako: Hako, for duration: Duration, until end: String? = nil) async throws
  -> String
{
  let clock = ContinuousClock()
  let start = clock.now
  var seen: [String] = []
  var last = ""
  while clock.now - start < duration {
    let now = focused(hako)
    if now != last {
      let ms = (clock.now - start) / .milliseconds(1)
      seen.append("\(Int(ms))ms \(now)")
      last = now
    }
    if let end, now.hasSuffix(end) { break }
    try await Task.sleep(for: .milliseconds(5))
  }
  return seen.joined(separator: " > ")
}

/// Presses Tab at once.
private func tabNow() {
  let source = CGEventSource(stateID: .hidSystemState)
  for down in [true, false] {
    CGEvent(keyboardEventSource: source, virtualKey: 48, keyDown: down)?.post(
      tap: .cghidEventTap)
    usleep(30_000)
  }
}

@Suite(.serialized) struct FocusProbe {
  /// Tab pressed while macOS says that the keyboard works on nothing.
  @Test func tabAtOnce() async throws {
    for round in 1...18 {
      do {
        try await withHakoOverTextEdit(japanese) { hako in
          try await Keyboard.optionSpace()
          try await Launcher.waitShown(hako, "the launcher shows")
          try await Keyboard.press(.comma, .maskCommand)
          while try
            !(SettingsWindow.isInFront(hako)
            && SettingsWindow.launchAtLogin(in: hako) != nil
            && Desktop.frontmostApp() == "hako")
          {}
          let before = focused(hako)
          tabNow()
          let after = try await follow(hako, for: .seconds(4))
          say("PROBE \(round) before Tab: \(before), after: \(after)")
        }
      } catch {
        say("PROBE \(round) failed: \(error)")
      }
    }
  }
}
