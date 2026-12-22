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

/// Presses Tab at once, without the Command of the press before it.
private func tabNow() {
  let source = CGEventSource(stateID: .hidSystemState)
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: source, virtualKey: 48, keyDown: down)
    event?.flags = []
    event?.post(tap: .cghidEventTap)
    usleep(30_000)
  }
}

@Suite(.serialized) struct FocusProbe {
  /// Where Tab goes when it is pressed as the settings show, once assistive
  /// technology reads that the page has the keyboard, and a second later.
  @Test func tabAtOnce() async throws {
    for round in 0..<21 {
      let moment = ["as they show", "once the page is read", "a second later"][round % 3]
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
          if round % 3 > 0 {
            _ = try await follow(hako, for: .seconds(4), until: "Hako の設定")
          }
          if round % 3 > 1 { try await Task.sleep(for: .seconds(1)) }
          let before = focused(hako)
          tabNow()
          let after = try await follow(hako, for: .seconds(3))
          say(
            "PROBE \(round) \(moment), before Tab: \(before), after: \(after),"
              + " in front: \(try Desktop.frontmostApp())")
        }
      } catch {
        say("PROBE \(round) \(moment) failed: \(error)")
      }
    }
  }
}
