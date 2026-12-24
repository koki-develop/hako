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
                talked = try TalkedBefore(["Said before."], did: [], server: server)
            }
            try await NoticeCenter.start()
            defer { try? NoticeCenter.stop() }

            try await withInstalled {
                try await withHako(japanese + ["--login"], before: start) { hako in
                    try await Record.wait(
                        for: "Hako listens for Option+Space", in: hako,
                        lines: "registered the global hotkeys")
                    try await openBots(hako)
                    try await say("hello", hako)
                    try await wait(
                        for: "macOS asks about the notices", in: hako, timeout: .seconds(60),
                        seen: "\(NoticeCenter.texts())"
                    ) { NoticeCenter.says("“Hako” Notifications") }
                    try NoticeCenter.allow("Hako")
                    try await waitText("残りは明日見ます。", hako, "the Bot answers")

                    try await say("again", hako)
                    try BotsWindow.close(hako)
                    let answer = "カバレッジは100%です。"
                    try await waitNotice(answer, hako)
                    let notice = try #require(NoticeCenter.frame(saying: answer))
                    try await Pointer.click(at: CGPoint(x: notice.midX, y: notice.midY))
                    try await BotsWindow.waitInFront(
                        hako, "a press on the notice opens the window")
                    try await waitText("again", hako, "it shows the conversation")
                    try await waitGone(answer, hako)

                    try await say("make a file", hako)
                    try Desktop.activateFinder()
                    let question = "このコマンドの実行を許可しますか？"
                    try await waitNotice(question, hako)
                    try await openBots(hako)
                    try await waitGone(question, hako)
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
    try run("/usr/bin/ditto", [try HakoApp.path(), installed])
    defer { try? files.removeItem(atPath: installed) }
    let register =
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/"
        + "LaunchServices.framework/Support/lsregister"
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

private func waitGone(_ words: String, _ hako: Hako) async throws {
    try await wait(
        for: "the notice that says \(words) is gone", in: hako,
        seen: "\(NoticeCenter.texts())"
    ) { !NoticeCenter.says(words) }
}
