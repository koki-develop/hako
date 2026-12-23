import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Going to another window with Option+Tab and from the launcher, wherever the window
    /// is, with the permissions it needs and without.
    @Suite struct SwitchWindows {
        @Test("the list has every window and what is in it, and leads to the Dock and to a desktop")
        func everywhere() async throws {
            try await withWindows([.red, .green, .blue]) { hako, app in
                try await app.dock(.red)
                try await app.activate(.green)
                try await app.fillScreen(.green)
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.green, .blue, .red], chosen: .blue, in: hako,
                        "the windows are listed, those used last first")
                    try await waitPictures(of: [.red, .green, .blue], in: hako)
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.green, .blue, .red], chosen: .red, in: hako,
                        "Tab again chooses the next")
                }
                try await Switcher.waitHidden(hako, "letting go hides the list")
                try await app.type("1", into: .red, in: hako)

                try await goBack()
                try await app.type("2", into: .green, in: hako)
            }
        }

        @Test("a quick Option+Tab goes to the window before, and back")
        func quick() async throws {
            try await withWindows([.red, .green]) { hako, app in
                try await TextEdit.typeInEmptyDocument("1")
                try await goBack()
                try await app.type("2", into: .green, in: hako)
                try await goBack()
                try await TextEdit.waitInFront(in: hako)
                try await Keyboard.type("3")
                try await TextEdit.wait(toHold: "13", in: hako, "TextEdit has the keyboard again")
                try await Switcher.waitHidden(hako, "no list is left")
            }
        }

        @Test("Shift goes back through the list, a click goes to a window, and Escape to none")
        func choosing() async throws {
            try await withWindows([.red, .green, .blue]) { hako, app in
                let windows: [WindowsApp.Colour] = [.blue, .green, .red]
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: windows, chosen: .green, in: hako, "the windows are listed")
                    try await Keyboard.press(.tab, [.maskAlternate, .maskShift])
                    try await Switcher.wait(
                        for: windows, chosen: .blue, in: hako, "Shift+Tab chooses the one before")
                    try await Keyboard.press(.left, .maskAlternate)
                    try await Switcher.wait(
                        for: windows, chosen: .red, in: hako, "the first is followed by the last")
                    try await Keyboard.press(.escape, .maskAlternate)
                    try await Switcher.waitHidden(hako, "Escape hides the list")
                }
                try await app.type("1", into: .blue, in: hako)

                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: windows, chosen: .green, in: hako, "the windows are listed again")
                    let red = try Switcher.frame(of: .red, in: hako)
                    try await Pointer.click(
                        at: CGPoint(x: red.midX, y: red.midY), .maskAlternate)
                    try await Switcher.waitHidden(hako, "the click hides the list")
                }
                try await Pointer.park()
                try await app.type("2", into: .red, in: hako)

                try await Keyboard.press(.v, [.maskShift, .maskCommand])
                try await Launcher.waitShown(hako, "the other hotkeys of Hako are back")
            }
        }

        @Test("another hotkey goes to the windows too, and to those of Hako")
        func hotkey() async throws {
            try await withWindows([.red, .green]) { hako, app in
                try await WayIn.launcherShortcut.open(hako)
                try await SettingsWindow.show(.windows, in: hako)
                try await waitHotkey("⌥ ⇥", hako, of: .switcher)
                try await startChoosing(hako, of: .switcher)
                try await Pressed.controlOptionK.press()
                try await waitHotkey(Pressed.controlOptionK.name, hako, of: .switcher)

                try await goBack(with: .k, [.maskControl, .maskAlternate])
                try await app.type("1", into: .green, in: hako)
                try await goBack(with: .k, [.maskControl, .maskAlternate])
                try await SettingsWindow.waitInFront(hako, "the settings are gone back to")
                try await goBack(with: .k, [.maskControl, .maskAlternate])
                try await app.type("2", into: .green, holding: "12", in: hako)
            }
        }

        @Test("from the launcher the list stays until a window is chosen")
        func fromTheLauncher() async throws {
            try await withWindows([.red, .green, .blue]) { hako, app in
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type("switch windows")
                try await waitView(hako, "the switcher is found first") {
                    $0.input == "switch windows" && $0.selected == "ウィンドウを切り替える Hako"
                }
                try await Keyboard.press(.enter)
                let windows: [WindowsApp.Colour] = [.blue, .green, .red]
                try await Switcher.wait(
                    for: windows, chosen: .green, in: hako, "the windows are listed")
                try check(Launcher.windows(of: hako).isEmpty, "the launcher is hidden")
                try await Keyboard.press(.right)
                try await Switcher.wait(
                    for: windows, chosen: .red, in: hako, "the arrow chooses the next")
                try await Keyboard.press(.enter)
                try await app.type("1", into: .red, in: hako)
            }
        }

        @Test("without a permission it asks for it, macOS asks the rest at once, and it works")
        func permissions() async throws {
            try await withWindows([.red, .green], allowed: false) { hako, app in
                try await goBack()
                try await PermissionsWindow.waitInFront(hako, "Option+Tab shows the permissions")
                try await wait(for: "neither is given", in: hako) {
                    PermissionsWindow.switches(of: hako) == [false, false]
                }
                try Permission.seeScreen.give(asked: false)
                try await wait(
                    for: "macOS asks about pictures while the permissions show", in: hako,
                    seen: (try? Desktop.alerts()) ?? "?"
                ) {
                    PermissionsWindow.switches(of: hako) == [false, true]
                        && Permission.isAskingAboutPictures()
                }
                try Permission.allowPictures()
                try PermissionsWindow.close(hako)
                try await PermissionsWindow.waitClosed(hako, "the permissions are closed")

                try await app.activate(.green)
                try await goBack()
                try await PermissionsWindow.waitInFront(
                    hako, "Option+Tab shows them again with one given")
                try await wait(for: "it asks for the other alone", in: hako) {
                    PermissionsWindow.switches(of: hako) == [false]
                }
                try Permission.control.give()
                try await wait(for: "its switch turns on", in: hako) {
                    PermissionsWindow.switches(of: hako) == [true]
                }
                try PermissionsWindow.close(hako)
                try await PermissionsWindow.waitClosed(hako, "the permissions are closed again")

                try await app.activate(.red)
                try await app.activate(.green)
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.green, .red], chosen: .red, in: hako, "the windows are listed")
                    try await waitPictures(of: [.red, .green], in: hako)
                    // macOS would ask now, and take the keyboard from the list.
                    try await Task.sleep(for: .seconds(1))
                    try check(!Permission.isAskingAboutPictures(), "macOS asks nothing more")
                    try check(Switcher.window(of: hako) != nil, "the list stays")
                }
                try await app.type("1", into: .red, in: hako)
            }
        }
    }
}

/// Starts Hako in the background, and an app with the windows once Hako listens for its
/// hotkeys. Checks that the record has none of their titles.
private func withWindows(
    _ colours: [WindowsApp.Colour], allowed: Bool = true,
    _ body: (Hako, WindowsApp) async throws -> Void
) async throws {
    for permission in Permission.allCases {
        if allowed { try permission.give() } else { try permission.forget() }
    }
    defer { for permission in Permission.allCases { try? permission.forget() } }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "Hako listens for its hotkeys", in: hako, lines: "registered the global hotkeys")
        let app = try WindowsApp(colours)
        defer { app.quit() }
        // One after another, so that all of them were used.
        for colour in colours { try await app.activate(colour) }
        try await body(hako, app)
        let record = try Record.text() ?? ""
        for colour in colours {
            try check(!record.contains(colour.title), "the record has the title \(colour)")
        }
    }
}

/// The hotkey as a person presses it to go back to the window before.
private func goBack(
    with key: Key = .tab, _ held: CGEventFlags = .maskAlternate
) async throws {
    try await Keyboard.chord(key, held)
}

/// Waits until the list shows the windows as they look. The Macs of CI with macOS 27
/// leave the page out of pictures of the screen.
private func waitPictures(of colours: [WindowsApp.Colour], in hako: Hako) async throws {
    if #available(macOS 27, *) { return }
    func shares() -> [Double] {
        (try? Switcher.shares(of: colours, in: hako)) ?? [0]
    }
    try await wait(
        for: "the list has a picture of each window", in: hako,
        seen: "the shares of their colours are \(shares())"
    ) {
        shares().allSatisfy { $0 > 0.3 }
    }
}
