import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
  /// Pictures of the actions, not a check.
  @Suite struct ActionsPictures {
    @Test(arguments: [MacLook(.light, .white), MacLook(.dark, .black)])
    func actions(_ look: MacLook) async throws {
      let folder = URL(filePath: ProcessInfo.processInfo.environment["LOOKS"]!)
      let before = { try await TextEdit.typeInEmptyDocument("1") }
      try await withHako(japanese, look: look, before: before) { hako in
        _ = try await showAgain(hako)
        for (name, typed) in [("runs", "textedit"), ("none", "calculator")] {
          try await Keyboard.type(typed)
          try await waitView(hako, "\(typed) is listed") { $0.input == typed && $0.drawn >= 1 }
          try await Keyboard.press(.k, .maskCommand)
          try await wait(for: "the actions are there", in: hako) {
            Accessibility.actions(in: hako) != nil
          }
          try await Task.sleep(for: .seconds(1))
          try Screen.shootAll(
            to: folder.appending(path: "actions-\(name)-\(look.mode).png"))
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
      let folder = URL(filePath: ProcessInfo.processInfo.environment["LOOKS"]!)
      try await withHako(japanese) { hako in
        _ = try await showAgain(hako)
        try await Keyboard.optionSpace()
        try await Launcher.waitHidden(hako, "hidden")
        try run(
          "/usr/bin/osascript",
          [
            "-e",
            "tell application \"TextEdit\" to make new document with properties {text:\"not saved\"}",
            "-e", "tell application \"TextEdit\" to activate", "-e", "delay 2",
            "-e", "tell application \"Finder\" to activate", "-e", "delay 2",
          ])
        try await Keyboard.optionSpace()
        try await Launcher.waitShown(hako, "shown")
        try await Keyboard.type("textedit")
        try await waitView(hako, "textedit is listed") { $0.input == "textedit" }
        try await Keyboard.press(.k, .maskCommand)
        try await wait(for: "the actions are there", in: hako) {
          Accessibility.actions(in: hako) != nil
        }
        try await Keyboard.press(.enter)
        for second in 1...4 {
          try await Task.sleep(for: .seconds(1))
          let front = try run("/usr/bin/osascript", ["-e", "tell application \"System Events\" to get name of first process whose frontmost is true"])
          say("PROBE \(second) s: front \(front), TextEdit runs: \(TextEdit.process() != nil)")
        }
        try Screen.shootAll(to: folder.appending(path: "unsaved-behind.png"))
        _ = try? run("/usr/bin/killall", ["-9", "TextEdit"])
      }
    }
  }
}
