import AppKit
import HakoDriver
import Testing

private let row = "\(Emoji.placeholder) Hako"

extension Checks {
    /// Finding an emoji or a symbol with Control+Command+Space and from the launcher, and
    /// pasting it.
    @Suite struct FindEmoji {
        @Test("one is found and pasted, is the first after that, and is kept nowhere else")
        func pastes() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                try await pressEmoji()
                try await Emoji.wait(hako, "Control+Command+Space shows every emoji") {
                    $0.input == "" && $0.canTake
                }
                try await holds("macOS does not show its own", in: hako, for: .seconds(2)) {
                    !Emoji.viewerShows()
                }
                try await Keyboard.type("party popper")
                try await Emoji.wait(hako, "what is typed finds one") {
                    $0.input == "party popper" && $0.selected == "クラッカー"
                }
                // Held down, it is pasted once, and is not typed in the app.
                try await Keyboard.chord(.enter, [], repeats: 30)
                try await TextEdit.wait(toHold: "1🎉", in: hako, "Enter pastes it")
                try await holds("nothing follows it", in: hako, for: .seconds(1)) {
                    Launcher.windows(of: hako).isEmpty && TextEdit.text() == "1🎉"
                }

                try await pressEmoji()
                try await Emoji.wait(hako, "it is the first now") { $0.selected == "クラッカー" }
                try await Keyboard.chord(.enter, .maskCommand)
                try await Launcher.waitHidden(hako, "Command+Enter hides the launcher")
                try await Notice.waitShown(hako, "a notice says that it was copied")
                try check(onClipboard() == "🎉", "it is on the clipboard")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "1🎉2", in: hako, "nothing is pasted")

                try await openHistory(hako, listing: ["text-copied"])
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the history")
                let record = try Record.text() ?? ""
                for word in ["🎉", "popper", "クラッカー"] {
                    try check(!record.contains(word), "the record has what was found: \(word)")
                }
            }
            try await withHistory(remembering: true) { hako in
                try await pressEmoji()
                try await Emoji.wait(hako, "it is the first after Hako starts again") {
                    $0.selected == "クラッカー"
                }
            }
        }

        @Test("from the launcher Escape goes back to what was typed there, and else it closes")
        func back() async throws {
            try await withHistory { hako in
                try await copy("text-copied")
                try await TextEdit.typeInEmptyDocument("1")
                let typed = { (view: LauncherView) in
                    view.input == "emoji" && view.selected.hasPrefix(row)
                }
                try await showLauncher(hako)
                try await Keyboard.type("emoji")
                try await waitView(hako, "the launcher finds the emoji", typed)
                try await Keyboard.chord(.enter, [], repeats: 30)
                try await Emoji.wait(hako, "Enter turns to them, and takes none") { $0.canTake }
                try await holds("they stay", in: hako, for: .seconds(1)) {
                    Emoji.view(of: hako) != nil
                }
                try await Keyboard.chord(.escape, [], repeats: 30)
                try await waitView(hako, "Escape goes back to the text typed", typed)

                try await pressEmoji()
                try await Emoji.wait(hako, "the hotkey turns the launcher to them too")
                try await Keyboard.press(.escape)
                try await waitView(hako, "Escape goes back to the same", typed)

                // The history over the launcher closes for them.
                try await pressOver(hako, listing: ["text-copied"])
                try await pressEmoji()
                try await Emoji.wait(hako, "the hotkey works over the history")
                try check(Over.window(of: hako) == nil, "the history over the launcher is closed")
                try await pressHistory()
                try await waitListed(hako) { $0.names == ["text-copied"] }
                try await Keyboard.press(.escape)
                try await waitView(hako, "Escape goes back from the history to the same", typed)
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher then")

                try await pressEmoji()
                try await Emoji.wait(hako, "they show over TextEdit")
                try await pressEmoji()
                try await Launcher.waitHidden(hako, "the same keys hide them")
                try await openHistory(hako, listing: ["text-copied"])
                try await pressEmoji()
                try await Emoji.wait(hako, "they take the place of the history")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space turns to the launcher")
                try await pressEmoji()
                try await Emoji.wait(hako, "they show again")
                try await Keyboard.press(.escape)
                try await Launcher.waitShown(hako, "Escape goes back to the launcher")
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides it")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard back")
            }
        }

        @Test("without the permission one is found and copied, and pasting asks for it")
        func permission() async throws {
            try await withHistory(allowed: false) { hako in
                try await TextEdit.typeInEmptyDocument("1")
                try await pressEmoji()
                try await Emoji.wait(hako, "the emoji show")
                try await Keyboard.type("party popper")
                try await Emoji.wait(hako, "one is found") { $0.selected == "クラッカー" }
                try await Keyboard.chord(.enter, .maskCommand)
                try await Launcher.waitHidden(hako, "Command+Enter hides the launcher")
                try check(onClipboard() == "🎉", "it is on the clipboard")

                try await pressEmoji()
                try await Emoji.wait(hako, "it is the first now") { $0.selected == "クラッカー" }
                try await Keyboard.press(.enter)
                try await PermissionsWindow.waitInFront(hako, "Enter shows the permissions")
                try await pressEmoji()
                try await PermissionsWindow.waitClosed(hako, "the hotkey closes the permissions")
                try await Emoji.wait(hako, "the emoji show in their place") {
                    $0.selected == "クラッカー"
                }
                try await Keyboard.press(.enter)
                try await PermissionsWindow.waitInFront(hako, "Enter shows the permissions again")
                try await PermissionsWindow.giveControl(hako)
                try await showLauncher(hako)
                try await Keyboard.type("emoji")
                try await waitView(hako, "the launcher finds the emoji") {
                    $0.selected.hasPrefix(row)
                }
                try await Keyboard.press(.enter)
                try await PermissionsWindow.waitClosed(hako, "they close the permissions too")
                try await Emoji.wait(hako, "they show over TextEdit") {
                    $0.selected == "クラッカー"
                }
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1🎉", in: hako, "it is pasted")
            }
        }

        @Test("what was copied right before stays in the history")
        func rightBefore() async throws {
            try await withHistory { hako in
                try await TextEdit.typeInEmptyDocument("1")
                try await pressEmoji()
                try await Emoji.wait(hako, "the emoji show")
                try await Keyboard.type("party popper")
                try await Emoji.wait(hako, "one is found") { $0.selected == "クラッカー" }
                // The press comes sooner after it than Hako looks by itself.
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString("late-copied", forType: .string)
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1🎉", in: hako, "the emoji is pasted")
                try await openHistory(hako, listing: ["late-copied"])
            }
        }

        @Test("Japanese finds one while it is composed, and is not lost in the launcher")
        func composes() async throws {
            try await withHistory { hako in
                try await TextEdit.typeInEmptyDocument("1")
                try await InputSource.withJapanese {
                    try await showLauncher(hako)
                    // n e k o
                    try await Keyboard.type(codes: [45, 14, 40, 31])
                    try await waitView(hako, "it is composed in the launcher") {
                        $0.input == "ねこ"
                    }
                    try await pressEmoji()
                    try await Emoji.wait(hako, "the hotkey turns to the emoji") { $0.input == "" }
                    try await Keyboard.type(codes: [45, 14, 40, 31])
                    try await Emoji.wait(hako, "what is composed finds one") {
                        $0.input == "ねこ" && $0.selected == "ネコの顔"
                    }
                    try await Keyboard.press(.enter)
                    try await holds("Enter ends the composing alone", in: hako, for: .seconds(1)) {
                        Emoji.view(of: hako).map { $0.input == "ねこ" && $0.canTake } == true
                    }
                    try await Keyboard.press(.escape)
                    try await waitView(hako, "what was composed in the launcher is there") {
                        $0.input == "ねこ"
                    }
                }
            }
        }

        @Test("one goes into a window of Hako, with the color of the skin from the settings")
        func settings() async throws {
            try await withHistory { hako in
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await SettingsWindow.show(.emoji, in: hako)
                try await SettingsWindow.pressTone("中間の肌色", in: hako)
                try await SettingsWindow.show(.apps, in: hako)
                try await pressEmoji()
                try await Emoji.wait(hako, "the emoji show")
                try await Keyboard.type("thumbs up")
                try await Emoji.wait(hako, "one with a skin is found") {
                    $0.selected == "サムズアップ"
                }
                try await Keyboard.press(.enter)
                try await wait(
                    for: "the search of the settings has it", in: hako,
                    seen: SettingsWindow.searched(in: hako) ?? "none"
                ) { SettingsWindow.searched(in: hako) == "👍🏽" }
            }
        }
    }
}

/// Control+Command+Space, which shows the emoji and hides them.
func pressEmoji() async throws {
    try await Keyboard.chord(.space, [.maskControl, .maskCommand])
}
