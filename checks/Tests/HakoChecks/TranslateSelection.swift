import AppKit
import HakoDriver
import Testing

private let answer = "Wir sehen uns am Freitag."
private let text = "See you on Friday."

extension Checks {
    /// Translating what is selected in another app, with Command+J and from the launcher.
    @Suite struct TranslateSelection {
        @Test func showsACardBesideTheText() async throws {
            try await withModel(on: true) { hako in
                let announcements = try await Announcements.start(hako)
                try await TextEdit.typeInEmptyDocument(text)
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                // Claude Code is downloaded first.
                try await TranslationCard.waitShows(
                    answer, hako, "the card has the translation", timeout: .seconds(120))
                try await wait(for: "it is announced", in: hako, seen: "\(announcements.texts)") {
                    announcements.texts.contains(answer)
                }
                try await TextEdit.waitInFront(in: hako)

                NSPasteboard.general.clearContents()
                try await TranslationCard.press("訳文をコピー", in: hako)
                try await wait(for: "the translation is copied", in: hako) {
                    NSPasteboard.general.string(forType: .string) == answer
                }
                try await holds("the card stays", in: hako, for: .seconds(1)) {
                    TranslationCard.frame(of: hako) != nil
                }
                try await Keyboard.press(.escape)
                try await TranslationCard.waitClosed(hako, "Escape closes the card")
                // It went no further, and the text is selected still.
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(answer, hako, "the keys show it again")
                let window = try TextEdit.frame()
                try await Pointer.click(at: CGPoint(x: window.midX, y: window.maxY - 20))
                try await TranslationCard.waitClosed(hako, "a click elsewhere closes the card")
                try await TextEdit.wait(toHold: text, in: hako, "the text is as it was")
            }
        }

        /// Safari says nothing of a selection the way most apps do.
        @Test func leavesTheKeysToAnAppWithNothingSelected() async throws {
            let page = """
                <title>page-ready</title><p id=p style="font-size:20px">\(text)</p><script>
                onkeydown = (event) => {
                    if (event.metaKey && event.key === "j") document.title = "page-got-j";
                    if (event.key === "s") getSelection().selectAllChildren(p);
                };
                </script>
                """
            try await withModel(on: true) { hako in
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString("copied before", forType: .string)
                try await Browser.open(html: page, ready: "page-ready")
                defer { try? Browser.quit() }
                try await Keyboard.press(.j, .maskCommand)
                try await wait(
                    for: "the page gets the keys", in: hako, seen: Evidence.onScreenWindows()
                ) { ScreenWindow.onScreen().contains { $0.title == "page-got-j" } }
                try check(TranslationCard.frame(of: hako) == nil, "a card shows of nothing")

                try await Keyboard.type("s")
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    answer, hako, "the card has the translation", timeout: .seconds(120))
                try check(
                    NSPasteboard.general.string(forType: .string) == "copied before",
                    "what was copied before is gone")
                try await Keyboard.press(.escape)
                try await TranslationCard.waitClosed(hako, "Escape closes the card")
            }
        }

        @Test func fromTheLauncherOnceTheFeaturesAreOn() async throws {
            try await withModel(on: false) { hako in
                try await TextEdit.typeInEmptyDocument(text)
                try await Keyboard.press(.a, .maskCommand)
                try await showLauncher(hako)
                try await Keyboard.type("translate selection")
                try await waitView(hako, "the launcher finds it") {
                    $0.selected.hasPrefix("選択した文を翻訳 Hako")
                }
                try await Keyboard.press(.enter)
                try await AiWindow.waitAsks(hako)
                try await Keyboard.press(.enter)
                try await TranslationCard.waitShows(
                    answer, hako, "the card has the translation", timeout: .seconds(120))
                try await TextEdit.waitInFront(in: hako)
                try await Keyboard.press(.escape)
                try await TranslationCard.waitClosed(hako, "Escape closes the card")
            }
        }
    }
}

private func withModel(on: Bool, _ body: (Hako) async throws -> Void) async throws {
    let server = try ModelServer(saying: answer)
    try await server.start()
    defer { server.stop() }
    let start = { try AiFeatures.write(on: on) }
    try await withHako(
        japanese + ["--login"], environment: server.environment, before: start
    ) { hako in
        try await waitHotkeys(hako, starts: 1)
        try await body(hako)
    }
}
