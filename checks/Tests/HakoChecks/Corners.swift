import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Prints pictures of the windows to the log, to look at their corners. Not to be merged.
    @Suite struct Corners {
        @Test func bots() async throws {
            let server = try ModelServer(saying: "Fine, **thanks**.", uses: [])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(answersBefore, did: didBefore, server: server)
            }
            try await withHako(japanese + ["--login"], before: start) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await openBots(hako)
                try await waitText("The last line.", hako, "it shows what was said before")
                try await pause(.seconds(3), while: "Hako gets Claude Code")
                for mode in [MacLook.Mode.dark, .light] {
                    try await Appearance.setMode(mode)
                    try await pause(.seconds(2), while: "the page follows the Mac")
                    try shoot("bots-\(mode.rawValue)", BotsWindow.windows(of: hako).first)
                }
            }
        }

        @Test func launcher() async throws {
            for mode in [MacLook.Mode.light, .dark] {
                try await withHako(japanese, look: MacLook(mode, mode == .light ? .black : .white))
                {
                    hako in
                    try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                    try await pause(.seconds(2), while: "the icons come")
                    try shoot("launcher-\(mode.rawValue)", Launcher.window(of: hako))
                    try await Keyboard.press(.k, .maskCommand)
                    try await pause(.seconds(1), while: "the actions show")
                    try shoot("actions-\(mode.rawValue)", Launcher.window(of: hako))
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.comma, .maskCommand)
                    try await SettingsWindow.waitInFront(hako, "the settings show")
                    try await pause(.seconds(1), while: "the settings settle")
                    try shoot("settings-\(mode.rawValue)", SettingsWindow.windows(of: hako).first)
                }
            }
        }

        @Test func switcher() async throws {
            try await withWindows([.red, .green, .blue]) { hako, _ in
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.blue, .green, .red], chosen: .green, in: hako,
                        "the windows are listed")
                    try await pause(.seconds(1), while: "the pictures come")
                    try shoot("switcher", Switcher.window(of: hako))
                }
            }
        }
    }
}

private func shoot(_ name: String, _ window: ScreenWindow?) throws {
    guard let window else { throw CheckFailure("no window for the picture \(name)") }
    let file = FileManager.default.temporaryDirectory.appending(path: "shot-\(UUID()).png")
    defer { try? FileManager.default.removeItem(at: file) }
    try Screen.shoot(window: window.id, to: file)
    let text = try Data(contentsOf: file).base64EncodedString()
    var start = text.startIndex
    var number = 0
    while start < text.endIndex {
        let end = text.index(start, offsetBy: 4000, limitedBy: text.endIndex) ?? text.endIndex
        say("SHOT \(name) \(number) \(text[start..<end])")
        start = end
        number += 1
    }
}
