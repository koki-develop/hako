import AppKit
import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// Not for merge: what a person has in the Hako of the last release stays once the
/// next one has taken its place, and what is in the clipboard history stays and is
/// read from one Hako to the next. `HAKO_APP` is /Applications/Hako.app, where each
/// Hako is put: the last release (`PROBE_LAST`), and builds that came after it
/// (`PROBE_BUILDS`, with colons between them).
extension Checks {
    @Suite struct Probe {
        /// Each is put there by hand.
        @Test("by hand") func byHand() async throws {
            let builds = named("PROBE_BUILDS").split(separator: ":").map(String.init)
            try await withFirst(named("PROBE_LAST")) { hako in
                try await waitReady(hako, count: 1)
                try await chooseSettings(hako)
                try await copyAll()
                try await checkHistory(hako)
                var latest = hako
                for (index, build) in builds.enumerated() {
                    latest.stop()
                    try put(build)
                    latest = try await start(count: 2 * index + 2)
                    try await checkSettings(latest)
                    try await checkHistory(latest)
                    if index == 0 { try await checkAsksForTheScreen(latest) }
                    try await checkWindows(latest)

                    try await quit(latest)
                    latest = try await start(count: 2 * index + 3)
                    try await checkHistory(latest)
                    try await checkWindows(latest)
                    try checkNobodyIsAsked("after Hako is opened again")
                    say("ok: build \(index + 1) has the settings and the history, also reopened")
                }
                try await quit(latest)
            }
        }

        /// An app that has the keys of a new action keeps them.
        @Test("taken keys") func takenKeys() async throws {
            let build = named("PROBE_BUILDS").split(separator: ":").map(String.init)[0]
            let taken = Pressed(
                key: .left, held: [.maskControl, .maskAlternate], name: "⌃ ⌥ ←")
            try await withFirst(named("PROBE_LAST")) { hako in
                try await waitReady(hako, count: 1)
                try await WayIn.menuBar.open(hako)
                try await chooseForTextEdit(taken, hako)
                hako.stop()
                try put(build)
                let new = try await start(count: 2)
                defer { new.stop() }
                try await WayIn.menuBar.open(new)
                try await SettingsWindow.show(.windows, in: new)
                try await waitHotkey("なし", new, of: .leftHalf)
                try await waitHotkey("⌃ ⌥ →", new, of: .rightHalf)
                try await SettingsWindow.show(.apps, in: new)
                try await Keyboard.type("textedit")
                try await waitAppHotkey(taken.name, new)
                try await Keyboard.press(.w, .maskCommand)
                try await SettingsWindow.waitClosed(new, "Command+W closes the settings")
                try Desktop.activateFinder()
                try await taken.press()
                try await TextEdit.waitInFront(in: new)
                say("ok: the app keeps its hotkey, and the new action has none")
            }
        }

        /// The last release updates itself from the release.
        @Test("by itself") func byItself() async throws {
            try await withFirst(named("PROBE_LAST")) { hako in
                try await waitReady(hako, count: 1)
                try await chooseSettings(hako)
                try await copyAll()
                try await checkHistory(hako)
                try await waitUpdated(hako)
                try await waitReady(hako, count: 2)
                try await checkSettings(hako)
                try await checkHistory(hako)
                try await checkAsksForTheScreen(hako)
                try await checkWindows(hako)
                try await quit(hako)
                let again = try await start(count: 3)
                try await checkSettings(again)
                try await checkHistory(again)
                try await checkWindows(again)
                try checkNobodyIsAsked("after Hako is opened again")
                try await quit(again)
            }
        }

        /// Homebrew installs it, removes it with all it left, and installs it again.
        @Test("zapped") func zapped() async throws {
            try await withBrewed { hako in
                let installed = try HakoApp.version()
                try check(installed == named("PROBE_NEW"), "Homebrew installs \(installed)")
                try await chooseSettings(hako)
                try await copyAll()
                try await checkHistory(hako)
                try zap()
                let left = try chosenHotkey()
                try check(left.isEmpty, "the hotkey is still there: \(left)")
                try brewInstall()
                let new = try await Hako.start([], .opened)
                defer { new.stop() }
                try await WelcomeWindow.waitInFront(new, "Hako is as on its first start")
                try await MenuBar.choose("設定…", in: new)
                try await SettingsWindow.waitInFront(new, "the settings open")
                try await waitHotkey(Pressed.optionSpace.name, new)
                try await waitLaunchAtLogin(false, new, "it is installed again")
                try await SettingsWindow.show(.apps, in: new)
                try await Keyboard.type("textedit")
                try await waitAppHotkey("なし", new)
                try await SettingsWindow.show(.clipboardHistory, in: new)
                try await waitHotkey(Pressed.shiftCommandV.name, new, of: .clipboardHistory)
                try check(SettingsWindow.period(in: new) == "1か月", "it is kept for a month")
                try await Keyboard.press(.w, .maskCommand)
                try await SettingsWindow.waitClosed(new, "Command+W closes the settings")
                try WelcomeWindow.close(new)
                try await WelcomeWindow.waitClosed(new, "the welcome is closed")
                try await Pressed.shiftCommandV.press()
                try await waitListed(new) { $0.names.isEmpty }
                say("ok: installed again, Hako has its first settings and no history")
            }
        }

        /// The same for one that Homebrew installed before and that updated itself.
        /// It says what is left, whichever it is.
        @Test("zapped after an update") func zappedAfterUpdate() async throws {
            try brew(
                "brew tap koki-develop/tap; cd \"$(brew --repository koki-develop/tap)\" && git checkout -q $PROBE_TAP"
            )
            try await withBrewed { hako in
                let installed = try HakoApp.version()
                say("--- Homebrew installed Hako \(installed)")
                try await chooseSettings(hako)
                try await waitUpdated(hako)
                try brew("cd \"$(brew --repository koki-develop/tap)\" && git checkout -q main")
                try brew("brew outdated --cask; brew upgrade --cask koki-develop/tap/hako; true")
                try brew(
                    "grep -c defaults \"$(brew --caskroom)\"/hako/.metadata/*/*/Casks/hako.*; true")
                try zap()
                let left = try chosenHotkey()
                say("--- left after zap: '\(left)'")
                try brewInstall()
                let new = try await Hako.start([], .opened)
                defer { new.stop() }
                try await Record.wait(
                    for: "Hako is ready", in: new, lines: "the launcher's page has drawn")
                try await pause(.seconds(3), while: "a window shows")
                try await MenuBar.choose("設定…", in: new)
                try await SettingsWindow.waitInFront(new, "the settings open")
                say("--- installed again, the hotkey is \(SettingsWindow.hotkey(in: new) ?? "?")")
            }
        }
    }
}

private func brew(_ script: String) throws {
    let printed = try run("/bin/bash", ["-c", "export PATH=/opt/homebrew/bin:$PATH; \(script)"])
    say("--- \(script)\n\(printed)")
}

private func brewInstall() throws {
    try brew("brew install --cask koki-develop/tap/hako")
    // macOS would ask whether to open what was downloaded.
    try run("/usr/bin/xattr", ["-dr", "com.apple.quarantine", try HakoApp.path()])
}

private func zap() throws {
    try brew("brew uninstall --cask --zap koki-develop/tap/hako")
    let isThere = FileManager.default.fileExists(atPath: try HakoApp.path())
    try check(!isThere, "the app is still there")
}

/// What macOS gives an app for the setting, also from memory.
private func chosenHotkey() throws -> String {
    try run(
        "/usr/bin/osascript",
        [
            "-l", "JavaScript", "-e", "ObjC.import('Foundation')", "-e",
            "$.NSUserDefaults.alloc.initWithSuiteName('me.koki.hako')"
                + ".stringForKey('launcherHotkey').js || ''",
        ])
}

private func withBrewed(_ body: (Hako) async throws -> Void) async throws {
    try HakoApp.requireCI()
    try? Hako.killAll()
    let place = try HakoApp.path()
    if FileManager.default.fileExists(atPath: place) {
        try FileManager.default.removeItem(atPath: place)
    }
    try brew("brew uninstall --cask --force koki-develop/tap/hako; true")
    try brewInstall()
    try StartAtLogin.remove()
    try Permission.control.give()
    defer { for permission in Permission.allCases { try? permission.forget() } }
    try await withHako(["--login"], start: .opened) { hako in
        try await waitReady(hako, count: 1)
        try await body(hako)
    }
}

private let launcherKeys = Pressed.controlOptionK
private let appKeys = Pressed.f5
/// What a hotkey says in the last release while it waits for keys.
private let lastWaiting = "キーを押してください"
private let copiedText = "text-copied"
private let oldText = "old-copied"

private func named(_ variable: String) -> String {
    ProcessInfo.processInfo.environment[variable] ?? ""
}

private func put(_ app: String) throws {
    let place = try HakoApp.path()
    if FileManager.default.fileExists(atPath: place) {
        try FileManager.default.removeItem(atPath: place)
    }
    try FileManager.default.copyItem(atPath: app, toPath: place)
    let said = try run("/usr/bin/codesign", ["-dvvv", place])
    let lines = said.split(separator: "\n").filter {
        $0.hasPrefix("CDHash=") || $0.hasPrefix("TeamIdentifier=")
    }
    let version = try HakoApp.version()
    say("--- put Hako \(version) there: \(lines.joined(separator: " "))")
}

private func withFirst(_ app: String, _ body: (Hako) async throws -> Void) async throws {
    try HakoApp.requireCI()
    try? Hako.killAll()
    try put(app)
    try StartAtLogin.remove()
    try Permission.control.give()
    defer { for permission in Permission.allCases { try? permission.forget() } }
    try Permission.seeScreen.forget()
    try await withHako(
        ["--login"], start: .opened, before: { try Remembered.forgetAskedAboutPictures() }, body)
}

private func start(count: Int) async throws -> Hako {
    let hako = try await Hako.start(["--login"], .opened)
    try await waitReady(hako, count: count)
    return hako
}

private func waitReady(_ hako: Hako, count: Int) async throws {
    try await Record.wait(
        for: "Hako listens for the hotkeys", in: hako, lines: "registered the global hotkeys",
        count: count)
    try await Record.wait(
        for: "the page of the launcher is ready", in: hako, lines: "the launcher's page has drawn",
        count: count)
    try await Record.wait(
        for: "the history is open", in: hako, lines: "opened the clipboard history",
        count: count)
    try checkNobodyIsAsked("once the history is open")
}

/// Longer than Hako has to be left alone before it updates itself.
private func waitUpdated(_ hako: Hako) async throws {
    let new = named("PROBE_NEW")
    try await hako.waitReplaced("Hako updates itself", timeout: .seconds(240))
    let there = try HakoApp.version()
    try check(there == new, "it is Hako \(there), not \(new)")
    say("ok: Hako updated itself to \(there)")
}

/// As a person quits it, from the menu.
private func quit(_ hako: Hako) async throws {
    try await MenuBar.choose("Hako を終了", in: hako)
    let end = ContinuousClock.now + .seconds(20)
    while hako.isRunning {
        try check(ContinuousClock.now < end, "Hako did not quit")
        try await Task.sleep(for: .milliseconds(100))
    }
    say("ok: Hako quit from its menu")
}

/// macOS asks in windows of these: for the keychain, for a permission, and others.
private func checkNobodyIsAsked(_ when: String) throws {
    let asking = ScreenWindow.onScreen().filter {
        [
            "SecurityAgent", "coreauthd", "coreautha", "UserNotificationCenter",
            "CoreServicesUIAgent",
        ]
        .contains($0.owner) || $0.owner.lowercased().contains("accessauthwarn")
    }
    let owners = asking.map(\.owner)
    try check(owners.isEmpty, "macOS asks something \(when): \(owners)")
    say("ok: macOS asks nothing \(when)")
}

private func chooseSettings(_ hako: Hako) async throws {
    // An open window holds an update back.
    try await WayIn.menuBar.open(hako)
    try await SettingsWindow.pressHotkey(in: hako)
    try await waitHotkey(lastWaiting, hako)
    try await launcherKeys.press()
    try await waitHotkey(launcherKeys.name, hako)
    try await SettingsWindow.pressLaunchAtLogin(in: hako)
    try await waitLaunchAtLogin(true, hako, "the switch is pressed")
    try await chooseForTextEdit(appKeys, hako)
    try await Keyboard.press(.w, .maskCommand)
    try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
    let kept = try run("/usr/bin/defaults", ["read", try HakoApp.identifier()])
    say("--- kept:\n\(kept)")
}

/// Leaves the settings open.
private func chooseForTextEdit(_ keys: Pressed, _ hako: Hako) async throws {
    try await SettingsWindow.show(.apps, in: hako)
    try await Keyboard.type("textedit")
    try await wait(
        for: "TextEdit is found", in: hako, seen: "\(SettingsWindow.apps(in: hako))"
    ) {
        SettingsWindow.apps(in: hako).first?.hasPrefix("TextEdit ") == true
    }
    try await SettingsWindow.pressApp("TextEdit", in: hako)
    try await waitAppHotkey(lastWaiting, hako)
    try await keys.press()
    try await waitAppHotkey(keys.name, hako)
}

private func waitAppHotkey(_ name: String, _ hako: Hako) async throws {
    try await wait(
        for: "the hotkey of TextEdit says \"\(name)\"", in: hako,
        seen: "\(SettingsWindow.hotkey(ofApp: "TextEdit", in: hako) as Any)"
    ) {
        SettingsWindow.hotkey(ofApp: "TextEdit", in: hako) == name
    }
}

private func checkSettings(_ hako: Hako) async throws {
    try await checkOpens(launcherKeys, hako)
    try await Pressed.optionSpace.press()
    try await holds("Option+Space opens nothing", in: hako, for: .seconds(1)) {
        Launcher.windows(of: hako).isEmpty
    }
    try await WayIn.menuBar.open(hako)
    try await waitHotkey(launcherKeys.name, hako)
    try await waitLaunchAtLogin(true, hako, "Hako is another one")
    try await SettingsWindow.show(.apps, in: hako)
    try await Keyboard.type("textedit")
    try await waitAppHotkey(appKeys.name, hako)
    try await SettingsWindow.show(.clipboardHistory, in: hako)
    try await waitHotkey(Pressed.shiftCommandV.name, hako, of: .clipboardHistory)
    let period = SettingsWindow.period(in: hako)
    try check(period == "1か月", "the history is kept for \(period ?? "?")")
    try await Keyboard.press(.w, .maskCommand)
    try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
    say("ok: the settings stayed")
}

/// The first Option+Tab after the update, by someone whose Hako may control other apps
/// already, asks for the screen, and macOS asks the rest at once.
private func checkAsksForTheScreen(_ hako: Hako) async throws {
    let app = try WindowsApp([.red, .green])
    defer { app.quit() }
    try await app.activate(.red)
    try await app.activate(.green)
    try await Keyboard.chord(.tab, .maskAlternate)
    try await PermissionsWindow.waitInFront(hako, "Option+Tab shows the permissions")
    try await wait(
        for: "it says that the screen alone is missing", in: hako,
        seen: "\(PermissionsWindow.switches(of: hako))"
    ) {
        PermissionsWindow.switches(of: hako) == [true, false]
    }
    try Permission.seeScreen.give(asked: false)
    try await Permission.waitAskingAboutPictures(hako, "macOS asks about pictures")
    try Permission.allowPictures()
    try await wait(
        for: "the switch of the screen turns on", in: hako,
        seen: "\(PermissionsWindow.switches(of: hako))"
    ) {
        PermissionsWindow.switches(of: hako) == [true, true]
    }
    try PermissionsWindow.close(hako)
    try await PermissionsWindow.waitClosed(hako, "the permissions are closed")
    say("ok: the first Option+Tab asks for the screen, which is given")
}

/// The new hotkeys are those the design has, one moves a window, and Option+Tab goes to
/// another.
private func checkWindows(_ hako: Hako) async throws {
    try await WayIn.menuBar.open(hako)
    try await SettingsWindow.show(.windows, in: hako)
    try await waitHotkey("⌥ ⇥", hako, of: .switcher)
    try await waitHotkey("⌃ ⌥ ←", hako, of: .leftHalf)
    try await waitHotkey("⌃ ⌥ →", hako, of: .rightHalf)
    try await Keyboard.press(.w, .maskCommand)
    try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")

    try await TextEdit.typeInEmptyDocument("1")
    for (key, isRight) in [(Key.left, false), (.right, true)] {
        try await Keyboard.press(key, [.maskControl, .maskAlternate])
        try await wait(
            for: "TextEdit goes to the \(isRight ? "right" : "left") half", in: hako,
            seen: "\(String(describing: try? TextEdit.frame()))"
        ) {
            let (frame, area) = (try TextEdit.frame(), try Desktop.usableArea())
            return abs(frame.width - area.width / 2) <= 1
                && abs(frame.minX - (isRight ? area.midX : area.minX)) <= 1
                && abs(frame.height - area.height) <= 4
        }
    }

    let app = try WindowsApp([.red, .green])
    defer { app.quit() }
    try await app.activate(.red)
    try await app.activate(.green)
    try await Keyboard.hold(.maskAlternate) {
        try await Keyboard.press(.tab, .maskAlternate)
        try await wait(
            for: "the list has the windows, and the one before is chosen", in: hako,
            seen: "\(Switcher.titles(in: hako)), chosen: \(Switcher.chosen(in: hako))"
        ) {
            Switcher.window(of: hako) != nil
                && Switcher.titles(in: hako).starts(with: ["green-window", "red-window"])
                && Switcher.titles(in: hako).count > 2
                && Switcher.chosen(in: hako) == ["red-window"]
        }
        try await Task.sleep(for: .seconds(1))
        try check(!Permission.isAskingAboutPictures(), "macOS asks something over the list")
        try check(Switcher.window(of: hako) != nil, "the list went away")
    }
    try await app.type("1", into: .red, in: hako)
    say("ok: the new hotkeys move a window and go to another one")
}

private func png() throws -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 40, pixelsHigh: 30, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)
    return try #require(bitmap?.representation(using: .png, properties: [:]))
}

/// Copies two texts, an image and a file, in this order.
private func copyAll() async throws {
    try await copy(oldText)
    try await copy(copiedText)
    let image = NSPasteboardItem()
    image.setData(try png(), forType: .png)
    try await putOnClipboard([image], "the image")
    let file = FileManager.default.temporaryDirectory.appending(path: "one.txt")
    try Data("a".utf8).write(to: file)
    try await putOnClipboard([file as NSURL], "the file")
}

private func putOnClipboard(_ objects: [any NSPasteboardWriting], _ what: String) async throws {
    NSPasteboard.general.clearContents()
    let written = NSPasteboard.general.writeObjects(objects)
    try check(written, "\(what) was not copied")
    try await pause(.seconds(1.5), while: "Hako reads \(what)")
}

/// The four are listed, the text is pasted, and the image is what was copied.
private func checkHistory(_ hako: Hako) async throws {
    let isImage = { (name: String) in
        name != copiedText && name != oldText && !name.hasPrefix("one.txt")
    }
    let listsAll = { (view: LauncherView) in
        view.names.count == 4 && view.names.contains(copiedText)
            && view.names.contains(oldText)
            && view.names.contains { $0.hasPrefix("one.txt") }
            && view.names.contains(where: isImage)
    }
    try await TextEdit.typeInEmptyDocument("1")
    try await Pressed.shiftCommandV.press()
    try await waitListed(hako, listsAll)
    try await Keyboard.type(copiedText)
    try await waitListed(hako) { $0.names == [copiedText] && $0.selected == copiedText }
    try await Keyboard.press(.enter)
    try await TextEdit.wait(toHold: "1\(copiedText)", in: hako, "the text is pasted")

    try await Pressed.shiftCommandV.press()
    try await waitListed(hako, listsAll)
    let names = Accessibility.view(of: hako)?.names ?? []
    let index = try #require(names.firstIndex(where: isImage))
    for _ in 0..<index { try await Keyboard.press(.down) }
    try await waitListed(hako) { !$0.selected.isEmpty && isImage($0.selected) }
    try await Keyboard.chord(.enter, .maskCommand)
    try await Launcher.waitHidden(hako, "Command+Enter hides the history")
    let image = NSPasteboard.general.data(forType: .png)
    let copied = try png()
    try check(image == copied, "the image is another one: \(image?.count ?? 0) bytes")

    let folder = try Remembered.folder().appending(path: "clipboard")
    let start = try FileHandle(forReadingFrom: folder.appending(path: "history.db"))
        .read(upToCount: 15)
    try check(start != Data("SQLite format 3".utf8), "the file of the history is not encrypted")
    say("ok: the history lists \(names), and the text and the image are read")
}
