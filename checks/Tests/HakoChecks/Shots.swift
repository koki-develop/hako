// A probe, not for merge: the item that looks for an update, light and dark.
import Foundation
import HakoDriver
import Testing

extension Checks {
    @Suite struct Shots {
        @Test func updates() async throws {
            try await withHako(japanese + ["--login"]) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                for mode in [MacLook.Mode.light, .dark] {
                    try await Appearance.setMode(mode)
                    for (typed, first) in [
                        ("アップデート", "アップデートを確認 Hako"), ("update", nil), ("hako", "設定 Hako"),
                    ] as [(String, String?)] {
                        try await showLauncher(hako)
                        try await Keyboard.paste(typed, into: hako)
                        try await waitView(hako, "the launcher answers") {
                            $0.input == typed && (first == nil || $0.selected == first)
                        }
                        try await Task.sleep(for: .seconds(1))
                        print("TEXTS \(typed) \(Accessibility.texts(in: hako))")
                        let file = FileManager.default.temporaryDirectory.appending(path: "row.png")
                        try Screen.shoot(
                            window: try #require(Launcher.window(of: hako)).id, to: file)
                        let png = try Data(contentsOf: file).base64EncodedString()
                        print("PNG \(typed)-\(mode.rawValue) \(png)")
                        try await Keyboard.press(.escape)
                        try await Keyboard.press(.escape)
                        try await Launcher.waitHidden(hako, "the launcher hides")
                    }
                }
            }
        }
    }
}
