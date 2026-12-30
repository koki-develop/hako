import HakoDriver
import Testing

extension Checks {
    /// What Hako takes of the Mac in scenes that are always the same. `measure-load.sh` alone
    /// runs these, on two versions in turn, and compares what they say: here nothing fails
    /// for being too much. What they do has to work in the older version too.
    @Suite struct Load {
        /// As on the Mac of a person: with glass and motion, which a runner has off.
        static let look = MacLook(.light, .white, reduceMotion: false)

        @Test func launcher() async throws {
            try await withHako(japanese + ["--login"], look: Self.look) { hako in
                try await waitHotkeys(hako)
                // It lists the apps, makes their icons and draws its pages first.
                try await pause(.seconds(20))
                try HakoDriver.Load.sayStart("start", hako)
                try await HakoDriver.Load.measure("rest", hako, for: .seconds(20))

                try await showLauncher(hako)
                try await pause(.seconds(2))
                try await HakoDriver.Load.measure("launcher", hako, for: .seconds(10))
                try await Keyboard.optionSpace()
                try await Launcher.waitHidden(hako, "Option+Space hides the launcher")

                // Without looking at the screen in between, which takes of WindowServer.
                try await HakoDriver.Load.measure("search", hako, times: 20) {
                    try await Keyboard.optionSpace()
                    try await pause(.milliseconds(250))
                    try await Keyboard.type("te")
                    try await pause(.milliseconds(250))
                    try await Keyboard.optionSpace()
                    try await pause(.milliseconds(250))
                }
                try await Launcher.waitHidden(hako, "it is hidden after the last time")
                try await Record.wait(
                    for: "it was shown and hidden each time", in: hako,
                    lines: "the hotkey of the launcher was pressed", count: 42)
            }
        }

        @Test func bots() async throws {
            let lines = (1...60).map { "Line \($0) of it." }
            let server = try ModelServer(saying: lines.joined(separator: "\n\n"), pace: 0.15)
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Before."], did: [], server: server)
            }
            try await withHako(japanese + ["--login"], look: Self.look, before: start) { hako in
                try await waitHotkeys(hako)
                try await openBots(hako)
                try await waitText("Before.", hako, "it shows what was said before")
                try await Keyboard.type("go on")
                try await Keyboard.press(.enter)
                // Claude Code is downloaded first.
                try await waitText(
                    lines[0], hako, "the answer has begun", timeout: .seconds(80))
                try await HakoDriver.Load.measure(
                    "answer", hako, withClaude: true, for: .seconds(15))
                try await waitText(lines[59], hako, "all of it arrives", timeout: .seconds(60))

                try await pause(.seconds(5))
                try await HakoDriver.Load.measure(
                    "bots", hako, withClaude: true, for: .seconds(15))
                try Desktop.activateFinder()
                try await wait(for: "the Finder is in front") { Desktop.isInFront("Finder") }
                try await pause(.seconds(2))
                try await HakoDriver.Load.measure(
                    "behind", hako, withClaude: true, for: .seconds(10))
            }
        }
    }
}

private func waitHotkeys(_ hako: Hako) async throws {
    try await Record.wait(
        for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
}
