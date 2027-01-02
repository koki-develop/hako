import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Pictures of the window to translate in, for a person to look at.
    @Suite struct PicturesOfTranslation {
        @Test(arguments: [MacLook.Mode.light, .dark])
        func shows(mode: MacLook.Mode) async throws {
            let answer =
                "新しい道具を開く人の多くは、すぐに使えることを期待しています。待つ時間は、最初の印象をそのまま左右します。\n\nだから、読み込みの画面を見せるより、先に何かを見せる方がうまくいきます。"
            let server = try ModelServer(saying: answer)
            try await server.start()
            defer { server.stop() }
            let start = { try AiFeatures.write(on: true) }
            let desktop: MacLook.Desktop = mode == .light ? .white : .black
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, desktop),
                environment: server.environment, before: start
            ) { hako in
                try await waitHotkeys(hako, starts: 1)
                try await openTheTranslation(hako)
                try await show("empty", mode)
                let text =
                    "Most people open a new tool expecting it to work right away. The time they wait shapes the first impression.\n\nSo showing something first works better than showing a loading screen."
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
                try await Keyboard.press(.v, .maskCommand)
                try await wait(for: "the text is written", in: hako) {
                    TranslationWindow.written(in: hako) == text
                }
                try await show("written", mode)
                try await Keyboard.press(.enter, .maskCommand)
                try await wait(
                    for: "it is translated", in: hako, timeout: .seconds(120),
                    seen: "\(TranslationWindow.texts(in: hako))"
                ) {
                    TranslationWindow.texts(in: hako).joined().contains("うまくいきます")
                }
                try await show("translated", mode)
                let window = try TranslationWindow.frame(of: hako)
                try await Pointer.click(at: CGPoint(x: window.minX + 455, y: window.minY + 27))
                try await show("languages", mode)
                try await Keyboard.press(.escape)
                try await Keyboard.press(.w, .maskCommand)
                try await TranslationWindow.waitClosed(hako, "it is closed")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings show")
                try await SettingsWindow.press("翻訳", in: hako)
                try await show("settings", mode)
            }
        }
    }
}

private func openTheTranslation(_ hako: Hako) async throws {
    try await showLauncher(hako)
    try await Keyboard.type("translate")
    try await waitView(hako, "the launcher finds the translation") {
        $0.input == "translate" && $0.selected == "翻訳 Hako"
    }
    try await Keyboard.press(.enter)
    try await TranslationWindow.waitInFront(hako, "the window to translate in shows")
}

private func show(_ name: String, _ mode: MacLook.Mode) async throws {
    try await Task.sleep(for: .seconds(1))
    let file = FileManager.default.temporaryDirectory.appending(path: "picture-\(name).png")
    try Screen.shootAll(to: file)
    print("PICTURE \(name)-\(mode.rawValue) \(try Data(contentsOf: file).base64EncodedString())")
}
