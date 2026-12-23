import CoreGraphics
import Foundation
import HakoDriver
import Testing

private func folder() -> URL {
  URL(filePath: ProcessInfo.processInfo.environment["LOOKS"]!)
}

private func openActions(_ hako: Hako, _ typed: String) async throws {
  try await Keyboard.type(typed)
  try await waitView(hako, "\(typed) is listed") { $0.input == typed && $0.drawn >= 1 }
  try await Keyboard.press(.k, .maskCommand)
  try await wait(for: "the actions are there", in: hako) {
    Accessibility.actions(in: hako) != nil
  }
}

extension Checks {
  /// Pictures of the actions, not a check.
  @Suite struct ActionsPictures {
    @Test(arguments: [MacLook(.light, .white), MacLook(.dark, .black)])
    func actions(_ look: MacLook) async throws {
      let before = { try await TextEdit.typeInEmptyDocument("1") }
      try await withHako(japanese, look: look, before: before) { hako in
        _ = try await showAgain(hako)
        // One app alone, several in the list, and none that can be quit.
        for (name, typed) in [("runs", "textedit"), ("list", "e"), ("none", "calculator")] {
          try await openActions(hako, typed)
          try await Task.sleep(for: .seconds(1))
          let actions = Accessibility.actions(in: hako) ?? []
          say("PROBE \(name) \(look.mode): \(actions)")
          try Screen.shootAll(to: folder().appending(path: "\(name)-\(look.mode).png"))
          try await Keyboard.press(.escape)
          try await Keyboard.press(.escape)
          try await Launcher.waitHidden(hako, "hidden")
          try await Keyboard.optionSpace()
          try await Launcher.waitShown(hako, "shown")
        }
      }
    }

    /// Whether an app that is not in front comes there to ask about what is not saved.
    @Test func unsavedBehind() async throws {
      let before = {
        try await TextEdit.typeInEmptyDocument("1")
        // One that is in no file yet, which TextEdit asks about.
        try await Keyboard.press(.n, .maskCommand)
        try await Task.sleep(for: .seconds(2))
        try await Keyboard.type("not saved")
        try await Task.sleep(for: .seconds(1))
        try Desktop.activateFinder()
        try await Task.sleep(for: .seconds(1))
      }
      try await withHako(japanese, before: before) { hako in
        _ = try await showAgain(hako)
        let front = try Desktop.frontmostApp()
        say("PROBE before: front \(front)")
        try Screen.shootAll(to: folder().appending(path: "unsaved-0.png"))
        try await openActions(hako, "textedit")
        try await Keyboard.press(.enter)
        for second in 1...4 {
          try await Task.sleep(for: .seconds(1))
          let front = (try? Desktop.frontmostApp()) ?? "unknown"
          let windows = ScreenWindow.onScreen().filter { $0.layer == 0 }
            .map { "\($0.owner) \"\($0.title)\" \(Int($0.frame.width))x\(Int($0.frame.height))" }
          say("PROBE \(second) s: front \(front), TextEdit \(TextEdit.process() ?? 0), \(windows)")
        }
        try Screen.shootAll(to: folder().appending(path: "unsaved-4.png"))
        _ = try? run("/usr/bin/killall", ["-9", "TextEdit"])
      }
    }
  }
}
