import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The notices of macOS that say what is new of a Bot nobody looks at.
    @Suite struct BotNotices {
        /// macOS asks once the user said something. Then a notice says that the Bot
        /// answered, and a press on it opens the conversation. One of a question goes away
        /// once the user sees that.
        @Test func sayWhatIsNew() async throws {
            let asked = FileManager.default.temporaryDirectory.appending(path: "asked-\(UUID())")
            let input = #"{"command":"touch \#(asked.path)","description":"Make a file"}"#
            // The user is elsewhere by the time it answers.
            let server = try ModelServer(
                saying: "カバレッジは**100%**です。\n\n残りは明日見ます。",
                uses: [.init(when: "make a file", tool: "Bash", input: input)], after: 3)
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Said before."], did: [], server: server)
                try TalkedBefore.addBot(named: "Other")
            }
            try await NoticeCenter.on {
                try await withInstalled {
                    try await withHako(japanese + ["--login"], before: start) { hako in
                        try await Record.wait(
                            for: "Hako listens for Option+Space", in: hako,
                            lines: "registered the global hotkeys")
                        try await openBots(hako)
                        try await say("hello", hako)
                        // Claude Code is downloaded first.
                        try await waitText(
                            "残りは明日見ます。", hako, "the Bot answers", timeout: .seconds(100))
                        try await allowNotices()

                        try await say("again", hako)
                        try BotsWindow.close(hako)
                        let answer = "カバレッジは100%です。"
                        try await waitNotice(answer, hako)
                        let lists = try Record.count("rebuilt the list of apps")
                        try await pressNotice(answer, hako)
                        try await BotsWindow.waitInFront(
                            hako, "a press on the notice opens the window")
                        // macOS asks Hako to open again too. The launcher would be gone at
                        // once, but it brings the list of the apps up to date as it shows.
                        try check(
                            try Record.count("rebuilt the list of apps") == lists,
                            "the launcher stays away")
                        try await waitText("again", hako, "it shows the conversation")

                        // One that is left once the AI features are off. It is of another
                        // Bot than the one that was open last.
                        try await say("once more", hako)
                        try await waitText("once more", hako, "what is said shows")
                        let other = try BotsWindow.buttonFrame(starting: "Other", in: hako)
                        try await Pointer.click(at: CGPoint(x: other.midX, y: other.midY))
                        try await wait(for: "the other Bot is open", in: hako) {
                            !BotsWindow.texts(in: hako).contains("once more")
                        }
                        try BotsWindow.close(hako)
                        try await waitNotice(answer, hako)
                        try await MenuBar.choose("設定…", in: hako)
                        try await SettingsWindow.waitInFront(hako, "the settings show")
                        try await SettingsWindow.pressAiFeatures(in: hako)
                        try await waitSwitch(on: false, hako)
                        try await waitNothingRuns(hako)
                        try SettingsWindow.close(hako)
                        try await NoticeCenter.toggleList()
                        try await pressNotice(answer, hako)
                        try await AiWindow.waitAsks(hako)
                        try check(
                            try Record.count("rebuilt the list of apps") == lists,
                            "the launcher stays away for the question too")
                        try await Keyboard.press(.enter)
                        try await BotsWindow.waitInFront(hako, "the Bot opens after all")
                        try await waitText("once more", hako, "it shows the conversation")

                        try await say("make a file", hako)
                        try Desktop.activateFinder()
                        let question = "このコマンドの実行を許可しますか？"
                        try await waitNotice(question, hako)
                        try await NoticeCenter.toggleList()
                        try await waitNotice(question, hako)
                        try await NoticeCenter.toggleList()
                        try await openBots(hako)
                        // Out of the list too: from the top right it goes by itself.
                        try await NoticeCenter.toggleList()
                        try await wait(for: "the notice is gone", in: hako) {
                            !NoticeCenter.says(question)
                        }
                        try await NoticeCenter.toggleList()
                    }
                }
            }
        }
    }
}

/// With Hako where the user puts it, and macOS told so: it does not ask about the notices
/// of an app that it does not know yet.
private func withInstalled(_ body: () async throws -> Void) async throws {
    let installed = "/Applications/Hako.app"
    let files = FileManager.default
    try check(!files.fileExists(atPath: installed), "there is no Hako in /Applications")
    let register =
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/"
        + "LaunchServices.framework/Support/lsregister"
    defer {
        _ = try? run(register, ["-u", installed])
        try? files.removeItem(atPath: installed)
    }
    try run("/usr/bin/ditto", [try HakoApp.path(), installed])
    try run(register, ["-f", installed])
    try await Task.sleep(for: .seconds(3))
    try await HakoApp.$other.withValue(installed) { try await body() }
}

private func say(_ text: String, _ hako: Hako) async throws {
    let box = try BotsWindow.boxFrame(in: hako)
    try await Pointer.click(at: CGPoint(x: box.midX, y: box.midY))
    try await Keyboard.type(text)
    try await Keyboard.press(.enter)
}

private func waitNotice(_ words: String, _ hako: Hako) async throws {
    try await wait(
        for: "a notice says \(words)", in: hako, timeout: .seconds(20),
        seen: "\(NoticeCenter.texts())"
    ) { NoticeCenter.says(words) }
}

/// Presses the notice once it is where it stays: it slides in.
private func pressNotice(_ words: String, _ hako: Hako) async throws {
    var last: CGRect?
    try await wait(for: "the notice is still", in: hako, every: .milliseconds(200)) {
        let now = NoticeCenter.frame(saying: words)
        defer { last = now }
        return now != nil && now == last
    }
    guard let last else { return }
    try await Pointer.click(at: CGPoint(x: last.midX, y: last.midY))
}

/// Says yes when macOS asks. It has asked by the time the Bot answers, though not on a Mac
/// where this ran before, which keeps the answer.
private func allowNotices() async throws {
    for _ in 0..<20 where !NoticeCenter.says("“Hako” Notifications") {
        try await Task.sleep(for: .milliseconds(500))
    }
    if NoticeCenter.says("“Hako” Notifications") { try NoticeCenter.allow("Hako") }
}
