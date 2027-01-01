import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Hako ends while a Bot is at work, and is opened again.
    @Suite struct QuitAtWork {
        /// The user is asked first, and nothing goes on without them after that.
        @Test func asksFirst() async throws {
            try await withWork { hako in
                try await MenuBar.choose("Hako を終了", in: hako)
                try await QuitWindow.waitAsks(hako)
                // The same is in the menu of the app, which has the keyboard now.
                try await Keyboard.press(.q, .maskCommand)
                try await holds("there is one window that asks", in: hako, for: .seconds(1)) {
                    QuitWindow.windows(of: hako).count == 1
                }
                try await Keyboard.press(.escape)
                try await QuitWindow.waitClosed(hako, "Escape closes the window")
                try await holds("the Bot goes on", in: hako, for: .seconds(2)) {
                    try !AiFeatures.processes().isEmpty
                }

                try await MenuBar.choose("Hako を終了", in: hako)
                try await QuitWindow.waitAsks(hako)
                try await Keyboard.press(.enter)
                try await wait(for: "Hako quits") { !hako.isRunning }
            }
        }

        /// It asks for the Dock too, and not when the user logs out or updates it with
        /// Homebrew.
        @Test func quitsForOthersWhileItAsks() async throws {
            try await withWork { hako in
                try Desktop.quitInTheDock("Hako", at: HakoApp.path())
                try await QuitWindow.waitAsks(hako)
                try await hako.quit()
            }
        }

        @Test func goesOnAfterItWasKilled() async throws {
            try await withWork { hako in
                kill(hako.pid, SIGKILL)
                try await wait(for: "Hako is gone") { !hako.isRunning }
            }
        }
    }
}

/// Has a Bot wait for an answer and `end` end Hako. Then nothing of it is left, and in the
/// Hako that is opened again the Bot goes on once the user says so.
private func withWork(_ end: (Hako) async throws -> Void) async throws {
    let asked = FileManager.default.temporaryDirectory.appending(path: "asked-\(UUID())")
    let input = #"{"command":"touch \#(asked.path)","description":"Make a file"}"#
    let server = try ModelServer(
        saying: "Fine, thanks.", uses: [.init(when: "make a file", tool: "Bash", input: input)])
    try await server.start()
    defer { server.stop() }
    var talked: TalkedBefore?
    defer { try? talked?.restore() }
    let start: () async throws -> Void = {
        try AiFeatures.write(on: true)
        talked = try TalkedBefore(["Said before."], did: [], server: server)
    }
    try await withHako(japanese + ["--login"], before: start) { hako in
        try await waitHotkeys(hako)
        try await openBots(hako)
        try await Keyboard.type("make a file")
        try await Keyboard.press(.enter)
        // Claude Code is downloaded first.
        try await waitText(
            "このコマンドの実行を許可しますか？", hako, "the Bot asks", timeout: .seconds(100))
        try await end(hako)
    }
    // Opened at once, as Hako Bots takes a moment to end.
    try await withHako(japanese + ["--login"], remembering: true) { hako in
        try await waitHotkeys(hako)
        try await openBots(hako)
        try await waitText("make a file", hako, "what was said is there")
        try await waitText("作業中に停止しました。", hako, "it says that the Bot was stopped")
        try await holds("nothing goes on by itself", in: hako, for: .seconds(3)) {
            BotsWindow.texts(in: hako).contains("作業中に停止しました。")
        }
        try await BotsWindow.press("再開", in: hako)
        try await waitText("Fine, thanks.", hako, "the Bot goes on", timeout: .seconds(60))
        try check(!FileManager.default.fileExists(atPath: asked.path), "the command ran")
    }
    try await wait(
        for: "nothing of the AI features runs", timeout: .seconds(20),
        seen: (try? AiFeatures.processes()) ?? "?"
    ) { try AiFeatures.processes().isEmpty }
}

private func waitHotkeys(_ hako: Hako) async throws {
    try await Record.wait(
        for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
}
