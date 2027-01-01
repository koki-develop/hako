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
                // Held down, Enter does not send it.
                try await pressEmoji()
                try await Emoji.wait(hako, "the emoji show")
                try await Keyboard.type("party popper")
                try await Emoji.wait(hako, "an emoji is found") { $0.selected == "クラッカー" }
                try await Keyboard.chord(.enter, [], repeats: 30)
                try await waitWritten(hako, "1text-copied2🎉")
                try await holdsWritten(hako, "1text-copied2🎉")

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

                try await InputSource.withJapanese {
                    try await composes(hako)
                }
            }
        }
    }
}

/// What an input method composes in the box is taken as typed once the launcher shows, as
/// macOS sees to in another app: it is there once, and is not sent.
private func composes(_ hako: Hako) async throws {
    // The box gets the keyboard anew. The hotkey hides the launcher, as an input method
    // that is still starting keeps Escape for itself.
    try await showLauncher(hako)
    try await Keyboard.optionSpace()
    try await Launcher.waitHidden(hako, "its hotkey hides the launcher")
    // n i h o n
    try await Keyboard.type(codes: [45, 34, 4, 31, 45])
    try await wait(for: "it is composed in the box", in: hako) {
        BotsWindow.written(in: hako).map { $0.hasPrefix("にほ") && $0.count == 3 } == true
    }

    try await showLauncher(hako)
    let composed = try #require(BotsWindow.written(in: hako))
    try check(composed.hasPrefix("にほ") && composed.count == 3, "it is in the box: \(composed)")
    try await Keyboard.press(.escape)
    try await Launcher.waitHidden(hako, "Escape hides the launcher")
    try await holdsWritten(hako, composed)

    // k a, composed in the box as the history shows.
    try await Keyboard.type(codes: [40, 0])
    try await waitWritten(hako, composed + "か")
    // The files and the image were taken after the text.
    try await openHistory(hako, count: 3)
    try await Keyboard.press(.down, times: 2)
    try await Keyboard.press(.enter)
    try await waitWritten(hako, composed + "かtext-copied")
    try await holdsWritten(hako, composed + "かtext-copied")

    // k a, in the history, which closes while that is composed.
    try await openHistory(hako, count: 3)
    try await Keyboard.type(codes: [40, 0])
    try await waitView(hako, "it is composed in the history") { $0.input == "か" }
    try await pressHistory()
    try await Launcher.waitHidden(hako, "Shift+Command+V hides the history")
    try await holdsWritten(hako, composed + "かtext-copied")
}

private func waitSearched(_ hako: Hako, _ text: String) async throws {
    try await wait(
        for: "the search has \(text)", in: hako, seen: SettingsWindow.searched(in: hako) ?? "none"
    ) { SettingsWindow.searched(in: hako) == text }
}

func waitWritten(_ hako: Hako, _ text: String) async throws {
    try await wait(
        for: "the box has \(text)", in: hako, seen: BotsWindow.written(in: hako) ?? "nothing"
    ) { BotsWindow.written(in: hako) == text }
}

private func holdsWritten(_ hako: Hako, _ text: String) async throws {
    try await holds("the box has \(text)", in: hako, for: .seconds(1)) {
        BotsWindow.written(in: hako) == text
    }
}
