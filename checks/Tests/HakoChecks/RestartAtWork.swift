import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The user has Hako restart while a Bot is at work.
    @Suite struct RestartAtWork {
        /// Twice in a row: as the Bot waits for an answer, and as it runs a command.
        @Test func theBotGoesOn() async throws {
            let done = FileManager.default.temporaryDirectory.appending(path: "done-\(UUID())")
            defer { try? FileManager.default.removeItem(at: done) }
            let input = #"{"command":"sleep 40; touch \#(done.path)","description":"Make a file"}"#
            let server = try ModelServer(
                saying: "Fine, thanks.",
                uses: [.init(when: "make a file", tool: "Bash", input: input)])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Said before."], did: [], server: server)
            }
            try await withHako(japanese + ["--login"], before: start) { hako in
                try await waitHotkeys(hako, starts: 1)
                try await openBots(hako)
                try await Keyboard.type("make a file")
                try await Keyboard.press(.enter)
                // Claude Code is downloaded first.
                let question = "このコマンドの実行を許可しますか？"
                try await waitText(question, hako, "the Bot asks", timeout: .seconds(100))
                let atWork = try AiFeatures.processes()

                try await MenuBar.choose("Hako を再起動", in: hako)
                try await hako.waitReplaced("Hako restarts without asking")
                try await waitHotkeys(hako, starts: 2)
                try check(
                    try AiFeatures.processes() == atWork,
                    "others run than before: \(try AiFeatures.processes()), not \(atWork)")
                try await openBots(hako)
                try await waitText("make a file", hako, "what was said is there")
                try await waitText(question, hako, "the question is there")
                // It takes no press right after it came.
                try await Task.sleep(for: .seconds(1))
                try await BotsWindow.press("許可", in: hako)
                try await wait(for: "the command runs", in: hako) {
                    !BotsWindow.texts(in: hako).contains(question)
                }

                try BotsWindow.close(hako)
                try await showLauncher(hako)
                try await Keyboard.type("restart")
                try await waitView(hako, "the launcher finds the restart") {
                    $0.input == "restart" && $0.selected == "Hako を再起動 Hako"
                }
                try await Keyboard.press(.enter)
                try await hako.waitReplaced("Hako restarts from the launcher")
                try await waitHotkeys(hako, starts: 3)
                try check(
                    !FileManager.default.fileExists(atPath: done.path),
                    "the command was done before Hako was there again")
                try await openBots(hako)
                try await waitText(
                    "Fine, thanks.", hako, "the Bot goes on", timeout: .seconds(60))
                try check(
                    FileManager.default.fileExists(atPath: done.path), "the command was cut off")
                try check(
                    !BotsWindow.texts(in: hako).contains("作業中に停止しました。"),
                    "it says that the Bot was stopped")
            }
            try await wait(
                for: "nothing of the AI features runs", timeout: .seconds(20),
                seen: (try? AiFeatures.processes()) ?? "?"
            ) { try AiFeatures.processes().isEmpty }
        }
    }
}

private func waitHotkeys(_ hako: Hako, starts: Int) async throws {
    try await Record.wait(
        for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys",
        count: starts)
}
