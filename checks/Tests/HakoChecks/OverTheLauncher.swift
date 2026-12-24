import AppKit
import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let placeholder = "クリップボード履歴"

extension Checks {
    /// The clipboard history over the launcher, which Shift+Command+V shows while the
    /// launcher shows its items: what is taken is pasted into the input of the launcher.
    @Suite struct OverTheLauncher {
        @Test("what is taken goes where the cursor is in the launcher, which stays")
        func pastes() async throws {
            try await withHistory { hako in
                try await copy("one\ntwo\nthree-copied\n")
                try await copy("zod-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await showLauncher(hako, typing: "npm ")
                try await pressOver(hako, listing: ["zod-copied", lines])
                let launcher = try Launcher.frame(of: hako)
                let over = try #require(Over.window(of: hako)).frame
                try check(
                    over.minX == launcher.minX + Over.offset.x
                        && over.minY == launcher.minY + Over.offset.y && over.size == Over.size,
                    "it is right of and below the corner of the launcher (\(over), \(launcher))")
                let under = Accessibility.view(of: hako)?.input
                try check(
                    under == "npm ", "what was typed is still in the launcher (\(under as Any))")

                try await Keyboard.press(.enter)
                try await Over.waitClosed(hako, "Enter closes the history alone")
                try await waitInput(hako, "npm zod-copied", "it is pasted after what was typed")
                try check(onClipboard() == "zod-copied", "it is on the clipboard")
                try await Keyboard.type("x")
                try await waitInput(hako, "npm zod-copiedx", "the launcher has the keyboard")

                // In the middle of the text, lines become one.
                try await Keyboard.press(.left)
                try await pressOver(hako, listing: ["zod-copied", lines])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await waitInput(
                    hako, "npm zod-copiedone two three-copiedx", "it is pasted at the cursor")

                // What is selected gives way to it, and what was taken is the latest.
                try await Keyboard.press(.right, .maskShift)
                try await pressOver(hako, listing: [lines, "zod-copied"])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await waitInput(
                    hako, "npm zod-copiedone two three-copiedzod-copied",
                    "it takes the place of what was selected")

                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher")
                try await showLauncher(hako, typing: "")
                try await pressOver(hako, listing: ["zod-copied", lines])
                try await Keyboard.press(.enter)
                try await waitInput(hako, "zod-copied", "it is pasted into an empty input too")
                try await leave(hako, toHold: "12")
                let record = try Record.text() ?? ""
                try check(
                    !record.contains("npm") && !record.contains("zod-copied"),
                    "the record has neither what was typed nor what was pasted")
            }
        }

        @Test("Escape, its hotkey and the hotkey of the launcher close it alone")
        func closes() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await showLauncher(hako, typing: "a")
                let ways: [(String, () async throws -> Void)] = [
                    ("Escape, held down,", { try await Keyboard.chord(.escape, [], repeats: 30) }),
                    ("Shift+Command+V", { try await pressHistory() }),
                    ("Option+Space", { try await Keyboard.optionSpace() }),
                ]
                var typed = "a"
                for (name, close) in ways {
                    try await pressOver(hako, listing: ["text-copied"])
                    // What is typed there looks through the history, and goes with it.
                    try await Keyboard.type("tex")
                    try await Over.waitShown(hako, "it is typed in the history") {
                        $0.input == "tex"
                    }
                    try await close()
                    try await Over.waitClosed(hako, "\(name) closes the history alone")
                    try await holds("the launcher stays", in: hako, for: .seconds(1)) {
                        Launcher.windows(of: hako).count == 1 && Over.window(of: hako) == nil
                    }
                    typed += "b"
                    try await Keyboard.type("b")
                    try await waitInput(hako, typed, "the launcher has the keyboard after \(name)")
                }
                try await pressOver(hako, listing: ["text-copied"])
                try await Over.waitShown(hako, "the history starts anew") { $0.input == "" }
                try await Keyboard.press(.escape)
                try await Over.waitClosed(hako, "Escape closes the history")
                try await leave(hako, toHold: "12")
            }
        }

        @Test("an image and a file go on the clipboard, and nothing is typed for them")
        func picturesAndFiles() async throws {
            let lists = { (view: LauncherView) in
                view.names.count == 3 && view.names[2] == "text-copied"
            }
            try await withHistory { hako in
                try await copy("text-copied")
                try await copy { [NSPasteboardItem.of(.png, try png())] }
                let file = FileManager.default.temporaryDirectory
                    .appending(path: "hako-over-\(UUID().uuidString)-one.txt")
                try Data("a".utf8).write(to: file)
                defer { try? FileManager.default.removeItem(at: file) }
                try await copy { [file as NSURL] }
                try await TextEdit.typeInEmptyDocument("1")
                try await showLauncher(hako, typing: "a")

                // The image, under the file that was copied last.
                try await pressOver(hako, lists)
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await Over.waitClosed(hako, "Enter on an image closes the history alone")
                try await wait(for: "the image alone is on the clipboard", in: hako) {
                    let types = NSPasteboard.general.types ?? []
                    return onClipboard() == nil && (types.contains(.tiff) || types.contains(.png))
                }
                try await holds("nothing is typed for it", in: hako, for: .seconds(1)) {
                    Accessibility.view(of: hako)?.input == "a"
                }

                // The file, which is now under the image.
                try await pressOver(hako, lists)
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await Over.waitClosed(hako, "Enter on a file closes the history alone")
                try await wait(
                    for: "the file is on the clipboard", in: hako,
                    seen: "\(NSPasteboard.general.types as Any)"
                ) {
                    let copied =
                        NSPasteboard.general.readObjects(forClasses: [NSURL.self], options: nil)
                        as? [URL]
                    return copied?.map(\.lastPathComponent) == [file.lastPathComponent]
                }
                try await holds("nothing is typed for it either", in: hako, for: .seconds(1)) {
                    Accessibility.view(of: hako)?.input == "a"
                }

                try await pressOver(hako, lists)
                try await Keyboard.press(.down, times: 2)
                try await Keyboard.press(.enter)
                try await waitInput(hako, "atext-copied", "the text is pasted after them")
                try await leave(hako, toHold: "12")
            }
        }

        @Test("with Command it only goes on the clipboard, and a key held down does no more")
        func copies() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await copy("two-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await showLauncher(hako, typing: "a")
                try await pressOver(hako, listing: ["two-copied", "one-copied"])
                try await Keyboard.press(.down)
                try await Keyboard.chord(.enter, .maskCommand, repeats: 30)
                try await Over.waitClosed(hako, "Command+Enter closes the history alone")
                try await Notice.waitShown(hako, "a notice says that it was copied")
                try check(onClipboard() == "one-copied", "it is on the clipboard")
                try await holds(
                    "nothing is typed, and the launcher stays", in: hako, for: .seconds(1)
                ) {
                    Launcher.windows(of: hako).count == 1
                        && Accessibility.view(of: hako)?.input == "a"
                }

                // Enter held down pastes once, and opens no row of the launcher after that.
                try await pressOver(hako, listing: ["one-copied", "two-copied"])
                try await Keyboard.chord(.enter, [], repeats: 30)
                try await Over.waitClosed(hako, "Enter closes the history once it is let go")
                try await pause(.seconds(1), while: "what else is typed")
                try await waitInput(hako, "aone-copied", "it is pasted once")
                try await leave(hako, toHold: "12")
            }
        }

        @Test("a click on the launcher closes it alone, and a click away closes both")
        func clicks() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await TextEdit.place(Desktop.usableArea())
                try await showLauncher(hako, typing: "")
                try await pressOver(hako, listing: ["text-copied"])
                // The second row of the launcher, left of the history.
                let launcher = try Launcher.frame(of: hako)
                let row = CGPoint(
                    x: launcher.minX + 14, y: launcher.minY + Launcher.inputHeight + 7 + 60)
                try check(
                    Over.window(of: hako)?.frame.contains(row) == false,
                    "the launcher shows beside the history")
                try await Pointer.click(at: row)
                try await Pointer.park()
                try await Over.waitClosed(hako, "a click on the launcher closes the history alone")
                try await holds("it opens no row of the launcher", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).count == 1 && TextEdit.text() == "1"
                }
                try await Keyboard.type("b")
                try await waitInput(hako, "b", "the launcher has the keyboard")

                for away in ClickAway.allCases {
                    try await pressOver(hako, listing: ["text-copied"])
                    try await Pointer.click(at: try point(away, hako))
                    try await Pointer.park()
                    try await Over.waitClosed(
                        hako, "a click on \(away.testDescription) closes both", launcher: false)
                    try await TextEdit.waitInFront(in: hako)
                    try await showLauncher(hako, typing: "")
                }
                try await leave(hako, toHold: "12")
            }
        }

        @Test("it pastes into the launcher over a window of Hako, and with Hako in front")
        func overHako() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try hako.openAgain()
                try await Launcher.waitShownOnceOpened(
                    hako, "opening Hako again shows the launcher")
                try await Keyboard.type("a")
                try await pressOver(hako, listing: ["text-copied"])
                try await Keyboard.press(.enter)
                try await waitInput(hako, "atext-copied", "it is pasted with Hako in front")
                try await leave(hako, toHold: "12")

                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                // Beside the launcher, so that some of them shows left of it.
                let area = try Desktop.usableArea()
                try await SettingsWindow.move(
                    to: CGPoint(x: area.minX + 10, y: area.minY + 10), in: hako)
                try await showLauncher(hako, typing: "a")
                try await pressOver(hako, listing: ["text-copied"])
                try await Keyboard.press(.enter)
                try await waitInput(hako, "atext-copied", "it is pasted over the settings")
                try await Keyboard.type("b")
                try await waitInput(hako, "atext-copiedb", "the launcher has the keyboard")

                // A click on the settings leaves both.
                try await pressOver(hako, listing: ["text-copied"])
                let settings = try SettingsWindow.frame(of: hako)
                let beside = CGPoint(x: settings.minX + 8, y: settings.midY)
                try check(
                    !(try Launcher.frame(of: hako)).contains(beside)
                        && Over.window(of: hako)?.frame.contains(beside) == false,
                    "the settings, at \(settings), show left of the launcher")
                try await Pointer.click(at: beside)
                try await Pointer.park()
                try await Over.waitClosed(
                    hako, "a click on the settings closes both", launcher: false)
                try await SettingsWindow.waitInFront(hako, "the settings have the keyboard")
            }
        }

        @Test("without the permission its window opens, and nothing over the launcher")
        func permission() async throws {
            try await withHistory(allowed: false) { hako in
                try await TextEdit.typeInEmptyDocument("1")
                try await showLauncher(hako, typing: "a")
                try await pressHistory()
                try await PermissionsWindow.waitInFront(
                    hako, "Shift+Command+V shows the permissions")
                try check(
                    Launcher.windows(of: hako).isEmpty && Over.window(of: hako) == nil,
                    "neither the launcher nor the history shows")
            }
        }

        @Test("the buttons and the actions take it as the keys do")
        func pointer() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await copy("two-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await showLauncher(hako, typing: "a")
                try await pressOver(hako, listing: ["two-copied", "one-copied"])
                let paste = try #require(
                    Accessibility.keys(in: hako, panel: Over.panel).first {
                        $0.name.hasPrefix("貼り付け")
                    }?.frame)
                try await Pointer.click(at: CGPoint(x: paste.midX, y: paste.midY))
                try await Pointer.park()
                try await waitInput(hako, "atwo-copied", "the button pastes it")

                try await pressOver(hako, listing: ["two-copied", "one-copied"])
                try await Keyboard.press(.k, .maskCommand)
                try await wait(
                    for: "the actions are listed", in: hako,
                    seen: "\(Accessibility.actions(in: hako, panel: Over.panel) as Any)"
                ) {
                    Accessibility.actions(in: hako, panel: Over.panel)?.contains {
                        $0.hasPrefix("貼り付け")
                    } == true
                }
                let copyAction = try #require(
                    Accessibility.frame(ofAction: "コピー", in: hako, panel: Over.panel))
                try await Pointer.click(at: CGPoint(x: copyAction.midX, y: copyAction.midY))
                try await Pointer.park()
                try await Over.waitClosed(hako, "the action closes the history alone")
                try await Notice.waitShown(hako, "a notice says that it was copied")
                try check(onClipboard() == "two-copied", "it is on the clipboard")
                try await leave(hako, toHold: "12")
            }
        }

        // For one run: what the two windows look like together.
        @Test("for one run, pictures of the history over the launcher")
        func picturesForOnce() async throws {
            try await withHistory { hako in
                try await copy("one-copied")
                try await copy("two-copied")
                try await TextEdit.typeInEmptyDocument("1")
                let looks = [
                    MacLook(.dark, .black), MacLook(.dark, .white), MacLook(.light, .white),
                    MacLook(.light, .black),
                ]
                for look in looks {
                    let name = "\(look.mode.rawValue)-on-\(look.desktop.rawValue)"
                    try await Appearance.set(look)
                    try await pause(.seconds(1), while: "the pages turn \(look)")
                    try await showLauncher(hako, typing: "te")
                    try shootForOnce("\(name)-launcher", hako)
                    try await pressOver(hako, listing: ["two-copied", "one-copied"])
                    try await pause(.milliseconds(500), while: "the launcher dims")
                    try shootForOnce("\(name)-over", hako)
                    try await Keyboard.press(.escape)
                    try await Over.waitClosed(hako, "Escape closes the history")
                    // With what was typed selected.
                    try await Keyboard.press(.left, .maskShift, times: 2)
                    try await pressOver(hako, listing: ["two-copied", "one-copied"])
                    try await pause(.milliseconds(500), while: "the launcher dims")
                    try shootForOnce("\(name)-over-selected", hako)
                    try await Keyboard.press(.escape)
                    try await Over.waitClosed(hako, "Escape closes the history")
                    // With more text than the input shows, and the cursor at its end.
                    try await Keyboard.type(String(repeating: "long text ", count: 12))
                    try await pressOver(hako, listing: ["two-copied", "one-copied"])
                    try await pause(.milliseconds(500), while: "the launcher dims")
                    try shootForOnce("\(name)-over-long", hako)
                    try await Keyboard.press(.escape)
                    try await Over.waitClosed(hako, "Escape closes the history")
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape hides the launcher")
                }
            }
        }

        @Test("what an input method composes is typed before the history shows, and once")
        func composing() async throws {
            let isJapanese = { (text: String) in
                text.unicodeScalars.contains { (0x3040...0x309F).contains($0.value) }
            }
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await InputSource.withJapanese {
                    try await showLauncher(hako, typing: "")
                    // n i h o n
                    try await Keyboard.type(codes: [45, 34, 4, 31, 45])
                    try await waitView(hako, "it is composed in the launcher") {
                        isJapanese($0.input)
                    }
                    try await pressOver(hako, listing: ["text-copied"])
                    let composed = try #require(Accessibility.view(of: hako)?.input)
                    try check(isJapanese(composed), "what was composed stays (\(composed))")
                    // k a, in the history, which closes while that is composed.
                    try await Keyboard.type(codes: [40, 0])
                    try await Over.waitShown(hako, "it is composed in the history") {
                        isJapanese($0.input)
                    }
                    try await pressHistory()
                    try await Over.waitClosed(hako, "Shift+Command+V closes the history alone")
                    try await holds(
                        "the launcher has what was composed once, and no more", in: hako,
                        for: .seconds(1)
                    ) { Accessibility.view(of: hako)?.input == composed }
                    // A click on the launcher closes it while that is composed too.
                    try await pressOver(hako, listing: ["text-copied"])
                    try await Keyboard.type(codes: [40, 0])
                    try await Over.waitShown(hako, "it is composed in the history again") {
                        isJapanese($0.input)
                    }
                    let launcher = try Launcher.frame(of: hako)
                    try await Pointer.click(at: CGPoint(x: launcher.minX + 14, y: launcher.midY))
                    try await Pointer.park()
                    try await Over.waitClosed(hako, "a click on the launcher closes the history")
                    try await holds(
                        "the launcher still has what was composed once", in: hako, for: .seconds(1)
                    ) { Accessibility.view(of: hako)?.input == composed }

                    // What was composed there is gone: a, alone, is what the history has.
                    try await pressOver(hako, listing: ["text-copied"])
                    try await Keyboard.type(codes: [0])
                    try await Over.waitShown(hako, "the history composes anew") {
                        $0.input == "あ"
                    }
                    try await holds("and no more than that", in: hako, for: .seconds(1)) {
                        Over.view(of: hako)?.input == "あ"
                    }
                    try await pressHistory()
                    try await Over.waitClosed(hako, "Shift+Command+V closes the history again")

                    try await pressOver(hako, listing: ["text-copied"])
                    try await Keyboard.press(.enter)
                    try await waitInput(hako, composed + "text-copied", "it is pasted after it")
                }
                // With what the keyboard typed with before, in the app that gets it back.
                try await leave(hako, toHold: "12")
            }
        }
    }
}

/// The row of what was copied as three lines: its first.
private let lines = "one"

/// Shows the launcher, with the text typed.
private func showLauncher(_ hako: Hako, typing text: String) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    if !text.isEmpty { try await Keyboard.type(text) }
    try await waitInput(hako, text, "the launcher has the keyboard")
}

/// Shift+Command+V over the items of the launcher, which shows the history over it.
private func pressOver(_ hako: Hako, listing names: [String]) async throws {
    try await pressOver(hako) { $0.names == names }
}

private func pressOver(_ hako: Hako, _ lists: (LauncherView) -> Bool) async throws {
    try await pressHistory()
    try await Over.waitShown(hako, "the history shows over the launcher") {
        $0.placeholder == placeholder && lists($0)
    }
}

/// Waits until the input of the launcher, which shows its items, holds the text.
private func waitInput(_ hako: Hako, _ text: String, _ what: String) async throws {
    try await waitView(hako, what) { $0.input == text && $0.placeholder == "検索" }
}

/// Hides the launcher with Escape, types 2, and waits until TextEdit holds that.
private func leave(_ hako: Hako, toHold text: String) async throws {
    try await Keyboard.press(.escape)
    try await Launcher.waitHidden(hako, "Escape hides the launcher")
    try await Keyboard.type("2")
    try await TextEdit.wait(toHold: text, in: hako, "TextEdit has the keyboard back")
}

/// Where to press away from the launcher and the history over it, with TextEdit in front.
private func point(_ away: ClickAway, _ hako: Hako) throws -> CGPoint {
    guard away == .window else { return try away.point(hako) }
    let over = try #require(Over.window(of: hako)).frame
    let window = try TextEdit.frame()
    let point = CGPoint(x: over.midX, y: (over.maxY + window.maxY) / 2)
    try check(
        window.contains(point) && !over.contains(point),
        "TextEdit, at \(window), shows below the history, at \(over)")
    return point
}

/// For one run: prints a picture of the launcher, and of what is over it, to the log.
private func shootForOnce(_ name: String, _ hako: Hako) throws {
    var frame = try Launcher.frame(of: hako)
    if let over = Over.window(of: hako) { frame = frame.union(over.frame) }
    frame = frame.insetBy(dx: -24, dy: -24)
    let file = FileManager.default.temporaryDirectory.appending(path: "hako-once-\(name).jpg")
    let region = "\(Int(frame.minX)),\(Int(frame.minY)),\(Int(frame.width)),\(Int(frame.height))"
    try run("/usr/sbin/screencapture", ["-x", "-t", "jpg", "-R", region, file.path])
    say("PICTURE \(name) \(try Data(contentsOf: file).base64EncodedString())")
}
