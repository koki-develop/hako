import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Translating, with the real Claude Code and a server in the place of the model.
    @Suite struct Translation {
        /// The text stays until Hako quits, also when it restarts, and is kept nowhere.
        @Test func translatesWhatIsWritten() async throws {
            let answer = "Wir sehen uns am Freitag."
            let server = try ModelServer(saying: answer)
            try await server.start()
            defer { server.stop() }
            let start = { try AiFeatures.write(on: true) }
            try await withHako(
                japanese + ["--login"], environment: server.environment, before: start
            ) { hako in
                try await waitHotkeys(hako, starts: 1)
                try await openTranslation(hako)
                let text = "See you on Friday."
                try await Keyboard.type(text)
                try await waitWritten(text, hako, "the text is written")
                try await Keyboard.press(.enter, .maskCommand)
                // Claude Code is downloaded first.
                try await waitShows(answer, hako, "it is translated", timeout: .seconds(120))

                NSPasteboard.general.clearContents()
                try await Keyboard.press(.c, [.maskCommand, .maskShift])
                try await wait(for: "the translation is copied", in: hako) {
                    NSPasteboard.general.string(forType: .string) == answer
                }

                let place = CGRect(x: 60, y: 80, width: 700, height: 360)
                try await TranslationWindow.place(place, in: hako)
                try await Keyboard.press(.w, .maskCommand)
                try await TranslationWindow.waitClosed(hako, "Command+W closes the window")
                try await openTranslation(hako)
                try await waitShows(answer, hako, "the translation is still there")
                let at = try TranslationWindow.frame(of: hako)
                try check(at == place, "it opens at \(at), not at \(place)")
                try check(
                    TranslationWindow.selected(in: hako) == text,
                    "the text is not selected: \(TranslationWindow.selected(in: hako) ?? "")")
                try await Keyboard.type("Tomorrow.")
                try await waitWritten("Tomorrow.", hako, "the new text takes its place")
                try await waitShows(answer, hako, "the translation of before is there still")

                try await MenuBar.choose("Hako を再起動", in: hako)
                try await hako.waitReplaced("Hako restarts without asking")
                try await waitHotkeys(hako, starts: 2)
                try await TranslationWindow.waitInFront(hako, "the window is there again")
                try await waitWritten("Tomorrow.", hako, "the text is there again")

                let record = try Record.text() ?? ""
                let kept = try filesWith([text, answer, "Tomorrow."])
                try check(kept.isEmpty, "the text or its translation is in \(kept)")
                try check(
                    ![text, answer, "Tomorrow."].contains(where: record.contains),
                    "the text or its translation is in the record")
                try await wait(
                    for: "nothing of the AI features runs", in: hako,
                    seen: (try? AiFeatures.processes()) ?? "?"
                ) { try AiFeatures.processes().isEmpty }
            }
        }
    }
}

private func openTranslation(_ hako: Hako) async throws {
    try await showLauncher(hako)
    try await Keyboard.type("translate")
    try await waitView(hako, "the launcher finds the translation") {
        $0.input == "translate" && $0.selected == "翻訳 Hako"
    }
    try await Keyboard.press(.enter)
    try await TranslationWindow.waitInFront(hako, "the window to translate in shows")
}

private func waitWritten(_ text: String, _ hako: Hako, _ what: String) async throws {
    try await wait(
        for: what, in: hako, seen: TranslationWindow.written(in: hako) ?? "no box"
    ) { TranslationWindow.written(in: hako) == text }
}

private func waitShows(
    _ text: String, _ hako: Hako, _ what: String, timeout: Duration = patience
) async throws {
    try await wait(
        for: what, in: hako, timeout: timeout, seen: "\(TranslationWindow.texts(in: hako))"
    ) { TranslationWindow.texts(in: hako).contains(text) }
}

/// The files of Hako and of Claude Code that have one of the texts, but for Claude Code itself.
private func filesWith(_ texts: [String]) throws -> [String] {
    let home = FileManager.default.homeDirectoryForCurrentUser
    let folders = [
        try Remembered.folder(), home.appending(path: ".claude"),
        home.appending(path: ".claude.json"),
        home.appending(path: "Library/Caches/claude-cli-nodejs"),
        FileManager.default.temporaryDirectory.appending(path: "hako-asks"),
    ].filter { FileManager.default.fileExists(atPath: $0.path) }
    var found: [String] = []
    for folder in folders {
        let files = FileManager.default.enumerator(
            at: folder, includingPropertiesForKeys: [.isRegularFileKey])
        let all = [folder] + (files?.compactMap { $0 as? URL } ?? [])
        for file in all where !file.path.contains("/claude-code/") {
            guard let data = try? Data(contentsOf: file) else { continue }
            if texts.contains(where: { data.range(of: Data($0.utf8)) != nil }) {
                found.append(file.path)
            }
        }
    }
    return found
}
