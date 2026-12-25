import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Finding an extension in the launcher, and its screen. What its script answers and
    /// how it is run are checked by the tests of Rust and of the page.
    @Suite struct Extensions {
        @Test("Enter opens the screen of an extension, and Escape and the button go back from it")
        func goesInAndBack() async throws {
            try await withExtension { hako, _ in
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type(typed)
                try await waitView(hako, "the extension is found", isAtItems)
                try await waitIcon(hako)

                try await Keyboard.press(.enter)
                try await waitView(hako, "its screen shows, with nothing listed", isAtStart)
                try await Keyboard.type("zod")
                try await waitView(hako, "what its script answers is listed") {
                    $0.input == "zod" && $0.names.count == 2 && $0.selected.hasPrefix("zod one")
                        && $0.pointsAtSelected && $0.expanded
                }

                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await waitView(hako, "the list its action answers with shows") {
                    $0.input == "" && $0.names == ["next of zod"]
                }
                try await Keyboard.press(.escape)
                try await waitView(hako, "Escape goes back to the list before, as it was") {
                    $0.input == "zod" && $0.names.count == 2 && $0.selected == "zod two"
                }
                try await Keyboard.press(.escape)
                try await waitView(hako, "Escape goes back to the text typed", isAtItems)

                try await Keyboard.press(.enter)
                try await waitView(hako, "it opens again, with nothing of before", isAtStart)
                let button = Accessibility.keys(in: hako).first { $0.name == "戻る" }?.frame
                try await Pointer.click(
                    at: point(
                        button.map { CGPoint(x: $0.midX, y: $0.midY) }, "the button that goes back"
                    ))
                try await Pointer.park()
                try await waitView(hako, "the button goes back too", isAtItems)

                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher then")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard back")
            }
        }

        @Test("the actions of a row open a page, copy and run a script, and hide the launcher")
        func actions() async throws {
            try await withExtension { hako, made in
                try await search("wordone", hako)
                try await chooseAction("コピー", hako)
                try await Launcher.waitHidden(hako, "copying hides the launcher")
                try check(
                    NSPasteboard.general.string(forType: .string) == "wordone copied",
                    "the text of the action is copied")

                try await search("wordtwo", hako)
                try await chooseAction("書く", hako)
                try await Launcher.waitHidden(hako, "a script with nothing to show hides it")
                try check(made.written() == "wordtwo", "the script ran with what the row says")

                try await search("wordlater", hako)
                try await chooseAction("あとで書く", hako)
                try await Keyboard.press(.escape)
                try await waitView(hako, "Escape goes back to the text typed", isAtItems)
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher meanwhile")
                try check(made.written() == "wordtwo", "the script still runs")
                try await wait(for: "the script goes on to its end", in: hako) {
                    made.written() == "wordlater"
                }

                try await search("wordthree", hako)
                try await Keyboard.press(.enter)
                try await Launcher.waitHidden(hako, "opening a page hides the launcher")
                try await wait(for: "the browser is in front", in: hako) {
                    try Browser.isInFront()
                }
                try await Record.wait(
                    for: "the record says that a page opened", in: hako,
                    lines: "opened a page of the extension \(TestExtension.name)")

                let record = try Record.text() ?? ""
                try check(
                    !record.contains(/word(one|two|later|three)|127\.0\.0\.1/),
                    "the record has neither what was typed nor the address")
            }
        }

        @Test("an extension goes to the Trash once the user agrees, and is not listed any more")
        func uninstalls() async throws {
            try await withExtension { hako, made in
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type(typed)
                try await waitView(hako, "the extension is found", isAtItems)

                let action = "アンインストール…"
                let question = "「\(TestExtension.title)」をアンインストールしますか？"
                func isAsked() -> Bool { Accessibility.words(in: hako).contains(question) }
                try await chooseAction(action, hako)
                try await wait(for: "the launcher asks first", in: hako, until: isAsked)
                try await Keyboard.press(.escape)
                try await waitView(hako, "Escape goes back to the text typed", isAtItems)
                try check(made.isThere(), "the extension is there still")

                let trashed = try countInTrash()
                try await chooseAction(action, hako)
                try await wait(for: "the launcher asks again", in: hako, until: isAsked)
                // A key pressed as the question shows does nothing.
                try await pause(.seconds(1))
                try await Keyboard.press(.enter)
                try await waitView(hako, "the text typed finds it no more") {
                    $0.input == typed && $0.placeholder != TestExtension.title && $0.drawn == 0
                }
                try check(!made.isThere(), "the extension is gone from its folder")
                try await wait(
                    for: "it is in the Trash, which had \(trashed) things", in: hako,
                    seen: "\((try? countInTrash()) ?? -1) things"
                ) {
                    try countInTrash() == trashed + 1
                }
                try await Record.wait(
                    for: "the record says that it went", in: hako,
                    lines: "moved the extension \(TestExtension.name) to the Trash")
            }
        }

        @Test("the clipboard history opens over it, and what is taken is searched for")
        func pastes() async throws {
            let made = try TestExtension()
            defer { made.remove() }
            try await withHistory { hako in
                try await copy("zod-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await search("npm", hako)
                try await Keyboard.press(.a, .maskCommand)
                try await pressOver(hako, listing: ["zod-copied"])
                try await Keyboard.press(.enter)
                try await Over.waitClosed(hako, "Enter closes the history alone")
                try await waitView(hako, "what was pasted is searched for") {
                    $0.placeholder == TestExtension.title && $0.input == "zod-copied"
                        && $0.selected.hasPrefix("zod-copied one")
                }
            }
        }

        @Test("what a script says as it fails shows in the place of the list")
        func fails() async throws {
            try await withExtension { hako, _ in
                hako.expectedErrors.append("the extension \(TestExtension.name) failed")
                try await search("zod", hako)
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.type("fails")
                try await waitView(hako, "it shows, without the rows of before") {
                    $0.input == "fails" && $0.names.isEmpty
                        && Accessibility.texts(in: hako).contains(TestExtension.failure)
                }
            }
        }
    }
}

/// What finds the extension.
private let typed = "hakocheckext"

private func isAtItems(_ view: LauncherView) -> Bool {
    view.input == typed && view.selected == TestExtension.title
        && view.placeholder != TestExtension.title
}

private func isAtStart(_ view: LauncherView) -> Bool {
    view.placeholder == TestExtension.title && view.input == "" && view.names.isEmpty
}

private func withExtension(_ body: (Hako, TestExtension) async throws -> Void) async throws {
    let made = try TestExtension()
    defer { made.remove() }
    try await withHakoOverTextEdit(japanese) { hako in try await body(hako, made) }
}

/// Opens the extension and types in it.
private func search(_ text: String, _ hako: Hako) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await waitView(hako, "nothing of before is typed") {
        $0.input == "" && $0.placeholder != TestExtension.title
    }
    try await Keyboard.type(typed)
    try await waitView(hako, "the extension is found", isAtItems)
    try await Keyboard.press(.enter)
    try await waitView(hako, "its screen shows", isAtStart)
    try await Keyboard.type(text)
    try await waitView(hako, "what its script answers is listed") {
        $0.input == text && $0.selected.hasPrefix("\(text) one")
    }
}

private func chooseAction(_ name: String, _ hako: Hako) async throws {
    try await Keyboard.press(.k, .maskCommand)
    try await wait(for: "the actions show", in: hako) {
        Accessibility.frame(ofAction: name, in: hako) != nil
    }
    let frame = Accessibility.frame(ofAction: name, in: hako)
    try await Pointer.click(at: point(frame.map { CGPoint(x: $0.midX, y: $0.midY) }, name))
    try await Pointer.park()
}

/// Waits until the icon of the extension is drawn. The Macs of CI with macOS 27 leave the
/// page out of pictures.
private func waitIcon(_ hako: Hako) async throws {
    if #available(macOS 27, *) { return }
    let magenta = { try Picture.screen().magenta().count }
    try await wait(
        for: "the icon of the extension is drawn in its row", in: hako,
        seen: "\((try? magenta()) ?? 0) pixels of its colour"
    ) {
        try magenta() >= 200
    }
}
