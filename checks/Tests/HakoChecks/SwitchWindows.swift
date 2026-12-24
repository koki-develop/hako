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

        /// A probe, not for main: the first press after a start, on a Mac with no time to spare.
        @Test("the first press goes one window on while the Mac is busy")
        func busy() async throws {
            let busy = try (0..<2 * ProcessInfo.processInfo.activeProcessorCount).map { _ in
                let process = Process()
                process.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
                process.standardOutput = FileHandle.nullDevice
                try process.run()
                return process
            }
            defer { for process in busy { process.terminate() } }
            try await withWindows([.red, .green, .blue]) { hako, app in
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.blue, .green, .red], chosen: .green, in: hako,
                        "the windows are listed")
                    try await Keyboard.press(.escape, .maskAlternate)
                    try await Switcher.waitHidden(hako, "Escape hides the list")
                }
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

        /// The picture can be there before the button is down. That is a click like any
        /// other, so this tries again with another Hako. The Macs of CI with macOS 27 leave
        /// the page out of films of the screen, so when the picture came cannot be told there.
        @Test("a window whose picture comes while the button is down is gone to")
        func pictureComes() async throws {
            if #available(macOS 27, *) { return }
            for _ in 1...3 {
                if try await pressBeforePicture() { return }
            }
            throw CheckFailure("the picture was there before the button was down, 3 times")
        }

        /// Presses on a window in the list, lets go once its picture is there and checks
        /// that this goes to the window. Gives false when it had its picture before.
        private func pressBeforePicture() async throws -> Bool {
            var isInTime = false
            try await withWindows([.red, .green, .blue]) { hako, app in
                let windows: [WindowsApp.Colour] = [.blue, .green, .red]
                try await Keyboard.hold(.maskAlternate) {
                    let (film, (red, pressed)) = try await ColourFilm.take {
                        () async throws -> (CGPoint, Double) in
                        try await Keyboard.press(.tab, .maskAlternate)
                        // Asking for what is in it takes longer than the pictures do.
                        try await wait(
                            for: "the list shows", in: hako, every: .milliseconds(5)
                        ) {
                            Switcher.window(of: hako) != nil
                        }
                        guard let list = Switcher.window(of: hako)?.frame else {
                            throw CheckFailure("the list went away")
                        }
                        // On the last of three alike, whose picture is taken last. It is
                        // alone in a second row on a display as small as that of CI.
                        let red =
                            list.width > list.height * 2
                            ? CGPoint(x: list.minX + list.width * 5 / 6, y: list.midY)
                            : CGPoint(
                                x: list.minX + list.width / 4, y: list.minY + list.height * 3 / 4)
                        let pressed = try await Pointer.hold(at: red, .maskAlternate) {
                            try await waitPictures(of: windows, in: hako)
                            try check(
                                Switcher.frame(of: .red, in: hako).contains(red),
                                "the button is down on the red window")
                        }
                        return (red, pressed)
                    }
                    guard let came = film.first(.red, at: red) else {
                        throw CheckFailure("the film does not have the picture")
                    }
                    say("the picture came \(came - pressed) seconds after the button went down")
                    // The page has it a moment before the display does, and hears of the
                    // button a moment late.
                    isInTime = came - pressed > 0.1
                    if isInTime {
                        try await Switcher.waitHidden(
                            hako, "letting go of the button hides the list")
                    }
                }
                try await Pointer.park()
                if isInTime { try await app.type("1", into: .red, in: hako) }
            }
            return isInTime
        }

        @Test("another hotkey goes to the windows too, and to those of Hako")
        func hotkey() async throws {
            try await withWindows([.red, .green]) { hako, app in
                try await WayIn.launcherShortcut.open(hako)
                try await SettingsWindow.show(.windows, in: hako)
                try await waitHotkey("オプション タブ", hako, of: .switcher)
                try await startChoosing(hako, of: .switcher)
                try await Pressed.controlOptionK.press()
                try await waitHotkey(Pressed.controlOptionK.name, hako, of: .switcher)

                try await goBack(with: .k, [.maskControl, .maskAlternate])
                try await app.type("1", into: .green, in: hako)
                try await goBack(with: .k, [.maskControl, .maskAlternate])
                try await SettingsWindow.waitInFront(hako, "the settings are gone back to")
                try await goBack(with: .k, [.maskControl, .maskAlternate])
                try await app.type("2", into: .green, holding: "12", in: hako)

                // The settings stay behind, and are not used as the launcher hides.
                try await app.activate(.red)
                try await app.activate(.green)
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides it")
                try await app.waitKeyboard(on: .green, in: hako)
                try await goBack(with: .k, [.maskControl, .maskAlternate])
                try await app.type("3", into: .red, in: hako)
            }
        }

        @Test("from the launcher the list stays until a window is chosen")
        func fromTheLauncher() async throws {
            try await withWindows([.red, .green, .blue]) { hako, app in
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type("switch windows")
                try await waitView(hako, "the switcher is found first") {
                    $0.input == "switch windows"
                        && $0.selected == "ウィンドウを切り替える Hako オプション タブ"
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
                try await Permission.waitAskingAboutPictures(
                    hako, "macOS asks about pictures while the permissions show")
                try await wait(for: "the switch of the screen turns on", in: hako) {
                    PermissionsWindow.switches(of: hako) == [false, true]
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
                try await PermissionsWindow.giveControl(hako)
                try PermissionsWindow.close(hako)
                try await PermissionsWindow.waitClosed(hako, "the permissions are closed again")

                try await app.activate(.red)
                try await app.activate(.green)
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.green, .red], chosen: .red, in: hako, "the windows are listed")
                    try await waitPictures(of: [.red, .green], in: hako)
                    try await checkStays(hako)
                }
                try await app.type("1", into: .red, in: hako)
            }
        }

        @Test("with the permissions given before, macOS asks the rest as Hako starts")
        func givenBefore() async throws {
            try await withWindows([.red, .green], asked: false) { hako, app in
                try await app.activate(.red)
                try await app.activate(.green)
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.green, .red], chosen: .red, in: hako, "the windows are listed")
                    try await checkStays(hako)
                }
                try await app.type("1", into: .red, in: hako)
            }
        }
    }
}

/// Checks that macOS asks nothing over the list, which would take its keyboard.
private func checkStays(_ hako: Hako) async throws {
    try await Task.sleep(for: .seconds(1))
    try check(!Permission.isAskingAboutPictures(), "macOS asks nothing over the list")
    try check(Switcher.window(of: hako) != nil, "the list stays")
}

/// Starts Hako in the background, and an app with the windows once Hako listens for its
/// hotkeys. Checks that the record has none of their titles. Unless `asked`, macOS asks
/// about pictures of the screen as Hako starts.
private func withWindows(
    _ colours: [WindowsApp.Colour], allowed: Bool = true, asked: Bool = true,
    _ body: (Hako, WindowsApp) async throws -> Void
) async throws {
    for permission in Permission.allCases {
        if allowed { try permission.give(asked: asked) } else { try permission.forget() }
    }
    defer { for permission in Permission.allCases { try? permission.forget() } }
    func before() throws {
        if !asked { try Remembered.forgetAskedAboutPictures() }
    }
    try await withHako(japanese + ["--login"], start: .opened, before: before) { hako in
        try await Record.wait(
            for: "Hako listens for its hotkeys", in: hako, lines: "registered the global hotkeys")
        if !asked {
            try await Permission.waitAskingAboutPictures(hako, "macOS asks as Hako starts")
            try Permission.allowPictures()
        }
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
