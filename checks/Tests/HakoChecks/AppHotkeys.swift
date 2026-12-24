import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// The name TextEdit has in Japanese, by which the settings list it.
private let textEdit = "テキストエディット"

extension Checks {
    /// Giving an app a hotkey in the settings, and what the hotkey does.
    @Suite struct AppHotkeys {
        @Test("the hotkey of an app brings it to the front, whatever is there, and it stays there")
        func bringsToTheFront() async throws {
            let pressed = Pressed.controlOptionK
            try await withHako(["--login"] + japanese) { hako in
                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.show(.apps, in: hako)
                try await find("textedit", textEdit, hako)
                try await SettingsWindow.pressApp(textEdit, in: hako)
                try await waitHotkey(waiting, of: textEdit, hako)
                try await pressed.press()
                try await waitHotkey(pressed.name, of: textEdit, hako)
                try check(TextEdit.process() == nil, "choosing the hotkey opens no app")

                try await pressed.press()
                try await waitFrontmost("TextEdit", hako, "it is started from the settings")

                try TextEdit.openEmptyDocument()
                try await TextEdit.wait(toHold: "", in: hako, "TextEdit has an empty document")
                try await TextEdit.waitInFront(in: hako)
                try await pressed.press()
                try await holds("TextEdit stays in front, as it is", in: hako, for: .seconds(2)) {
                    Desktop.isInFront("TextEdit") && TextEdit.isOnScreen()
                }

                try Desktop.activateFinder()
                try await waitFrontmost("Finder", hako, "it is asked to the front")
                try await pressed.press()
                try await waitFrontmost("TextEdit", hako, "its hotkey is pressed over the Finder")
                try await TextEdit.waitInFront(in: hako)
                try await Keyboard.type("1")
                try await TextEdit.wait(toHold: "1", in: hako, "TextEdit has the keyboard")

                try await Keyboard.chord(.h, .maskCommand)
                try await wait(for: "TextEdit is hidden", in: hako) { !TextEdit.isOnScreen() }
                try await pressed.press()
                try await waitFrontmost(
                    "TextEdit", hako, "its hotkey is pressed while it is hidden")
                try await wait(for: "its window shows again", in: hako) { TextEdit.isOnScreen() }

                try Desktop.activateFinder()
                try await waitFrontmost("Finder", hako, "it is asked to the front again")
                try await showLauncher(hako)
                try await pressed.press()
                try await Launcher.waitHidden(hako, "the hotkey of an app hides the launcher")
                try await waitFrontmost("TextEdit", hako, "its hotkey is pressed over the launcher")
                try await TextEdit.waitInFront(in: hako)
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard again")
            }
        }

        @Test("it works after Hako starts again, and no longer once it is removed")
        func removed() async throws {
            let pressed = Pressed.controlOptionK
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.show(.apps, in: hako)
                try await find("textedit", textEdit, hako)
                try await Keyboard.press(.enter)
                try await waitHotkey(waiting, of: textEdit, hako)
                try await pressed.press()
                try await waitHotkey(pressed.name, of: textEdit, hako)
            }
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(["--login"] + japanese, remembering: true, before: before) { hako in
                try await Record.wait(
                    for: "Hako listens again", in: hako, lines: "registered the global hotkeys")
                try Desktop.activateFinder()
                try await waitFrontmost("Finder", hako, "it is asked to the front")
                try await pressed.press()
                try await waitFrontmost("TextEdit", hako, "its hotkey is pressed")

                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.show(.apps, in: hako)
                try await waitHotkey(pressed.name, of: textEdit, hako)
                let listed = {
                    SettingsWindow.apps(in: hako).map {
                        name(of: $0, hotkeys: ["なし", pressed.name])
                    }
                }
                try await wait(
                    for: "the apps are in the order of the Finder", in: hako,
                    seen: "\(listed()), not \(sortedAsInFinder(listed()))"
                ) {
                    let names = listed()
                    return names == sortedAsInFinder(names)
                }
                // The row is out of sight among them all.
                try await find("textedit", textEdit, hako)
                try await SettingsWindow.pressApp(textEdit, in: hako)
                try await waitHotkey(waiting, of: textEdit, hako)
                try await Keyboard.press(.delete)
                try await waitHotkey("なし", of: textEdit, hako)
                try await pressed.press()
                try await holds("the keys open nothing any more", in: hako, for: .seconds(2)) {
                    SettingsWindow.isInFront(hako)
                }
            }
        }

        /// As Xcode and its beta have.
        @Test("of two apps with one identifier, the hotkey opens its own while the other runs")
        func twins() async throws {
            let twins = {
                let apps = try TestApps()
                for name in ["HakoTwin1", "HakoTwin2"] {
                    try apps.make(name, identifier: "com.example.HakoTwin", stays: true)
                }
                return apps
            }
            let pressed = Pressed.controlOptionK
            try await withTestApps(twins) { apps in
                try await apps.start("HakoTwin1")
                try await withHako(["--login"] + japanese) { hako in
                    try await WayIn.menuBar.open(hako)
                    try await SettingsWindow.show(.apps, in: hako)
                    try await find("hakotwin2", "HakoTwin2", hako)
                    try await Keyboard.press(.enter)
                    try await waitHotkey(waiting, of: "HakoTwin2", hako)
                    try await pressed.press()
                    try await waitHotkey(pressed.name, of: "HakoTwin2", hako)
                    try await pressed.press()
                    try await apps.waitOpened(
                        "HakoTwin1 HakoTwin2",
                        "the hotkey of HakoTwin2 opens it while HakoTwin1 runs")
                }
            }
        }

        @Test("with the keyboard alone, one app after another gets keys, also from another app")
        func takes() async throws {
            let two = {
                let apps = try TestApps()
                try apps.make("HakoKey1", icon: true)
                try apps.make("HakoKey2")
                return apps
            }
            let pressed = Pressed.controlOptionK
            try await withTestApps(two) { apps in
                try await withHako(["--login"] + japanese) { hako in
                    try await WayIn.menuBar.open(hako)
                    try await SettingsWindow.show(.apps, in: hako)
                    try await find("hakokey1", "HakoKey1", hako)
                    try await wait(
                        for: "the icon of the app is drawn in its row", in: hako,
                        seen: "\((try? magentaInSettings(hako)) ?? 0) pixels of its colour"
                    ) {
                        // At 20 points, on a display with one pixel a point.
                        try magentaInSettings(hako) >= 80
                    }
                    try await Keyboard.press(.enter)
                    try await waitHotkey(waiting, of: "HakoKey1", hako)
                    try await pressed.press()
                    try await waitHotkey(pressed.name, of: "HakoKey1", hako)

                    // What was typed is selected, for the next name to take its place.
                    try await find("hakokey2", "HakoKey2", hako)
                    try await Keyboard.press(.enter)
                    try await waitHotkey(waiting, of: "HakoKey2", hako)
                    try await pressed.press()
                    try await wait(for: "the settings offer to take the keys", in: hako) {
                        (try? SettingsWindow.buttonFrame("置き換える", in: hako)) != nil
                    }
                    try await Keyboard.press(.enter)
                    try await waitHotkey(pressed.name, of: "HakoKey2", hako)
                    try await find("hakokey", "HakoKey1", hako)
                    try await waitHotkey("なし", of: "HakoKey1", hako)
                    try check(apps.opened().isEmpty, "choosing the hotkeys opens no app")

                    try await pressed.press()
                    try await apps.waitOpened("HakoKey2", "the keys open the app they are of now")
                }
            }
        }

        @Test("from the launcher, Command+K gives an app its hotkey, also from another app")
        func fromTheLauncher() async throws {
            let two = {
                let apps = try TestApps()
                for name in ["HakoKey1", "HakoKey2"] { try apps.make(name) }
                return apps
            }
            let pressed = Pressed.controlOptionK
            // As a row says it.
            let inWords = "コントロール オプション K"
            try await withTestApps(two) { apps in
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    let announcements = try await Announcements.start(hako)
                    try await openActions(hako, of: "HakoKey1", [setHotkey, uninstall])
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoKey1 のホットキー\(waiting)", hako)
                    try await Keyboard.press(.escape)
                    try await wait(for: "Escape goes back to the actions", in: hako) {
                        Accessibility.actions(in: hako).map {
                            areActions($0, [setHotkey, uninstall])
                        }
                            == true
                    }
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoKey1 のホットキー\(waiting)", hako)
                    try await Keyboard.press(.k, .maskCommand)
                    try await waitChoice(nil, hako)
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape hides the launcher")

                    try await openActions(hako, of: "HakoKey1", [setHotkey, uninstall])
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoKey1 のホットキー\(waiting)", hako)
                    try TextEdit.openEmptyDocument()
                    try await Launcher.waitHidden(hako, "another app in front hides the launcher")
                    try await TextEdit.waitInFront(in: hako)
                    try await pressed.press()

                    try await openActions(hako, of: "HakoKey1", [setHotkey, uninstall])
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoKey1 のホットキー\(waiting)", hako)
                    try await pressed.press()
                    // It is shown for a second, which is too short to look for.
                    try await waitChoice(nil, hako)
                    try await waitSelected("HakoKey1 \(inWords)", hako)
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape hides the launcher after it")
                    try await openActions(hako, of: "HakoKey1", [changeHotkey, uninstall])
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape twice hides the launcher")

                    try await showLauncher(hako)
                    try await Keyboard.type("hakokey")
                    try await waitView(hako, "both are listed, the first with its hotkey") {
                        $0.input == "hakokey" && $0.drawn == 2
                            && $0.selected == "HakoKey1 \(inWords)"
                    }
                    try await Keyboard.press(.down)
                    try await waitSelected("HakoKey2", hako)
                    try await Keyboard.press(.k, .maskCommand)
                    try await wait(for: "Command+K lists what can be done", in: hako) {
                        Accessibility.actions(in: hako).map {
                            areActions($0, [setHotkey, uninstall])
                        }
                            == true
                    }
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoKey2 のホットキー\(waiting)", hako)
                    try await pressed.press()
                    try await waitChoice(
                        "HakoKey2 のホットキー\(waiting)\(pressed.name) は HakoKey1 で使用中", hako)
                    try await Keyboard.press(.enter)
                    try await waitChoice(nil, hako)
                    try await waitSelected("HakoKey2 \(inWords)", hako)
                    try await Keyboard.press(.up)
                    try await waitSelected("HakoKey1", hako)
                    try check(apps.opened().isEmpty, "choosing the hotkeys opens no app")
                    try check(
                        announcements.texts == [
                            "HakoKey1 のホットキー \(pressed.name)",
                            "\(pressed.name) は HakoKey1 で使用中",
                            "HakoKey2 のホットキー \(pressed.name)",
                        ], "macOS is told of each (heard: \(announcements.texts))")

                    try await pressed.press()
                    try await apps.waitOpened("HakoKey2", "the keys open the app they are of now")
                    try await Launcher.waitHidden(hako, "the launcher makes way for it")
                }
            }
        }
    }
}

/// Waits until the launcher says this of the hotkey being chosen, or nothing once it
/// is not chosen any more.
func waitChoice(_ says: String?, _ hako: Hako) async throws {
    try await wait(
        for: "choosing the hotkey says \(says ?? "nothing")", in: hako,
        seen: "\(Accessibility.hotkeyChoice(in: hako) as Any)"
    ) {
        Accessibility.hotkeyChoice(in: hako) == says?.filter { $0 != " " }
    }
}

/// Waits until the selected row of the launcher reads as `row`, its hotkey with it.
private func waitSelected(_ row: String, _ hako: Hako) async throws {
    try await waitView(hako, "the selected row is \"\(row)\"") { $0.selected == row }
}

/// The name of the app in a row, which ends with one of the hotkeys.
private func name(of row: String, hotkeys: [String]) -> String {
    let hotkey = hotkeys.first { row.hasSuffix(" \($0)") }
    return String(row.dropLast(hotkey.map { $0.count + 1 } ?? 0))
}

/// In the order the Finder has names in on a Mac in Japanese, as Apple's guide to
/// sorting strings has it.
private func sortedAsInFinder(_ names: [String]) -> [String] {
    let options: String.CompareOptions = [
        .caseInsensitive, .numeric, .widthInsensitive, .forcedOrdering,
    ]
    let japanese = Locale(identifier: "ja_JP")
    return names.sorted {
        $0.compare($1, options: options, locale: japanese) == .orderedAscending
    }
}

/// Types in the search of the apps, and waits until the app is listed first.
private func find(_ typed: String, _ name: String, _ hako: Hako) async throws {
    try await Keyboard.type(typed)
    try await wait(
        for: "\(name) is found first", in: hako, seen: "\(SettingsWindow.apps(in: hako))"
    ) {
        SettingsWindow.apps(in: hako).first?.hasPrefix("\(name) ") == true
    }
}

/// Waits until the settings show the hotkey of the app as `name`.
private func waitHotkey(_ name: String, of app: String, _ hako: Hako) async throws {
    try await wait(
        for: "the hotkey of \(app) says \"\(name)\"", in: hako,
        seen: "\(SettingsWindow.hotkey(ofApp: app, in: hako) as Any)"
    ) {
        SettingsWindow.hotkey(ofApp: app, in: hako) == name
    }
}

private func waitFrontmost(_ app: String, _ hako: Hako, _ when: String) async throws {
    try await wait(
        for: "\(app) is in front once \(when)", in: hako,
        seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")"
    ) {
        Desktop.isInFront(app)
    }
}

/// How many pixels of the settings have the colour of the test icon.
private func magentaInSettings(_ hako: Hako) throws -> Int {
    guard let window = SettingsWindow.windows(of: hako).first else {
        throw CheckFailure("the settings are not showing")
    }
    return try Picture.window(window).magenta().count
}
