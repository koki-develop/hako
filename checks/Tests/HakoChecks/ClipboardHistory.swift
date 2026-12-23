import AppKit
import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let bold = #"{\rtf1\ansi {\b styled}}"#

/// What the history is called where the text is typed, and its row in the launcher.
private let placeholder = "クリップボード履歴"
private let row = "\(placeholder) Hako"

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
                try await copy("text-copied")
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
                try check(
                    !Accessibility.launcher(of: hako, says: "許可が必要"),
                    "the row says that it needs a permission")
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

        @Test("takes pictures of the settings of the history")
        func pictures() async throws {
            let folder = FileManager.default.temporaryDirectory.appending(path: "pictures")
            try? FileManager.default.removeItem(at: folder)
            try FileManager.default.createDirectory(
                at: folder, withIntermediateDirectories: true)
            var taken: [URL] = []
            func shoot(_ name: String, _ hako: Hako) async throws {
                for mode in [MacLook.Mode.light, .dark] {
                    try await Appearance.setMode(mode)
                    try await pause(.seconds(1), while: "the settings are drawn")
                    let file = folder.appending(path: "\(name)-\(mode).png")
                    guard let window = SettingsWindow.windows(of: hako).first else {
                        throw CheckFailure("the settings do not show")
                    }
                    try Screen.shoot(window: window.id, to: file)
                    taken.append(file)
                }
                try await Appearance.setMode(.light)
            }
            func chooseDay(_ hako: Hako) async throws {
                try await SettingsWindow.pressPeriod(in: hako)
                try await wait(for: "its menu opens", in: hako) { Menu.isOpen(in: hako) }
                try await Keyboard.press(.up)
                try await Keyboard.press(.up)
                try await Keyboard.press(.enter)
                try await Pointer.park()
                try await wait(for: "the question shows", in: hako) { asks(hako) }
            }
            func asks(_ hako: Hako) -> Bool {
                (try? SettingsWindow.textFrame("1日以上前の履歴が 2 件あります", in: hako)) != nil
            }
            var failure: (any Error)?
            do {
                try await withHistory { hako in
                    try await copy("one-copied")
                    try await copy("two-copied")
                    try await openPeriod(hako)
                    try await shoot("page", hako)
                    try await SettingsWindow.pressPeriod(in: hako)
                    try await wait(for: "its menu opens", in: hako) { Menu.isOpen(in: hako) }
                    let file = folder.appending(path: "menu.png")
                    try Screen.shootAll(to: file)
                    taken.append(file)
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await Pointer.park()
                    try await wait(for: "3 months are chosen", in: hako) {
                        SettingsWindow.period(in: hako) == "3か月"
                    }
                    try await shoot("chosen", hako)
                    try await SettingsWindow.pressPeriod(in: hako)
                    try await wait(for: "its menu opens", in: hako) { Menu.isOpen(in: hako) }
                    try await Keyboard.press(.up)
                    try await Keyboard.press(.enter)
                    try await wait(for: "a month is chosen", in: hako) {
                        SettingsWindow.period(in: hako) == "1か月"
                    }
                    try await Keyboard.press(.tab)
                    try await Keyboard.press(.tab, .maskShift)
                    try await shoot("tab", hako)
                }
                try run("/usr/bin/sudo", ["systemsetup", "-setusingnetworktime", "off"])
                try moveClock("+2d")
                defer { try? moveClock("-2d") }
                try await withHistory(remembering: true) { hako in
                    try await openPeriod(hako)
                    try await chooseDay(hako)
                    try await shoot("question", hako)
                    try await Keyboard.press(.enter)
                    try await holds("Return answers nothing", in: hako, for: .seconds(1)) {
                        asks(hako)
                    }
                    try await Keyboard.press(.tab)
                    try await waitFocused("キャンセル", hako, "Tab is pressed")
                    try await Keyboard.press(.escape)
                    try await wait(for: "Escape closes the question", in: hako) { !asks(hako) }
                    try check(SettingsWindow.period(in: hako) == "1か月", "the period stays")
                    try check(SettingsWindow.isOnPeriod(in: hako), "the keyboard is back")

                    try await chooseDay(hako)
                    try await SettingsWindow.press("削除して変更", in: hako)
                    try await wait(for: "the period is changed", in: hako) {
                        SettingsWindow.period(in: hako) == "1日" && !asks(hako)
                    }
                    try SettingsWindow.close(hako)
                    try await openHistory(hako, listing: [])
                }
            } catch {
                failure = error
            }
            for file in taken {
                let small = file.deletingPathExtension().appendingPathExtension("jpg")
                try run(
                    "/usr/bin/sips",
                    [
                        "-s", "format", "jpeg", "-s", "formatOptions", "85", file.path, "--out",
                        small.path,
                    ])
                var rest = Substring(try Data(contentsOf: small).base64EncodedString())
                while !rest.isEmpty {
                    say("SHOT \(small.lastPathComponent) \(rest.prefix(4000))")
                    rest = rest.dropFirst(4000)
                }
            }
            if let failure { throw failure }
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
                    (try? SettingsWindow.textFrame("⌥ Space はランチャーで使用中", in: hako)) != nil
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
                try await startChoosing(hako, of: .clipboardHistory)
                try await Keyboard.press(.delete)
                try await waitHotkey("なし", hako, of: .clipboardHistory)
                try await pressed.press()
                try await holds("no keys open it", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).isEmpty
                }
                try await chooseHistory(hako)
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
                try await findHistory(hako)
                try check(
                    Accessibility.launcher(of: hako, says: "許可が必要"),
                    "the row does not say that it needs a permission")
                try await Keyboard.press(.enter)
                try await waitAsked(hako, "the row in the launcher")
                try PermissionsWindow.close(hako)
                try await PermissionsWindow.waitClosed(hako, "the permissions are closed again")

                // Hako does not ask macOS until something is copied.
                try Permission.give()
                try TextEdit.activate()
                try await copy("allowed-copied")
                try await openHistory(hako, listing: ["allowed-copied"])
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1allowed-copied", in: hako, "it is pasted")

                try Permission.turnOff()
                try await copy("after-copied")
                try await pressHistory()
                try await waitAsked(hako, "Shift+Command+V once it is taken back")
                try Permission.give()
                try await wait(for: "the switch turns on", in: hako) {
                    PermissionsWindow.switches(of: hako) == [true]
                }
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
                try check(onClipboard() == "one-copied", "it is on the clipboard")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "nothing is pasted")

                try await openHistory(hako, listing: ["one-copied", "two-copied"])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "12two-copied", in: hako, "the second is pasted")
                try await openHistory(hako, listing: ["two-copied", "one-copied"])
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
                try await openHistory(hako, listing: ["text-copied"])
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1text-copied", in: hako, "TextEdit gets it")
            }
        }

        @Test("nothing is taken for a window of Hako")
        func settings() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await copy("two-copied")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await openHistory(hako, listing: ["two-copied", "one-copied"])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await holds("the launcher stays", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).count == 1 && onClipboard() == "two-copied"
                }
            }
        }

        @Test("the answer to a calculation is pasted, and is in the history once, from Hako")
        func answer() async throws {
            // The history has the name of the app from the Hako that is installed.
            try await withTestApps(TestApps.init) { apps in
                try apps.installHako()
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

                try Permission.give()
                try await wait(for: "the switch turns on", in: hako) {
                    PermissionsWindow.switches(of: hako) == [true]
                }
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
private func withHistory(
    allowed: Bool = true, remembering: Bool = false, start: Start = .opened,
    _ body: (Hako) async throws -> Void
) async throws {
    if allowed { try Permission.give() } else { try Permission.forget() }
    defer { try? Permission.forget() }
    try await withHako(japanese + ["--login"], remembering: remembering, start: start) { hako in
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

/// Moves the clock of the Mac by as much.
private func moveClock(_ by: String) throws {
    let time = try run("/bin/date", ["-v\(by)", "+%m%d%H%M%Y.%S"])
    try run("/usr/bin/sudo", ["/bin/date", time])
}

/// Opens the settings where they say how long the history is kept.
private func openPeriod(_ hako: Hako) async throws {
    try await MenuBar.choose("設定…", in: hako)
    try await SettingsWindow.waitInFront(hako, "the settings open")
    try await SettingsWindow.show(.clipboardHistory, in: hako)
}

/// Shift+Command+V, which shows the history and hides it.
private func pressHistory() async throws {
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
private func chooseHistory(_ hako: Hako) async throws {
    try await findHistory(hako)
    try await Keyboard.press(.enter)
}

/// Has the launcher convert 10 inches, which selects the answer.
private func calculate(_ hako: Hako) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await Keyboard.type("10 inch to cm")
    try await waitView(hako, "the answer is in the first row, and selected") {
        $0.input == "10 inch to cm" && $0.selected == "25.4 cm"
    }
}

/// Finds the history in the launcher.
private func findHistory(_ hako: Hako) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await Keyboard.type("clipboard")
    try await waitView(hako, "the history is found first") {
        $0.input == "clipboard" && $0.selected.hasPrefix(row)
    }
}

func openHistory(_ hako: Hako, listing names: [String]) async throws {
    try await openHistory(hako) { $0.names == names }
}

private func openHistory(_ hako: Hako, count: Int) async throws {
    try await openHistory(hako) { $0.names.count == count }
}

private func openHistory(_ hako: Hako, _ lists: (LauncherView) -> Bool) async throws {
    try await pressHistory()
    try await waitListed(hako, lists)
}

func waitListed(_ hako: Hako, _ lists: (LauncherView) -> Bool) async throws {
    try await wait(
        for: "the history shows", in: hako,
        seen: "\(Accessibility.view(of: hako) as Any), \(Launcher.windows(of: hako).count) windows"
    ) {
        Launcher.windows(of: hako).count == 1
            && Accessibility.view(of: hako).map { $0.placeholder == placeholder && lists($0) }
                == true
    }
}

/// Puts it on the clipboard as an app does, and waits until Hako has read it.
private func copy(_ objects: () throws -> [any NSPasteboardWriting]) async throws {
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

private func onClipboard() -> String? {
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

private func png() throws -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 40, pixelsHigh: 30, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)
    return try #require(bitmap?.representation(using: .png, properties: [:]))
}

extension NSPasteboardItem {
    fileprivate static func of(_ type: NSPasteboard.PasteboardType, _ data: Data)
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
