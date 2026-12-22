import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    @Suite struct ViewerProbe {
        @Test("a click on the emoji picker") func click() async throws {
            try await withHako(["--login"]) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await TextEdit.typeInEmptyDocument("1")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type("abc")
                try await Keyboard.press(.space, [.maskControl, .maskCommand])
                func viewer() -> ScreenWindow? {
                    ScreenWindow.onScreen().first { $0.owner == "Emoji & Symbols" }
                }
                try await wait(for: "the emoji picker shows", in: hako) { viewer() != nil }
                try await Task.sleep(for: .seconds(1))
                say("PROBE before the click:\n\(Evidence.onScreenWindows())")
                guard let frame = viewer()?.frame else { return }
                try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
                try await Task.sleep(for: .seconds(2))
                say("PROBE after the click:\n\(Evidence.onScreenWindows())")
                say("PROBE launcher windows: \(Launcher.windows(of: hako).count)")
            }
        }
    }
}
