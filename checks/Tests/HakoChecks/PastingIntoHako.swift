import AppKit
import HakoDriver
import Testing

extension Checks {
    /// What is taken in the launcher goes into a window of Hako as into that of any app.
    @Suite struct PastingIntoHako {
        @Test("a text and an answer are pasted into the settings, and nothing where no text goes")
        func settings() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await copy("two-copied")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await openHistory(hako, listing: ["two-copied", "one-copied"])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await Launcher.waitHidden(hako, "the launcher hides over the settings")
                try await SettingsWindow.waitInFront(hako, "the settings have the keyboard")
                try check(onClipboard() == "one-copied", "it is on the clipboard")

                try await SettingsWindow.show(.apps, in: hako)
                try await openHistory(hako, listing: ["one-copied", "two-copied"])
                try await Keyboard.press(.enter)
                try await waitSearched(hako, "one-copied")
                try await calculate(hako)
                try await Keyboard.chord(.enter, .maskCommand)
                try await waitSearched(hako, "one-copied25.4 cm")
            }
        }

        @Test("a text, an image and files are pasted into what is written to a Bot")
        func bots() async throws {
            let folder = URL(filePath: "/tmp/pasted-\(UUID())", directoryHint: .isDirectory)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            defer { try? FileManager.default.removeItem(at: folder) }
            let files = ["one.png", "two.log"].map { folder.appending(path: $0) }
            for file in files { try png().write(to: file) }
            let server = try ModelServer(saying: "Fine, thanks.", uses: [])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let before: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Said before."], did: [], server: server)
            }
            try await withHistory(before: before) { hako in
                try await copy { files as [NSURL] }
                try await copy { [NSPasteboardItem.of(.png, try png())] }
                try await copy("text-copied")
                try await openBots(hako)
                try await waitText("Said before.", hako, "it shows what was said before")

                try await Keyboard.type("1")
                try await openHistory(hako, count: 3)
                try await Keyboard.press(.enter)
                try await waitWritten(hako, "1text-copied")
                try await Keyboard.type("2")
                try await waitWritten(hako, "1text-copied2")

                try await openHistory(hako, count: 3)
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await Launcher.waitHidden(hako, "the launcher hides")
                // One of these is in the conversation already.
                try await openHistory(hako, count: 3)
                try await Keyboard.press(.enter)
                try await waitButton("画像2、画像", hako)

                try await openHistory(hako, count: 3)
                try await Keyboard.press(.down, times: 2)
                try await Keyboard.press(.enter)
                try await waitButton("one.png、画像", hako)
                try await waitButton("two.log、ファイル", hako)
                try await empty(hako)

                let said = try BotsWindow.textFrame("Said before.", in: hako)
                try await Pointer.click(at: CGPoint(x: said.midX, y: said.midY))
                try await Pointer.park()
                say("PROBE focused \(BotsWindow.focused(in: hako))")
                try await Keyboard.press(.v, .maskCommand)
                try await pause(.seconds(1), while: "PROBE")
                say("PROBE by keys \(BotsWindow.written(in: hako) ?? "-")")
                try await openHistory(hako, count: 3)
                try await Keyboard.press(.down, times: 2)
                try await Keyboard.press(.enter)
                try await pause(.seconds(1), while: "PROBE")
                say("PROBE no input \(BotsWindow.written(in: hako) ?? "-")")
                try await click(try BotsWindow.boxFrame(in: hako))
                if BotsWindow.written(in: hako)?.isEmpty == false { try await empty(hako) }

                try await InputSource.withJapanese {
                    // The box gets the keyboard anew.
                    try await showLauncher(hako)
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape hides the launcher")
                    // n i h o n
                    try await Keyboard.type(codes: [45, 34, 4, 31, 45])
                    try await wait(for: "it is composed", in: hako) {
                        BotsWindow.written(in: hako)?.hasPrefix("に") == true
                    }
                    say("PROBE composed \(BotsWindow.written(in: hako) ?? "-")")
                    try await openHistory(hako, count: 3)
                    say("PROBE under \(BotsWindow.written(in: hako) ?? "-")")
                    try await Keyboard.press(.enter)
                    try await pause(.seconds(2), while: "PROBE")
                    say("PROBE after \(BotsWindow.written(in: hako) ?? "-")")
                    try await Keyboard.type(codes: [40, 0])
                    try await pause(.seconds(1), while: "PROBE")
                    say("PROBE typed on \(BotsWindow.written(in: hako) ?? "-")")
                }
                // A window put away in the Dock takes nothing, and no error is recorded.
                try await Keyboard.press(.m, .maskCommand)
                try await pause(.seconds(2), while: "PROBE")
                say("PROBE front \(try Desktop.frontmostApp())")
                try await openHistory(hako, count: 3)
                try await Keyboard.press(.enter)
                try await Launcher.waitHidden(hako, "the launcher hides")
                try await pause(.seconds(2), while: "PROBE")
            }
        }

        @Test func probeTextEdit() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await InputSource.withJapanese {
                    try await showLauncher(hako)
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape hides the launcher")
                    try await Keyboard.type(codes: [45, 34, 4, 31, 45])
                    try await pause(.seconds(1), while: "PROBE")
                    say("PROBE te composed \(TextEdit.text() ?? "-")")
                    try await openHistory(hako, count: 1)
                    say("PROBE te under \(TextEdit.text() ?? "-")")
                    try await Keyboard.press(.enter)
                    try await pause(.seconds(2), while: "PROBE")
                    say("PROBE te after \(TextEdit.text() ?? "-")")
                    try await Keyboard.type(codes: [40, 0])
                    try await pause(.seconds(1), while: "PROBE")
                    say("PROBE te typed on \(TextEdit.text() ?? "-")")
                }
            }
        }
    }
}

private func waitSearched(_ hako: Hako, _ text: String) async throws {
    try await wait(
        for: "the search has \(text)", in: hako, seen: SettingsWindow.searched(in: hako) ?? "none"
    ) { SettingsWindow.searched(in: hako) == text }
}

private func waitWritten(_ hako: Hako, _ text: String) async throws {
    try await wait(
        for: "the box has \(text)", in: hako, seen: BotsWindow.written(in: hako) ?? "nothing"
    ) { BotsWindow.written(in: hako) == text }
}
