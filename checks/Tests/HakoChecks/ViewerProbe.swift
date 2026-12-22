import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    @Suite struct ViewerProbe {
        private func dump(_ name: String, _ hako: Hako) {
            say(
                "PROBE \(name): launcher \(Launcher.windows(of: hako).count) input \(ProbeHelp.input(hako)) front \(ProbeHelp.front()) TextEdit \(TextEdit.text() ?? "nil")"
            )
            for window in ScreenWindow.onScreen() where window.layer >= 0 && window.layer < 24 {
                say("PROBE   \(window.layer) \(window.owner) \(window.pid) \(window.frame)")
            }
        }

        @Test("a click on the emoji picker") func viewer() async throws {
            try await withHako(["--login"]) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await TextEdit.typeInEmptyDocument("1")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type("abc")
                try await Task.sleep(for: .seconds(1))
                dump("before the picker", hako)
                try await Keyboard.press(.space, [.maskControl, .maskCommand])
                for n in 1...4 {
                    try await Task.sleep(for: .milliseconds(700))
                    dump("picker \(n)", hako)
                }
                guard
                    let frame = ScreenWindow.onScreen().first(where: {
                        $0.owner == "Emoji & Symbols" && $0.frame.width > 40
                    })?.frame
                else { return }
                try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
                try await Task.sleep(for: .seconds(2))
                dump("after a click in the picker", hako)
            }
        }

        @Test("a window without a Dock icon") func agent() async throws {
            try await withHako(["--login"]) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await TextEdit.typeInEmptyDocument("1")
                let frame = CGRect(x: 400, y: 560, width: 200, height: 100)
                let agent = try AgentWindow(.ordinary, at: frame)
                defer { agent.close() }
                try await wait(for: "the window shows", in: hako) { agent.isShowing() }
                dump("agent shows", hako)
                for n in 1...3 {
                    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
                    try await Task.sleep(for: .seconds(1))
                    dump("agent clicked \(n)", hako)
                }
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                dump("launcher over agent", hako)
                try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
                try await Task.sleep(for: .seconds(1))
                dump("agent clicked under the launcher", hako)
            }
        }
    }
}
