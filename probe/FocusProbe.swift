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

@Suite(.serialized) struct FocusProbe {
  @Test func follows() async throws {
    let clock = ContinuousClock()
    let end = clock.now + .seconds(15 * 60)
    var round = 0
    while clock.now < end {
      round += 1
      do {
        try await withHakoOverTextEdit(japanese) { hako in
          for opening in 1...2 {
            try await Keyboard.optionSpace()
            try await Launcher.waitShown(hako, "the launcher shows")
            try await Keyboard.press(.comma, .maskCommand)
            // Every other round looks without a pause, to read as
            // early as the check can.
            let tight = round % 2 == 0
            if tight {
              while try
                !(SettingsWindow.isInFront(hako)
                && SettingsWindow.launchAtLogin(in: hako) != nil
                && Desktop.frontmostApp() == "hako")
              {}
            } else {
              try await SettingsWindow.waitInFront(hako, "the settings show")
              try await Launcher.waitHidden(hako, "the launcher is hidden")
            }
            let page = try await follow(hako, for: .seconds(4))
            say("PROBE \(round).\(opening) \(tight ? "tight" : "as the check") page: \(page)")
            for name in ["一般", "GitHub", "ログイン時に起動"] {
              try await Keyboard.press(.tab)
              let tab = try await follow(hako, for: .seconds(3), until: name)
              say("PROBE \(round).\(opening) tab: \(tab)")
            }
            try await Keyboard.press(.w, .maskCommand)
            try await SettingsWindow.waitClosed(hako, "the settings close")
          }
        }
      } catch {
        say("PROBE \(round) failed: \(error)")
      }
    }
  }
}
