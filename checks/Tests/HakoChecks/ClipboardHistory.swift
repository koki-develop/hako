import AppKit
import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let bold = #"{\rtf1\ansi {\b styled}}"#

/// What the history is called where the text is typed, and its selected row in the
/// launcher, without a hotkey and with its first one.
private let placeholder = "クリップボード履歴"
private let rowAlone = "\(placeholder) Hako"
private let row = "\(rowAlone) シフト コマンド V"

extension Checks {
    /// Keeping what is copied, and opening it with Shift+Command+V and from the
    /// launcher, with the permission it needs and without.
    @Suite struct ClipboardHistory {
        @Test("what was copied is listed, and still is after Hako starts again")
        func keeps() async throws {
            let listsAll = { (view: LauncherView) in
                view.names.count == 3 && view.names[0].hasPrefix("one.txt")
                    && view.names[2] == "text-copied"
            }
            try await withHistory { hako in
                try await copySlowly("text-copied", to: hako)
                try await copy { [NSPasteboardItem.of(.png, try png())] }
                let file = try folder().appending(path: "one.txt")
                try Data("a".utf8).write(to: file)
                try await copy { [file as NSURL] }
                try await TextEdit.typeInEmptyDocument("1")
                try await openHistory(hako, listsAll)
                try await pressHistory()
                try await Launcher.waitHidden(hako, "the same keys hide it")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard back")
            }
            try await withHistory(remembering: true) { hako in
                try await openHistory(hako, listsAll)
            }
        }

        @Test("it opens from the launcher, and pastes into the app the user came from")
        func fromTheLauncher() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await chooseHistory(hako)
                try await waitListed(hako) { $0.names == ["text-copied"] }
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1text-copied", in: hako, "TextEdit gets it")

                try await findHistory(hako)
                guard let middle = Accessibility.middle(ofRow: row, in: hako) else {
                    throw CheckFailure("the launcher has no row of the history")
                }
                try await Pointer.doubleClick(at: middle)
                try await Pointer.park()
                try await waitListed(hako) { $0.names == ["text-copied"] }
                try await holds("a double click leaves it open", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).count == 1
                }
            }
        }

        @Test("chosen in the launcher, Escape and its button go back to the text typed there")
        func back() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                let typed = { (view: LauncherView) in
                    view.input == "clipboard" && view.selected == row
                }
                let chooseAgain = {
                    try await Keyboard.press(.enter)
                    try await waitListed(hako) { $0.names == ["text-copied"] }
                }

                try await findHistory(hako)
                try await pause(.milliseconds(500), while: "the window takes the size of the list")
                let frame = try Launcher.frame(of: hako)
                try await chooseAgain()
                // Held down, it goes back once, and hides nothing after that.
                try await Keyboard.chord(.escape, [], repeats: 30)
                try await waitView(hako, "Escape goes back to the text typed", typed)
                try await wait(
                    for: "the launcher is where it was, and as large", in: hako,
                    seen: "\(String(describing: try? Launcher.frame(of: hako))), was \(frame)"
                ) { (try? Launcher.frame(of: hako)) == frame }

                try await chooseAgain()
                guard let button = backButton(hako), let input = Accessibility.inputFrame(in: hako)
                else { throw CheckFailure("the history has no button to go back") }
                try check(
                    abs(button.width - 28) <= 1 && abs(button.height - 28) <= 1
                        && abs(button.midY - input.midY) <= 1
                        && abs(button.minX - input.minX - 10) <= 1,
                    "it is as high as the middle of the input, at its start (\(button) in \(input))"
                )
                try await Pointer.click(at: CGPoint(x: button.midX, y: button.midY))
                try await Pointer.park()
                try await waitView(hako, "the button goes back to it too", typed)

                try await chooseAgain()
                try await Keyboard.optionSpace()
                try await waitView(hako, "Option+Space shows the launcher with it", typed)

                try await chooseAgain()
                try hako.openAgain()
                try await waitView(hako, "opening Hako again shows the launcher with it", typed)
                try await holds("the launcher stays", in: hako, for: .seconds(1)) {
                    Accessibility.view(of: hako).map(typed) ?? false
                }

                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher then")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard back")

                try await openHistory(hako, listing: ["text-copied"])
                try check(backButton(hako) == nil, "opened by its hotkey, it has no way back")
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides it")
            }
        }

        @Test("the latest copy is the first, and what is typed finds one, which Command+X deletes")
        func findsAndDeletes() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await copy("two-copied")
                try await TextEdit.typeInEmptyDocument("1")
                // The press comes sooner after it than Hako looks by itself.
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString("three-copied", forType: .string)
                try await pressHistory()
                try await waitListed(hako) {
                    $0.names == ["three-copied", "two-copied", "one-copied"]
                        && $0.selected == "three-copied"
                }

                try await Keyboard.type("two-copied")
                try await waitListed(hako) {
                    $0.names == ["two-copied"] && $0.selected == "two-copied"
                }
                try await Keyboard.press(.x, .maskCommand)
                try await waitListed(hako) { $0.names.isEmpty }
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides it")
                try await openHistory(hako, listing: ["three-copied", "one-copied"])
            }
        }

        @Test("that nothing is there, or found, is announced")
        func announcesNothing() async throws {
            try await withHistory { hako in
                let announcements = try await Announcements.start(hako)
                try await openHistory(hako, listing: [])
                try await wait(
                    for: "macOS is told that the history is empty", in: hako,
                    seen: "\(announcements.texts)"
                ) {
                    announcements.texts == ["履歴はありません"]
                }
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides it")

                try await copy("one-copied")
                try await openHistory(hako, listing: ["one-copied"])
                try await Keyboard.type("z")
                try await waitListed(hako) { $0.names.isEmpty }
                try await wait(
                    for: "macOS is told that nothing is found", in: hako,
                    seen: "\(announcements.texts)"
                ) {
                    announcements.texts == ["履歴はありません", "見つかりません"]
                }
            }
        }

        @Test("how long it is kept is chosen from a menu, and stays after Hako starts again")
        func period() async throws {
            try await withHistory { hako in
                try await openPeriod(hako)
                try check(
                    SettingsWindow.period(in: hako) == "1か月", "it is kept for a month at first")
                try await SettingsWindow.pressPeriod(in: hako)
                try await wait(for: "its menu opens", in: hako) { Menu.isOpen(in: hako) }
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await Pointer.park()
                try await wait(
                    for: "it is kept for the next in the menu", in: hako,
                    seen: "\(SettingsWindow.period(in: hako) as Any)"
                ) {
                    !Menu.isOpen(in: hako) && SettingsWindow.period(in: hako) == "3か月"
                }
                try await Record.wait(
                    for: "Hako keeps the choice", in: hako,
                    lines: "the clipboard history is kept for ThreeMonths from now on")
            }
            try await withHistory(remembering: true) { hako in
                try await openPeriod(hako)
                try check(SettingsWindow.period(in: hako) == "3か月", "the choice is still there")
            }
        }

        @Test("another hotkey opens it, also after Hako starts again, and none leaves the row")
        func hotkey() async throws {
            let pressed = Pressed.controlOptionK
            try await withHistory { hako in
                try await copy("text-copied")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await SettingsWindow.show(.clipboardHistory, in: hako)
                try await startChoosing(hako, of: .clipboardHistory)
                try await Keyboard.optionSpace()
                try await wait(for: "the settings say what has the keys", in: hako) {
                    (try? SettingsWindow.textFrame("オプション スペースはランチャーで使用中", in: hako)) != nil
                }
                try await pressed.press()
                try await waitHotkey(pressed.name, hako, of: .clipboardHistory)
            }
            try await withHistory(remembering: true) { hako in
                try await pressed.press()
                try await waitListed(hako) { $0.names == ["text-copied"] }
                try await pressed.press()
                try await Launcher.waitHidden(hako, "the same keys hide it")
                try await checkOpensNothing(hako)

                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await SettingsWindow.show(.clipboardHistory, in: hako)
                try await SettingsWindow.press(SettingsWindow.removesHotkey, in: hako)
                try await waitHotkey("なし", hako, of: .clipboardHistory)
                try await pressed.press()
                try await holds("no keys open it", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).isEmpty
                }
                try await chooseHistory(hako, in: rowAlone)
                try await waitListed(hako) { $0.names == ["text-copied"] }
            }
        }

        /// Hako waits for nothing when it quits, and SQLite undoes what was half
        /// written once the history is opened again.
        @Test("Hako quits without a crash while it writes, and the history is there after")
        func quitsWhileWriting() async throws {
            defer { NSPasteboard.general.clearContents() }
            let half = try Remembered.folder().appending(path: "clipboard/history.db-journal")
            let isHalfWritten = { FileManager.default.fileExists(atPath: half.path) }
            // Some are written before Hako has quit.
            var quitHalfway = 0
            for round in 1...8 where quitHalfway < 3 {
                try await withHistory(remembering: round > 1, start: .executable) { hako in
                    if round == 1 { try await copy("small-copied") }
                    // It takes some tenths of a second to write.
                    let large = "\(round) large-copied" + String(repeating: "a", count: 50_000_000)
                    NSPasteboard.general.clearContents()
                    try check(
                        NSPasteboard.general.setString(large, forType: .string),
                        "nothing was copied")
                    try await wait(
                        for: "Hako writes what was copied", in: hako, every: .milliseconds(1),
                        until: isHalfWritten)
                    try await hako.quit()
                    if isHalfWritten() { quitHalfway += 1 }
                }
            }
            try check(quitHalfway == 3, "Hako quit \(quitHalfway) times while it wrote, not 3")
            try await withHistory(remembering: true) { hako in
                // On top of what was written whole, which is too long to look at.
                try await copy("after-copied")
                try await openHistory(hako) {
                    $0.names.first == "after-copied" && $0.names.last == "small-copied"
                }
            }
        }

        @Test("nothing is kept without the permission, and it opens in the place of the history")
        func permission() async throws {
            try await withHistory(allowed: false) { hako in
                try await copy("before-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await pressHistory()
                try await waitAsked(hako, "Shift+Command+V")
                try PermissionsWindow.close(hako)
                try await PermissionsWindow.waitClosed(hako, "the permissions are closed")
                try await TextEdit.waitInFront(in: hako)
                try await findHistory(hako, in: "\(row) 権限が必要")
                try await Keyboard.press(.enter)
                try await waitAsked(hako, "the row in the launcher")
                try PermissionsWindow.close(hako)
                try await PermissionsWindow.waitClosed(hako, "the permissions are closed again")

                // Hako does not ask macOS until something is copied.
                try Permission.control.give()
                try TextEdit.activate()
                try await copy("allowed-copied")
                try await openHistory(hako, listing: ["allowed-copied"])
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1allowed-copied", in: hako, "it is pasted")

                try Permission.control.turnOff()
                try await copy("after-copied")
                try await Record.wait(
                    for: "the record says why neither copy was kept", in: hako,
                    lines: "did not keep copy [0-9]+: Hako may not control the apps$", count: 2)
                try await pressHistory()
                try await waitAsked(hako, "Shift+Command+V once it is taken back")
                try await PermissionsWindow.giveControl(hako)
                try await openHistory(hako, listing: ["allowed-copied"])
                try check(
                    PermissionsWindow.windows(of: hako).isEmpty, "the permissions are closed")
            }
        }
    }

    /// What is taken out of the clipboard history gets into the app the user came
    /// from.
    @Suite struct Pasting {
        @Test("Enter pastes a text with its styles, and with Shift without them")
        func text() async throws {
            try await withHistory { hako in
                try await copy(styled: "styled", rtf: bold)
                try await openEmptyStyledDocument()
                try await openHistory(hako, listing: ["styled"])
                // To the end of each line, as nothing of the copy is to follow.
                for line in [
                    "found copy [0-9]+$",
                    "read copy [0-9]+$",
                    "kept copy [0-9]+ as text, [0-9]+ ms after it was found$",
                    "the page got 1 clips of the history$",
                ] {
                    try await Record.wait(
                        for: "the record says what became of the copy", in: hako, lines: line)
                }
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "styled", in: hako, "Enter pastes the text")
                try check(Launcher.windows(of: hako).isEmpty, "the launcher is hidden")
                try check(try await isBold(), "the text is bold")

                try await openEmptyStyledDocument()
                // The copy of TextEdit, which told whether it is bold, comes first.
                try await openHistory(hako) { $0.names.first == "styled" }
                try await Keyboard.chord(.enter, .maskShift)
                try await TextEdit.wait(toHold: "styled", in: hako, "Shift+Enter pastes the text")
                try check(try await !isBold(), "the text has no styles")
            }
        }

        @Test("with Command it only goes on the clipboard, and what was taken is the latest")
        func copies() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await copy("two-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await openHistory(hako, listing: ["two-copied", "one-copied"])
                try await Keyboard.press(.down)
                try await Keyboard.chord(.enter, .maskCommand)
                try await Launcher.waitHidden(hako, "Command+Enter hides the launcher")
                try await Notice.waitShown(hako, "a notice says that it was copied")
                try check(onClipboard() == "one-copied", "it is on the clipboard")
                try await Notice.waitGone(hako, "the notice goes away")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "nothing is pasted")

                try await openHistory(hako, listing: ["one-copied", "two-copied"])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "12two-copied", in: hako, "the second is pasted")
                try await holds("no notice shows for it", in: hako, for: .seconds(1)) {
                    Notice.onScreen(of: hako) == nil
                }
                try await openHistory(hako, listing: ["two-copied", "one-copied"])
            }
        }

        @Test("a file that is gone is not copied, and no notice says it was")
        func fileGone() async throws {
            try await withHistory { hako in
                let file = try folder().appending(path: "gone.txt")
                try Data("a".utf8).write(to: file)
                try await copy { [file as NSURL] }
                try FileManager.default.removeItem(at: file)
                // The row says that the file is gone once Hako has looked for it.
                try await openHistory(hako) { $0.names.first?.hasPrefix("gone.txt") == true }
                try await Keyboard.chord(.enter, .maskCommand)
                try await holds("the launcher stays, with no notice", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).count == 1 && Notice.onScreen(of: hako) == nil
                }
            }
        }

        @Test("an image is pasted")
        func image() async throws {
            try await withHistory { hako in
                try await copy { [NSPasteboardItem.of(.png, try png())] }
                try await openEmptyStyledDocument(forImages: true)
                try await openHistory(hako, count: 1)
                try await Keyboard.press(.enter)
                try await TextEdit.wait(
                    toHold: "\u{fffc}", in: hako, "the image is in the document")
                try TextEdit.quit()
            }
        }

        @Test("files are pasted in the Finder")
        func files() async throws {
            try await withHistory { hako in
                let from = try folder()
                let to = try folder()
                let files = ["one.txt", "見積が.txt"].map { from.appending(path: $0) }
                for file in files { try Data("a".utf8).write(to: file) }
                try await copy { files as [NSURL] }
                try run("/usr/bin/open", [to.path])
                try await wait(for: "the Finder shows the folder") { Desktop.finderWindows() > 0 }
                try Desktop.activateFinder()
                try await wait(for: "the Finder is in front") { Desktop.isInFront("Finder") }
                try await openHistory(hako, count: 1)
                try await Keyboard.press(.enter)
                try await wait(
                    for: "both are there", in: hako, seen: "\((try? names(to)) ?? [])"
                ) { try names(to) == names(from) }
            }
        }

        @Test("a password is pasted in the browser")
        func browser() async throws {
            try await withHistory { hako in
                try await copy("secret")
                try await Browser.open(html: pageWithPassword, ready: "ready")
                try await openHistory(hako, listing: ["secret"])
                try await Keyboard.press(.enter)
                try await wait(
                    for: "the page has the password", in: hako, seen: Evidence.onScreenWindows()
                ) { ScreenWindow.onScreen().contains { $0.title == "it has 6" } }
            }
        }

        @Test("a key held down does nothing more in the app")
        func held() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                var expected = "1"
                for flags in [CGEventFlags(), .maskCommand] {
                    try await openHistory(hako, listing: ["text-copied"])
                    try await Keyboard.chord(.enter, flags, repeats: 30)
                    try await Launcher.waitHidden(hako, "the launcher hides once it is let go")
                    if flags.isEmpty { expected += "text-copied" }
                    try await pause(.seconds(1), while: "what else is typed")
                    try await TextEdit.wait(toHold: expected, in: hako, "it is pasted once")
                }
            }
        }

        @Test("it is pasted in the app before Hako when the user opened Hako")
        func opened() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try hako.openAgain()
                try await Launcher.waitShownOnceOpened(
                    hako, "opening Hako again shows the launcher")
                try await Keyboard.type("clipboard")
                try await waitView(hako, "the history is found first") { $0.selected == row }
                try await Keyboard.press(.enter)
                try await waitListed(hako) { $0.names == ["text-copied"] }
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1text-copied", in: hako, "TextEdit gets it")
            }
        }

        @Test("the answer to a calculation is pasted, and is in the history once, from Hako")
        func answer() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await calculate(hako)
                try await Keyboard.chord(.enter, .maskCommand)
                try await TextEdit.wait(toHold: "125.4 cm", in: hako, "Command+Enter pastes it")
                try await openHistory(hako, listing: ["25.4 cm", "one-copied"])
                try await wait(
                    for: "it is from Hako", in: hako, seen: "\(Accessibility.texts(in: hako))"
                ) { Accessibility.texts(in: hako).contains("Hako") }
                try await Keyboard.press(.down)
                try await wait(
                    for: "the other is not", in: hako, seen: "\(Accessibility.texts(in: hako))"
                ) { !Accessibility.texts(in: hako).contains("Hako") }
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides it")

                try await copy("two-copied")
                try await calculate(hako)
                try await Keyboard.press(.enter)
                try await Launcher.waitHidden(hako, "Enter hides the launcher")
                try check(onClipboard() == "25.4 cm", "it is on the clipboard")
                try await openHistory(hako, listing: ["25.4 cm", "two-copied", "one-copied"])
                try check(
                    try Record.text()?.contains("25.4") == false, "the record has no answer")
            }
        }

        @Test("without the permission an answer is not pasted, nor on the clipboard")
        func answerWithoutPermission() async throws {
            try await withHistory(allowed: false) { hako in
                try await copy("before-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await calculate(hako)
                try await Keyboard.chord(.enter, .maskCommand)
                try await waitAsked(hako, "Command+Enter")
                try check(onClipboard() == "before-copied", "the clipboard is as it was")

                try await PermissionsWindow.giveControl(hako)
                try PermissionsWindow.close(hako)
                try await PermissionsWindow.waitClosed(hako, "the permissions are closed")
                try await TextEdit.waitInFront(in: hako)
                try await calculate(hako)
                try await Keyboard.chord(.enter, .maskCommand)
                try await TextEdit.wait(toHold: "125.4 cm", in: hako, "Command+Enter pastes it")
            }
        }

        @Test("what was copied right before stays in the history")
        func rightBefore() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await openHistory(hako, listing: ["one-copied"])
                // The press comes sooner after it than Hako looks by itself.
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString("late-copied", forType: .string)
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1one-copied", in: hako, "the clip is pasted")
                try await openHistory(hako, listing: ["one-copied", "late-copied"])
            }
        }
    }
}

/// Waits until the permissions show in the place of the launcher, with the one that
/// is missing.
private func waitAsked(_ hako: Hako, _ why: String) async throws {
    try await PermissionsWindow.waitInFront(hako, "\(why) shows the permissions")
    try await wait(for: "the permission is not given", in: hako) {
        PermissionsWindow.switches(of: hako) == [false]
    }
    try check(Launcher.windows(of: hako).isEmpty, "the launcher does not show")
}

/// Starts Hako in the background, and waits until its history is open.
func withHistory(
    allowed: Bool = true, remembering: Bool = false, start: Start = .opened,
    before: () async throws -> Void = {}, _ body: (Hako) async throws -> Void
) async throws {
    if allowed { try Permission.control.give() } else { try Permission.control.forget() }
    defer { try? Permission.control.forget() }
    try await withHako(
        japanese + ["--login"], remembering: remembering, start: start, before: before
    ) { hako in
        try await Record.wait(
            for: "Hako listens for its hotkeys", in: hako, lines: "registered the global hotkeys")
        try await Record.wait(
            for: "the history is open", in: hako, lines: "opened the clipboard history")
        try await body(hako)
        let record = try Record.text() ?? ""
        // Every text these copy, but for the first two, has the first.
        for word in ["-copied", "styled", "secret", "見積", "one.txt"] {
            try check(!record.contains(word), "the record has what was copied: \(word)")
        }
    }
}

/// Opens the settings where they say how long the history is kept.
private func openPeriod(_ hako: Hako) async throws {
    try await MenuBar.choose("設定…", in: hako)
    try await SettingsWindow.waitInFront(hako, "the settings open")
    try await SettingsWindow.show(.clipboardHistory, in: hako)
}

/// Where the button that goes back from the history is, when it has one.
private func backButton(_ hako: Hako) -> CGRect? {
    Accessibility.keys(in: hako).first { $0.name == "戻る" }?.frame
}

/// Shift+Command+V, which shows the history and hides it.
func pressHistory() async throws {
    try await Keyboard.press(.v, [.maskShift, .maskCommand])
}

/// Checks that the first hotkey of the history opens nothing any more.
private func checkOpensNothing(_ hako: Hako) async throws {
    try await pressHistory()
    try await holds("Shift+Command+V opens nothing", in: hako, for: .seconds(2)) {
        Launcher.windows(of: hako).isEmpty
    }
}

/// Opens the history from its row in the launcher.
private func chooseHistory(_ hako: Hako, in row: String = row) async throws {
    try await findHistory(hako, in: row)
    try await Keyboard.press(.enter)
}

/// Has the launcher convert 10 inches, which selects the answer.
func calculate(_ hako: Hako) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await typeCalculation(hako)
}

/// Types it in the launcher that shows.
func typeCalculation(_ hako: Hako) async throws {
    try await Keyboard.type("10 inch to cm")
    try await waitView(hako, "the answer is in the first row, and selected") {
        $0.input == "10 inch to cm" && $0.selected == "25.4 cm"
    }
}

/// Finds the history in the launcher, where its row reads as `row`.
private func findHistory(_ hako: Hako, in row: String = row) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await Keyboard.type("clipboard")
    try await waitView(hako, "the history is found first") {
        $0.input == "clipboard" && $0.selected == row
    }
}

func openHistory(_ hako: Hako, listing names: [String]) async throws {
    try await openHistory(hako) { $0.names == names }
}

func openHistory(_ hako: Hako, count: Int) async throws {
    try await openHistory(hako) { $0.names.count == count }
}

private func openHistory(_ hako: Hako, _ lists: (LauncherView) -> Bool) async throws {
    try await pressHistory()
    try await waitListed(hako, lists)
}

func waitListed(_ hako: Hako, _ lists: (LauncherView) -> Bool) async throws {
    try await wait(
        for: "the history shows", in: hako,
        seen: """
            \(Accessibility.view(of: hako) as Any), \(Launcher.windows(of: hako).count) windows, \
            with \(Accessibility.texts(in: hako))
            """
    ) {
        Launcher.windows(of: hako).count == 1
            && Accessibility.view(of: hako).map { $0.placeholder == placeholder && lists($0) }
                == true
    }
}

/// Puts it on the clipboard as an app does, and waits until Hako has read it.
func copy(_ objects: () throws -> [any NSPasteboardWriting]) async throws {
    NSPasteboard.general.clearContents()
    try check(NSPasteboard.general.writeObjects(try objects()), "nothing was copied")
    try await pause(.seconds(1.5), while: "Hako reads what was copied")
}

func copy(_ text: String) async throws {
    try await copy { [text as NSString] }
}

private func copy(styled text: String, rtf: String) async throws {
    try await copy {
        let item = NSPasteboardItem()
        item.setData(Data(rtf.utf8), forType: .rtf)
        item.setString(text, forType: .string)
        return [item]
    }
}

/// As on a busy Mac, where the forms of a copy come one by one: the text comes once Hako
/// has seen one it does not keep. That is not a style, which macOS makes text from.
private func copySlowly(_ text: String, to hako: Hako) async throws {
    let clipboard = NSPasteboard.general
    let count = clipboard.clearContents()
    let ofItsOwn = NSPasteboard.PasteboardType("me.koki.hako.checks")
    try check(clipboard.setString("its own", forType: ofItsOwn), "nothing was copied")
    try await Record.wait(for: "Hako finds the copy", in: hako, lines: "found copy \(count)$")
    try await pause(.milliseconds(300), while: "Hako reads the form")
    try check(
        clipboard.changeCount == count && clipboard.setString(text, forType: .string),
        "the text was not added")
    try await pause(.seconds(1.5), while: "Hako reads the text")
}

func onClipboard() -> String? {
    NSPasteboard.general.string(forType: .string)
}

private func openEmptyStyledDocument(forImages: Bool = false) async throws {
    try TextEdit.quit()
    try await TextEdit.openDocument(rtf: #"{\rtf1\ansi }"#, holding: "", forImages: forImages)
    try await pause(.seconds(1), while: "TextEdit has the keyboard")
}

/// Whether the document is, as TextEdit copies it.
private func isBold() async throws -> Bool {
    let before = NSPasteboard.general.changeCount
    try await Keyboard.press(.a, .maskCommand)
    try await Keyboard.press(.c, .maskCommand)
    try await wait(for: "TextEdit copies") { NSPasteboard.general.changeCount != before }
    try await pause(.seconds(1), while: "Hako reads what was copied")
    let rtf = NSPasteboard.general.data(forType: .rtf) ?? Data()
    return String(decoding: rtf, as: UTF8.self).contains(/\\b(?![a-z])/)
}

private func folder() throws -> URL {
    let folder = FileManager.default.temporaryDirectory
        .appending(path: "hako-paste-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    return folder
}

private func names(_ folder: URL) throws -> [String] {
    try FileManager.default.contentsOfDirectory(atPath: folder.path)
        .map(\.precomposedStringWithCanonicalMapping).filter { !$0.hasPrefix(".") }.sorted()
}

func png() throws -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 40, pixelsHigh: 30, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)
    return try #require(bitmap?.representation(using: .png, properties: [:]))
}

extension NSPasteboardItem {
    static func of(_ type: NSPasteboard.PasteboardType, _ data: Data)
        -> NSPasteboardItem
    {
        let item = NSPasteboardItem()
        item.setData(data, forType: type)
        return item
    }
}

private let pageWithPassword = """
    <meta charset="utf-8"><input type="password" autofocus>
    <script>
    const input = document.querySelector("input");
    input.addEventListener("input", () => { document.title = `it has ${input.value.length}`; });
    const waiting = setInterval(() => {
        input.focus();
        if (document.hasFocus()) {
            clearInterval(waiting);
            document.title = "ready";
        }
    }, 100);
    </script>
    """
