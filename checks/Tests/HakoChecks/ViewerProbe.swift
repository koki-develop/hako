import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    @Suite struct ViewerProbe {
        @Test("the cursor over the input") func viewer() async throws {
            try await withHako(["--login"]) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await TextEdit.typeInEmptyDocument("1")
                func dump(_ name: String, _ point: CGPoint) async throws {
                    try await Pointer.move(to: point)
                    try await Task.sleep(for: .seconds(1))
                    say("PROBE \(name): \(await ProbeHelp.cursor())")
                    say("PICTURE \(name) \(ProbeHelp.picture(around: point))")
                }
                try await dump("TextEdit", CGPoint(x: 400, y: 300))
                try await Pointer.park()
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                guard let frame = Launcher.window(of: hako)?.frame else { return }
                try await dump("input", CGPoint(x: frame.midX, y: frame.minY + 30))
                try await dump("input again", CGPoint(x: frame.midX + 50, y: frame.minY + 32))
                try await dump("row", CGPoint(x: frame.midX, y: frame.minY + 200))
                try await dump("back on the input", CGPoint(x: frame.midX, y: frame.minY + 30))
                try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.minY + 30))
                try await dump("after a click", CGPoint(x: frame.midX + 20, y: frame.minY + 30))
            }
        }
    }
}
