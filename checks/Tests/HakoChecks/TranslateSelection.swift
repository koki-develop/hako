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
                try await TextEdit.place(CGRect(x: 200, y: 120, width: 600, height: 500))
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
                guard let card = TranslationCard.frame(of: hako) else {
                    throw CheckFailure("the card did not stay")
                }
                // On the first word, which the keys are for from then on.
                try await Pointer.doubleClick(at: CGPoint(x: card.minX + 28, y: card.minY + 24))
                try await Keyboard.press(.c, .maskCommand)
                try await wait(
                    for: "the word is copied", in: hako,
                    seen: NSPasteboard.general.string(forType: .string) ?? "nothing"
                ) { NSPasteboard.general.string(forType: .string) == "Wir" }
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

        /// Firefox says nothing of what is selected, and is asked to copy it.
        @Test func putsTheClipboardBackAfterAnAppCopied() async throws {
            let page = """
                <title>page-ready</title><p id=p style="font-size:20px">\(text)</p><script>
                onkeydown = (event) => {
                    if (event.key === "s") getSelection().selectAllChildren(p);
                };
                </script>
                """
            try await withModel(on: true) { hako in
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString("copied before", forType: .string)
                let firefox = try await Firefox(html: page, ready: "page-ready")
                defer { firefox.quit() }
                try await Keyboard.type("s")
                // Someone who sees nothing yet presses again.
                try await Keyboard.press(.j, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    answer, hako, "the card has the translation", timeout: .seconds(120))
                try await holds("what was copied before is there", in: hako, for: .seconds(2)) {
                    NSPasteboard.general.string(forType: .string) == "copied before"
                }
                try check(TranslationCard.frame(of: hako) != nil, "the card did not stay")
                try await Keyboard.press(.escape)
                try await TranslationCard.waitClosed(hako, "Escape closes the card")
                let kept = try filesWith([text])
                try check(kept.isEmpty, "the text is in \(kept)")
            }
        }

        @Test func goesWithTheText() async throws {
            let page = """
                <title>page-ready</title><body style="height:6000px;margin:0">
                <p id=p style="position:absolute;top:200px;font-size:20px">\(text)</p><script>
                onkeydown = () => getSelection().selectAllChildren(p);
                </script>
                """
            try await withModel(on: true) { hako in
                try await Browser.open(html: page, ready: "page-ready")
                defer { try? Browser.quit() }
                try await Keyboard.type("s")
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    answer, hako, "the card has the translation", timeout: .seconds(120))
                guard let first = TranslationCard.frame(of: hako),
                    let window = ScreenWindow.onScreen().first(where: { $0.title == "page-ready" })
                else { throw CheckFailure("the card or the page is gone") }
                // Safari was just started, and the pointer is elsewhere.
                try check(
                    first.minX < window.frame.minX + 16,
                    "the card is at \(first), not at the text in \(window.frame)")
                let middle = CGPoint(x: window.frame.midX, y: window.frame.maxY - 60)
                let scroll = { (pixels: Int32, top: CGFloat?, what: String) in
                    try await Pointer.wheel(at: middle, pixels: pixels)
                    try await wait(
                        for: what, in: hako,
                        seen: "\(String(describing: TranslationCard.frame(of: hako))) from \(first)"
                    ) {
                        let at = TranslationCard.frame(of: hako)?.minY
                        // A page can be between two points.
                        return at == top || abs((at ?? 0) - (top ?? .infinity)) <= 1
                    }
                }
                try await scroll(-40, first.minY - 40, "the card goes up with the text")
                try await scroll(-3000, nil, "it is out of sight with the text")
                try await scroll(4000, first.minY, "it is back with the text")
                try await Keyboard.press(.escape)
                try await TranslationCard.waitClosed(hako, "Escape closes the card")

                try await TextEdit.typeInEmptyDocument(text)
                let place = CGRect(x: 200, y: 120, width: 500, height: 300)
                try await TextEdit.place(place)
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(answer, hako, "it is translated in TextEdit")
                let before = TranslationCard.frame(of: hako)
                try await TextEdit.place(place.offsetBy(dx: 70, dy: 50))
                try await wait(
                    for: "the card goes with the window", in: hako,
                    seen: "\(String(describing: TranslationCard.frame(of: hako)))"
                ) { TranslationCard.frame(of: hako) == before?.offsetBy(dx: 70, dy: 50) }
                // TextEdit offers to correct a letter on its own, and does not quit then.
                try await Keyboard.press(.delete)
                try await TranslationCard.waitClosed(hako, "it closes once the text is another")
            }
        }

        @Test func replacesTheTextWhereTheUserWrites() async throws {
            try await withModel(on: true) { hako in
                try await TextEdit.typeInEmptyDocument(text)
                try await replaceAndTakeBack(hako, "TextEdit") {
                    try await TextEdit.wait(toHold: $0, in: hako, $1)
                }

                let page = """
                    <title>\(text)</title><textarea id=t style="width:600px;height:80px">\(text)</textarea>
                    <script>t.focus(); oninput = () => { document.title = t.value }</script>
                    """
                try await Browser.open(html: page, ready: text)
                defer { try? Browser.quit() }
                try await replaceAndTakeBack(hako, "Safari") { text, what in
                    try await wait(for: what, in: hako, seen: Evidence.onScreenWindows()) {
                        ScreenWindow.onScreen().contains { $0.title == text }
                    }
                }
            }
        }

        /// The text stays selected in TextEdit while its field for a search has the keyboard.
        @Test func pastesNothingInAnotherField() async throws {
            try await withModel(on: true, after: 3) { hako in
                try await TextEdit.typeInEmptyDocument(text)
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                try await wait(for: "the card shows", in: hako, timeout: .seconds(60)) {
                    TranslationCard.frame(of: hako) != nil
                }
                try await Keyboard.press(.f, .maskCommand)
                try await TranslationCard.waitShows(
                    answer, hako, "it is translated", timeout: .seconds(120))
                try await TranslationCard.waitToPress("置き換える", in: hako)
                try await TranslationCard.press("置き換える", in: hako)
                try await TranslationCard.waitShows(
                    "置き換えに失敗しました。", hako, "the card says so")
                try await Keyboard.type("x")
                try await TranslationCard.waitClosed(hako, "a key closes the card")
                try await TextEdit.wait(toHold: text, in: hako, "the text is as it was")

                let page = """
                    <title>\(text) / other</title><textarea id=t>\(text)</textarea><textarea id=o>other</textarea>
                    <script>t.select(); oninput = () => { document.title = `${t.value} / ${o.value}` }</script>
                    """
                try await Browser.open(html: page, ready: "\(text) / other")
                defer { try? Browser.quit() }
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                try await wait(for: "the card shows in Safari", in: hako) {
                    TranslationCard.frame(of: hako) != nil
                }
                try await Keyboard.press(.tab)
                try await TranslationCard.waitClosed(hako, "the next field closes the card")
                try await holds("both fields are as they were", in: hako, for: .seconds(4)) {
                    ScreenWindow.onScreen().contains { $0.title == "\(text) / other" }
                }
            }
        }

        private func replaceAndTakeBack(
            _ hako: Hako, _ app: String, waitToHold: (String, String) async throws -> Void
        ) async throws {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString("copied before", forType: .string)
            try await Keyboard.press(.a, .maskCommand)
            try await Keyboard.press(.j, .maskCommand)
            try await TranslationCard.waitShows(
                answer, hako, "the card shows in \(app)", timeout: .seconds(120))
            try await TranslationCard.waitToPress("置き換える", in: hako)
            let before = TranslationCard.frame(of: hako)
            try await Keyboard.press(.enter)
            try await waitToHold(answer, "Enter replaces the text in \(app)")
            try await wait(for: "what was copied before is back", in: hako) {
                NSPasteboard.general.string(forType: .string) == "copied before"
            }
            try await wait(for: "the card is small", in: hako) {
                TranslationCard.frame(of: hako).map { $0.width < 200 } ?? false
            }
            // Both texts are of one line.
            let after = TranslationCard.frame(of: hako)
            try check(
                abs((after?.minY ?? 0) - (before?.minY ?? .infinity)) < 8,
                "the card went from \(String(describing: before)) to \(String(describing: after))")
            try await TranslationCard.press("取り消す", in: hako)
            try await waitToHold(text, "the text is back in \(app)")
            try await TranslationCard.waitClosed(hako, "the card is gone")
        }

        @Test func fromTheLauncherOnceTheFeaturesAreOn() async throws {
            try await withModel(on: false) { hako in
                try await TextEdit.typeInEmptyDocument(text)
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                try await holds("the keys do nothing of Hako", in: hako, for: .seconds(1)) {
                    TranslationCard.frame(of: hako) == nil && AiWindow.heading(in: hako).isEmpty
                }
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

private func withModel(
    on: Bool, after delay: Double = 0, _ body: (Hako) async throws -> Void
) async throws {
    let server = try ModelServer(saying: answer, after: delay)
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
