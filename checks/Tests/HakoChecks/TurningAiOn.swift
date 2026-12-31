import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Turning the features on that work in Claude Code, and off again. The Bots stand for
    /// all of them.
    @Suite struct TurningAiOn {
        /// Nothing of Claude Code is there until the user agreed, also with Bots from before,
        /// and Hako stops getting it when they turn the features off again. Once they agreed,
        /// what they pressed opens after all.
        @Test func asksFirst() async throws {
            try await withBot { hako, _ in
                try await pressBots(hako, "Bots Hako 有効化が必要")
                try await AiWindow.waitAsks(hako)
                try await Keyboard.press(.escape)
                try await AiWindow.waitClosed(hako, "Escape closes the window")
                try check(BotsWindow.windows(of: hako).isEmpty, "the Bots opened all the same")
                try await waitStaysHidden(hako)
                try checkNothingRuns()
                try check(!(try AiFeatures.isClaudeCodeThere()), "Hako got Claude Code")

                // Open before Hako gets Claude Code, which can be there in 3 seconds.
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings show")
                try await pressBots(hako, "Bots Hako 有効化が必要")
                try await AiWindow.waitAsks(hako)
                try await Keyboard.press(.enter)
                // The page of the settings reads it again as the question closes. Pressed before
                // that, the switch would ask once more.
                try await waitSwitch(on: true, hako)
                // That is no work of a Bot, so the switch turns them off without a question.
                try await wait(for: "Hako gets Claude Code", in: hako) {
                    try AiFeatures.gotSoFar() != nil
                }
                try SettingsWindow.pressCoveredAiFeatures(in: hako)
                try await waitGetsNoMore(hako)
                try await waitSwitch(on: false, hako)
                try await BotsWindow.waitClosed(hako, "the window of the Bots closes")

                try await pressBots(hako, "Bots Hako 有効化が必要")
                try await AiWindow.waitAsks(hako)
                try await Keyboard.press(.enter)
                try await BotsWindow.waitInFront(hako, "the Bots open once they are on")
                try await AiWindow.waitClosed(hako, "the question is gone")
                try await waitText("Said before.", hako, "the conversation from before is there")
            }
        }

        /// The Bot waits for an answer, with Claude Code running for it.
        @Test func stopsWhatIsAtWork() async throws {
            try await withBot(on: true) { hako, asked in
                try await openBots(hako)
                try await Keyboard.type("make a file")
                try await Keyboard.press(.enter)
                // Claude Code is downloaded first.
                try await waitText(
                    "このコマンドの実行を許可しますか？", hako, "the Bot asks", timeout: .seconds(100))
                try check(!(try AiFeatures.processes().isEmpty), "Claude Code does not run")

                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings show")
                try await pressSwitch(hako)
                try await SettingsWindow.press("キャンセル", in: hako)
                try await holds("they stay on", in: hako, for: .seconds(1)) {
                    SettingsWindow.aiFeatures(in: hako) == true
                }
                try await pressSwitch(hako)
                try await SettingsWindow.press("停止して無効化", in: hako)
                try await waitSwitch(on: false, hako)
                try await BotsWindow.waitClosed(hako, "the window of the Bots closes")
                try await waitNothingRuns(hako)
                try check(
                    !FileManager.default.fileExists(atPath: asked.path), "the command ran")

                try await SettingsWindow.pressAiFeatures(in: hako)
                try await AiWindow.waitAsks(hako)
                try check(SettingsWindow.aiFeatures(in: hako) == false, "it is on already")
                try await Keyboard.press(.enter)
                try await SettingsWindow.waitInFront(hako, "the settings are in front again")
                try await waitSwitch(on: true, hako)
                try check(BotsWindow.windows(of: hako).isEmpty, "the Bots opened")

                try await openBots(hako)
                try await waitText("make a file", hako, "the conversation goes on")
                try await Keyboard.type("how are you")
                try await Keyboard.press(.enter)
                try await waitText("Fine, thanks.", hako, "the Bot answers", timeout: .seconds(60))
            }
        }
    }
}

/// Starts Hako with a Bot that the user talked to before, on a Mac where Claude Code asks
/// before it makes the file.
private func withBot(on: Bool = false, _ body: (Hako, URL) async throws -> Void) async throws {
    let asked = FileManager.default.temporaryDirectory.appending(path: "asked-\(UUID())")
    let input = #"{"command":"touch \#(asked.path)","description":"Make a file"}"#
    let server = try ModelServer(
        saying: "Fine, thanks.", uses: [.init(when: "make a file", tool: "Bash", input: input)])
    try await server.start()
    defer { server.stop() }
    var talked: TalkedBefore?
    defer { try? talked?.restore() }
    let start: () async throws -> Void = {
        if on { try AiFeatures.write(on: true) }
        talked = try TalkedBefore(["Said before."], did: [], server: server)
    }
    try await withHako(japanese + ["--login"], before: start) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        try await body(hako, asked)
    }
}

/// Presses the Bots in the launcher, which says `row` of them.
func pressBots(_ hako: Hako, _ row: String) async throws {
    try await showLauncher(hako)
    try await Keyboard.type("hako bots")
    try await waitView(hako, "the launcher says \(row)") {
        $0.input == "hako bots" && $0.selected == row
    }
    try await Keyboard.press(.enter)
}

/// Presses the switch of the AI features, which asks as a Bot is at work.
private func pressSwitch(_ hako: Hako) async throws {
    try await SettingsWindow.pressAiFeatures(in: hako)
    try await wait(for: "it asks before it stops the Bot", in: hako) {
        (try? SettingsWindow.textFrame("実行中の Bot があります", in: hako)) != nil
    }
}

func waitSwitch(on: Bool, _ hako: Hako) async throws {
    try await wait(
        for: "the switch is \(on ? "on" : "off")", in: hako,
        seen: "\(String(describing: SettingsWindow.aiFeatures(in: hako)))"
    ) { SettingsWindow.aiFeatures(in: hako) == on }
}

/// Waits until the features are off and Hako stopped getting Claude Code. That is a moment
/// later, as it looks whether to go on between what it reads and before each check.
///
/// Had it gone on, all of it would be there in seconds, and nothing on its way either. So
/// there may come no more of it meanwhile, and it may not be kept.
private func waitGetsNoMore(_ hako: Hako) async throws {
    let off = "turned the AI features on: false"
    let whole = "got Claude Code"
    try await Record.wait(for: "the features are off", in: hako, lines: off)
    let before = try AiFeatures.gotSoFar() ?? 0
    if try Record.count(whole) > 0 {
        say("Hako had all of it by then, so this does not show that it stops")
    }
    var left = ""
    // A download that has gone silent is given up after 30 seconds.
    try await wait(
        for: "Hako stops getting it", in: hako, timeout: .seconds(40), seen: left
    ) {
        let now = try AiFeatures.gotSoFar() ?? 0
        // What it was reading can come still, which is less than that.
        try check(now < before + 1_000_000, "Hako gets more of it: \(before) bytes, then \(now)")
        left = try AiFeatures.atWork()
        return left.isEmpty
    }
    try await holds("Hako gets no more of it", in: hako, for: .seconds(5), seen: left) {
        left = try AiFeatures.atWork()
        return left.isEmpty
    }
    let since = try Record.lines(after: off)
    try check(!since.contains { $0.contains(whole) }, "Hako kept it all the same: \(since)")
}

private func checkNothingRuns() throws {
    let processes = try AiFeatures.processes()
    try check(processes.isEmpty, "something of the AI features runs: \(processes)")
}

func waitNothingRuns(_ hako: Hako) async throws {
    try await wait(
        for: "nothing of the AI features runs", in: hako, timeout: .seconds(20),
        seen: (try? AiFeatures.processes()) ?? "?"
    ) { try AiFeatures.processes().isEmpty }
}
