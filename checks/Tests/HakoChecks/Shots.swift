import AppKit
import HakoDriver
import Testing

extension Checks {
    @Suite struct Shots {
        @Test(arguments: [MacLook(.light, .white), MacLook(.dark, .black)])
        func settingsAndLauncher(_ look: MacLook) async throws {
            let mode = "\(look.mode)"
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(japanese + ["--login"], look: look) { hako in
                try await Record.wait(
                    for: "Hako listens", in: hako, lines: "registered the global hotkeys")
                try await copy("bun run test src/hako")
                try await copy("Hako の色をまとめて確かめる")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await snap("settings-general-\(mode)", SettingsWindow.frame(of: hako))
                try await SettingsWindow.show(.clipboardHistory, in: hako)
                try await snap("settings-clipboard-\(mode)", SettingsWindow.frame(of: hako))
                try await SettingsWindow.show(.apps, in: hako)
                if let app = SettingsWindow.firstAppFrame(in: hako) {
                    try await Pointer.click(at: CGPoint(x: app.minX + 60, y: app.midY + 34))
                }
                try await snap("settings-apps-\(mode)", SettingsWindow.frame(of: hako))
                try await SettingsWindow.show(.general, in: hako)
                try Desktop.activateFinder()
                try await snap("settings-behind-\(mode)", SettingsWindow.frame(of: hako))
                try SettingsWindow.close(hako)
                try await showLauncher(hako)
                try await Keyboard.type("te")
                try await snap("launcher-\(mode)", Launcher.frame(of: hako))
                try await Keyboard.press(.k, .maskCommand)
                try await snap("actions-\(mode)", Launcher.frame(of: hako))
                try await Keyboard.press(.escape)
                try await Keyboard.press(.escape)
                try await pressHistory()
                try await Task.sleep(for: .seconds(1))
                try await Keyboard.type("hako")
                try await snap("clipboard-\(mode)", nil)
                try await Keyboard.press(.escape)
            }
        }

        @Test(arguments: [MacLook(.light, .white), MacLook(.dark, .black)])
        func bots(_ look: MacLook) async throws {
            let mode = "\(look.mode)"
            let input = #"{"command":"touch /tmp/shots-\#(UUID())","description":"Make a file"}"#
            let server = try ModelServer(
                saying: "Fine, **thanks**.",
                uses: [.init(when: "make a file", tool: "Bash", input: input)])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(answersBefore, did: didBefore, server: server)
                try TalkedBefore.addBot(named: "notes")
            }
            try await withHako(japanese + ["--login"], look: look, before: start) { hako in
                try await Record.wait(
                    for: "Hako listens", in: hako, lines: "registered the global hotkeys")
                try await openBots(hako)
                try await waitText("The last line.", hako, "it shows what was said before")
                try await Task.sleep(for: .seconds(20))
                try await clickIn(
                    try BotsWindow.buttonFrame(
                        starting: "notes.txtを編集し、1件のコマンドを実行しました", in: hako))
                try await clickIn(try await waitButton("notes.txtを編集しました", hako))
                try await snap("bots-diff-\(mode)", BotsWindow.frame(of: hako))
                try await clickIn(try BotsWindow.boxFrame(in: hako))
                try await Keyboard.type("make a file")
                try await Keyboard.press(.enter)
                try await waitText(
                    "このコマンドの実行を許可しますか？", hako, "it asks", timeout: .seconds(60))
                try await snap("bots-ask-\(mode)", BotsWindow.frame(of: hako))
                try await clickIn(try BotsWindow.buttonFrame(starting: "作成", in: hako))
                try await snap("bots-menu-\(mode)", BotsWindow.frame(of: hako))
                try await Keyboard.press(.escape)
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings show")
                try await SettingsWindow.pressAiFeatures(in: hako)
                try await snap("question-\(mode)", SettingsWindow.frame(of: hako))
                try await SettingsWindow.press("キャンセル", in: hako)
            }
        }

        @Test(arguments: [MacLook(.light, .white), MacLook(.dark, .black)])
        func welcome(_ look: MacLook) async throws {
            let mode = "\(look.mode)"
            try await withFirstStart(look: look) { hako in
                try await snap("welcome-hello-\(mode)", WelcomeWindow.frame(of: hako))
                try await Keyboard.press(.enter)
                try await waitStep(.login, hako)
                try await Keyboard.press(.enter)
                try await waitStep(.permissions, hako)
                try await snap("welcome-permissions-\(mode)", WelcomeWindow.frame(of: hako))
                try await WelcomeWindow.press("あとで", in: hako)
                try await waitStep(.hotkey, hako)
                try await snap("welcome-hotkey-\(mode)", WelcomeWindow.frame(of: hako))
                try await Keyboard.optionSpace()
                try await Task.sleep(for: .seconds(1))
            }
        }
    }
}

/// Prints a part of the screen, or all of it, as a JPEG in base64.
private func snap(_ name: String, _ frame: CGRect?) async throws {
    try await Task.sleep(for: .seconds(1))
    let folder = FileManager.default.temporaryDirectory
    let png = folder.appending(path: "\(name).png")
    let jpg = folder.appending(path: "\(name).jpg")
    var arguments = ["-x"]
    if let frame {
        let wide = frame.insetBy(dx: -12, dy: -12)
        arguments += [
            "-R\(Int(wide.minX)),\(Int(max(0, wide.minY))),\(Int(wide.width)),\(Int(wide.height))"
        ]
    }
    for (tool, words) in [
        ("/usr/sbin/screencapture", arguments + [png.path]),
        (
            "/usr/bin/sips",
            ["-s", "format", "jpeg", "-s", "formatOptions", "88", png.path, "--out", jpg.path]
        ),
    ] {
        let process = Process()
        process.executableURL = URL(filePath: tool)
        process.arguments = words
        process.standardOutput = FileHandle.nullDevice
        try process.run()
        process.waitUntilExit()
    }
    let text = try Data(contentsOf: jpg).base64EncodedString()
    var rest = Substring(text)
    while !rest.isEmpty {
        print("SHOT \(name) \(rest.prefix(3000))")
        rest = rest.dropFirst(3000)
    }
}
