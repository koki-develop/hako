// A probe, not for merge: the row of the Bots while the AI features are off, and on.
import Foundation
import HakoDriver
import Testing

extension Checks {
    @Suite struct Shots {
        @Test func rowOfTheBots() async throws {
            for (on, row) in [(false, "Bots Hako 有効化が必要"), (true, "Bots Hako")] {
                defer { try? AiFeatures.forget() }
                let start: () async throws -> Void = { try AiFeatures.write(on: on) }
                try await withHako(japanese + ["--login"], before: start) { hako in
                    try await Record.wait(
                        for: "Hako listens for Option+Space", in: hako,
                        lines: "registered the global hotkeys")
                    for mode in [MacLook.Mode.light, .dark] {
                        try await Appearance.setMode(mode)
                        try await showLauncher(hako)
                        try await Keyboard.type("hako bots")
                        try await waitView(hako, "the launcher finds the Bots") {
                            $0.input == "hako bots" && $0.selected == row
                        }
                        try await Task.sleep(for: .seconds(1))
                        let file = FileManager.default.temporaryDirectory.appending(path: "row.png")
                        try Screen.shoot(
                            window: try #require(Launcher.window(of: hako)).id, to: file)
                        let png = try Data(contentsOf: file).base64EncodedString()
                        print("PNG \(on ? "on" : "off")-\(mode.rawValue) \(png)")
                        try await Keyboard.press(.escape)
                        try await Keyboard.press(.escape)
                        try await Launcher.waitHidden(hako, "the launcher hides")
                    }
                }
            }
        }
    }
}
