import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The user has Hako restart while a Bot is at work, or its window is open.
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
                let goOn = try AiFeatures.processes()
                try check(goOn == atWork, "others run than before: \(goOn), not \(atWork)")
                try await BotsWindow.waitInFront(hako, "the window of the Bots is in front again")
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
                try await holds("the closed window stays closed", in: hako, for: .seconds(2)) {
                    BotsWindow.windows(of: hako).isEmpty
                }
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

        /// Behind TextEdit and before another app, in the Dock, and with nothing but the
        /// settings open.
        @Test func theWindowIsWhereItWas() async throws {
            let server = try ModelServer(saying: "Fine, thanks.")
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            var app: WindowsApp?
            defer { app?.quit() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Said before."], did: [], server: server)
                app = try WindowsApp([.red])
                try await app?.activate(.red)
            }
            try await withHako(japanese + ["--login"], before: start) { hako in
                try await waitHotkeys(hako, starts: 1)
                try await openBots(hako)
                let place = CGRect(x: 40, y: 60, width: 800, height: 520)
                try await BotsWindow.place(place, in: hako)
                try await TextEdit.typeInEmptyDocument("1")
                let owners = { ScreenWindow.onScreen().filter { $0.layer == 0 }.map(\.owner) }
                let before = owners()

                try await MenuBar.choose("Hako を再起動", in: hako)
                try await hako.waitReplaced("Hako restarts with the window behind TextEdit")
                try await wait(
                    for: "the window is behind TextEdit again", in: hako,
                    seen: "\(owners()), and before it \(before)"
                ) {
                    BotsWindow.windows(of: hako).count == 1 && owners() == before
                }
                try await waitText("Said before.", hako, "it shows the same conversation")
                try await holds("TextEdit stays in front", in: hako, for: .seconds(2)) {
                    owners() == before && Desktop.isInFront("TextEdit")
                }
                let at = try BotsWindow.frame(of: hako)
                try check(at == place, "it is at \(at), not at \(place)")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard")

                try await waitHotkeys(hako, starts: 2)
                try await openBots(hako)
                try await BotsWindow.putInTheDock(hako)
                try await MenuBar.choose("Hako を再起動", in: hako)
                try await hako.waitReplaced("Hako restarts with the window in the Dock")
                try await wait(for: "the window is in the Dock again", in: hako) {
                    BotsWindow.isInTheDock(hako)
                }
                try await holds("it stays there", in: hako, for: .seconds(2)) {
                    BotsWindow.windows(of: hako).isEmpty && Desktop.isInFront("TextEdit")
                }
                // Once for each time it opened.
                let letGo = "the page of bots is no longer kept running"
                try await Record.wait(
                    for: "its page is let go there too", in: hako, lines: letGo, count: 3)
                let kept = try recorded(letGo).timeIntervalSince(
                    recorded("showed the window of bots"))
                try check(
                    kept >= 5, "its page was kept running for \(kept) s although nobody saw it")
                try await waitHotkeys(hako, starts: 3)
                try await openBots(hako)
                try await waitText("Said before.", hako, "it comes out of the Dock whole")

                try BotsWindow.close(hako)
                try await BotsWindow.waitClosed(hako, "the window closes")
                try await restartsWithTheSettingsAlone(hako, starts: 4)

                try await openBots(hako)
                try await restartsWithTheSettingsAlone(hako, starts: 5) {
                    try await SettingsWindow.pressAiFeatures(in: hako)
                    try await BotsWindow.waitClosed(hako, "the window closes with the features")
                }
            }
        }
    }
}

/// When the last line of the record with the text was written, to the second.
private func recorded(_ text: String) throws -> Date {
    let line = try (Record.text() ?? "").split(separator: "\n").last { $0.contains(text) }
    let format = DateFormatter()
    format.locale = Locale(identifier: "en_US_POSIX")
    format.dateFormat = "'['yyyy-MM-dd']['HH:mm:ss']'"
    guard let line, let date = format.date(from: String(line.prefix(22))) else {
        throw CheckFailure("the record does not say when \"\(text)\": \(line ?? "no line")")
    }
    return date
}

/// Opens the settings, and does `before` in them. No window opens after the restart.
private func restartsWithTheSettingsAlone(
    _ hako: Hako, starts: Int, before: () async throws -> Void = {}
) async throws {
    try await MenuBar.choose("設定…", in: hako)
    try await SettingsWindow.waitInFront(hako, "the settings show")
    try await before()
    try await MenuBar.choose("Hako を再起動", in: hako)
    try await hako.waitReplaced("Hako restarts with the settings alone")
    try await waitHotkeys(hako, starts: starts)
    try await holds("no window opens", in: hako, for: .seconds(3)) {
        BotsWindow.windows(of: hako).isEmpty && SettingsWindow.windows(of: hako).isEmpty
    }
}

private func waitHotkeys(_ hako: Hako, starts: Int) async throws {
    try await Record.wait(
        for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys",
        count: starts)
}
