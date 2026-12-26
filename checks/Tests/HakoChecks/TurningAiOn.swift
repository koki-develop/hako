import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Turning the features on that work in Claude Code, and off again. The Bots stand for
    /// all of them.
    @Suite struct TurningAiOn {
        /// Nothing of Claude Code is there until the user agreed, also with Bots from before.
        /// Then what they pressed opens after all.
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

                try await pressBots(hako, "Bots Hako 有効化が必要")
                try await AiWindow.waitAsks(hako)
                try await Keyboard.press(.enter)
                try await BotsWindow.waitInFront(hako, "the Bots open once they are on")
                try await AiWindow.waitClosed(hako, "the question is gone")
                try await waitText("Said before.", hako, "the conversation from before is there")

                // Hako gets Claude Code now, which is no work of a Bot.
                try await wait(for: "Hako gets Claude Code", in: hako) {
                    try AiFeatures.isClaudeCodeThere()
                }
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings show")
                try await SettingsWindow.pressAiFeatures(in: hako)
                try await waitSwitch(on: false, hako)
                try await BotsWindow.waitClosed(hako, "the window of the Bots closes")
                try await holds("Hako gets no more of it", in: hako, for: .seconds(5)) {
                    try !AiFeatures.isClaudeCodeOnItsWay() && AiFeatures.processes().isEmpty
                }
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

        /// How a button looks while it is pressed, and what the question has the keyboard on.
        @Test func pressedLook() async throws {
            try await withBot(on: true) { hako, _ in
                try await openBots(hako)
                try await Keyboard.type("make a file")
                try await Keyboard.press(.enter)
                try await waitText(
                    "このコマンドの実行を許可しますか？", hako, "the Bot asks", timeout: .seconds(100))
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings show")
                try await look(hako, "finder", at: "ログ Finder に表示", presses: false)

                try await pressSwitch(hako)
                try await Pointer.park()
                try await pause(.milliseconds(500))
                print("LOOK the keyboard is on: \(SettingsWindow.focused(in: hako))")
                try shoot(hako, "asks")
                try await Keyboard.press(.enter)
                try await pause(.milliseconds(500))
                print(
                    "LOOK after Return the switch is on: \(SettingsWindow.aiFeatures(in: hako) as Any)"
                )
                _ = try SettingsWindow.buttonFrame("キャンセル", in: hako)
                print("LOOK after Return the question is still there")
                try await look(hako, "danger", at: "停止して無効化", presses: false)
                try await look(hako, "cancel", at: "キャンセル", presses: true)
                try await pause(.milliseconds(500))
                print(
                    "LOOK after キャンセル the switch is on: \(SettingsWindow.aiFeatures(in: hako) as Any)"
                )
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

/// Prints how light the button is at rest, under the pointer and while it is held down.
/// Without `presses` the pointer leaves the button before it lets go.
private func look(
    _ hako: Hako, _ name: String, at button: String, presses: Bool
) async throws {
    let frame = try SettingsWindow.buttonFrame(button, in: hako)
    // At the left of its text.
    let spot = CGRect(x: frame.minX + 4, y: frame.midY - 3, width: 4, height: 6)
    let middle = CGPoint(x: frame.midX, y: frame.midY)
    func say(_ state: String) async throws {
        try await pause(.milliseconds(500))
        let light = try Picture.screen().meanLuminance(in: spot)
        print("LOOK \(name) \(state): \(light)")
        try shoot(hako, "\(name)-\(state)")
    }
    try await Pointer.park()
    try await say("rest")
    try await Pointer.move(to: middle)
    try await say("over")
    if presses {
        try await Pointer.hold(at: middle) { try await say("pressed") }
    } else {
        // Let go beside it, so that it does nothing.
        CGEvent(
            mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: middle,
            mouseButton: .left)?.post(tap: .cghidEventTap)
        try await say("pressed")
        let beside = CGPoint(x: middle.x, y: frame.maxY + 14)
        for type in [CGEventType.leftMouseDragged, .leftMouseUp] {
            CGEvent(
                mouseEventSource: nil, mouseType: type, mouseCursorPosition: beside,
                mouseButton: .left)?.post(tap: .cghidEventTap)
            try await pause(.milliseconds(150))
        }
    }
    try await Pointer.park()
}

/// Prints a picture of the settings to the log.
private func shoot(_ hako: Hako, _ name: String) throws {
    guard let window = SettingsWindow.windows(of: hako).first else { return }
    let file = FileManager.default.temporaryDirectory.appending(path: "look-\(name).png")
    try Screen.shoot(window: window.id, to: file)
    let text = Array(try Data(contentsOf: file).base64EncodedString().utf8)
    for start in stride(from: 0, to: text.count, by: 8000) {
        let part = text[start..<min(start + 8000, text.count)]
        print("B64 \(name) \(String(decoding: part, as: UTF8.self))")
    }
}
