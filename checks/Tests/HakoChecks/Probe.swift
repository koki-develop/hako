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
        /// The next build is put there by hand.
        @Test("by hand") func byHand() async throws {
            try await keepsSettings(replacedBy: byHandOnce)
        }

        /// The last release updates itself from the release.
        @Test("by itself") func byItself() async throws {
            try await keepsSettings(replacedBy: byItselfOnce)
        }

        /// Whether 設定… in the menu bar opens the settings each time, right after Hako
        /// started. What fails is looked at and counted.
        @Test("menu to settings") func menuToSettings() async throws {
            try put(named("PROBE_LAST"))
            try? FileManager.default.createDirectory(
                atPath: evidenceFolder, withIntermediateDirectories: true)
            var failed = 0
            let rounds = Int(named("PROBE_ROUNDS")) ?? 1
            for round in 1...rounds {
                say("--- round \(round) of \(rounds)")
                try await withHako(["--login"] + japanese) { hako in
                    if try await !menuOpensSettings(hako, round) { failed += 1 }
                }
            }
            say("--- \(failed) of \(rounds) rounds did not open the settings")
        }

        /// The same for what Hako does with windows and apps.
        @Test("windows by hand") func windowsByHand() async throws {
            try await worksWithWindows(replacedBy: byHandOnce)
        }

        @Test("windows by itself") func windowsByItself() async throws {
            try await worksWithWindows(replacedBy: byItselfOnce)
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

private let evidenceFolder = "/tmp/menu-evidence"

/// Chooses 設定… and says whether the settings came. When not, it keeps the screen and
/// what the threads of Hako do, and tries once more.
private func menuOpensSettings(_ hako: Hako, _ round: Int) async throws -> Bool {
    try await MenuBar.choose("設定…", in: hako)
    // Before the settings can be there: whether the menu took the click.
    let menuAfterClick = MenuBar.isOpen(hako)
    for _ in 1...50 where !SettingsWindow.isInFront(hako) {
        try await Task.sleep(for: .milliseconds(200))
    }
    if SettingsWindow.isInFront(hako) { return true }
    say("MISSED: round \(round), the menu was open right after the click: \(menuAfterClick)")
    say(
        "MISSED: the menu is open now: \(MenuBar.isOpen(hako)), in front: "
            + "\((try? Desktop.frontmostApp()) ?? "?")\n\(Evidence.onScreenWindows())")
    _ = try? run("/usr/sbin/screencapture", ["-x", "\(evidenceFolder)/\(round).png"])
    _ = try? run(
        "/usr/bin/sudo",
        ["/usr/bin/sample", "\(hako.pid)", "2", "-file", "\(evidenceFolder)/\(round).txt"])
    do {
        try await WayIn.menuBar.open(hako)
        say("MISSED: the second time it opens")
    } catch {
        say("MISSED: the second time it does not open either: \(error)")
    }
    return false
}

/// Gives the Hako that took the place of the first one.
private typealias Replace = (Hako) async throws -> Hako

private func byHandOnce(_ hako: Hako) async throws -> Hako {
    hako.stop()
    try put(named("PROBE_BUILDS").split(separator: ":").map(String.init)[0])
    return try await start(count: 2)
}

private func byItselfOnce(_ hako: Hako) async throws -> Hako {
    try await waitUpdated(hako)
    try await waitReady(hako, count: 2)
    return hako
}

private func keepsSettings(replacedBy replace: Replace) async throws {
    try await withFirst(named("PROBE_LAST")) { hako in
        try await waitReady(hako, count: 1)
        try await chooseSettings(hako)
        try await copyAll()
        try await checkHistory(hako)
        let new = try await replace(hako)
        try await checkSettings(new)
        try await checkHistory(new)
        try await quit(new)
        let again = try await start(count: 3)
        try await checkSettings(again)
        try await checkHistory(again)
        try checkNobodyIsAsked("after Hako is opened again")
        try await quit(again)
        say("ok: the settings and the history stayed, also reopened")
    }
}

private func worksWithWindows(replacedBy replace: Replace) async throws {
    let library = try TestLibrary()
    defer { library.removeAll() }
    // The permission is given to the identifier of what is there.
    try? Hako.killAll()
    try put(named("PROBE_LAST"))
    try FinderPermission.give()
    defer { try? FinderPermission.forget() }
    // The user talked to the Bot Hako before.
    let server = try ModelServer(saying: "Fine, thanks.", uses: [])
    try await server.start()
    defer { server.stop() }
    var talked: TalkedBefore?
    defer { try? talked?.restore() }
    let talk: () throws -> Void = {
        try AiFeatures.write(on: true)
        talked = try TalkedBefore([saidBefore], did: [], server: server)
        try Remembering.write()
    }
    try await withTestApps(TestApps.init) { apps in
        try apps.make("Obsidian", identifier: "md.obsidian")
        try apps.register("Obsidian")
        try library.make(filesOfObsidian)
        try await withFirst(named("PROBE_LAST"), seesScreen: true, before: talk) { hako in
            try await waitReady(hako, count: 1)
            try await WayIn.menuBar.open(hako)
            try await SettingsWindow.show(.windows, in: hako)
            try await startChoosing(hako, of: .rightHalf)
            try await rightKeys.press()
            try await waitHotkey(rightKeys.name, hako, of: .rightHalf)
            try await Keyboard.press(.w, .maskCommand)
            try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
            try await checkWindows(hako)
            try await makeBot(hako)
            try await checkRemembers(hako, "the last release")
            let new = try await replace(hako)
            try await checkWindows(new)
            try await checkSearchMoves(new)
            try await checkSaysHotkeyAndCopy(new)
            try await checkUninstalls(new, apps, library)
            try await checkAiStaysOn(new)
            try await checkBotStays(new)
            try await checkRemembers(new, "the notes of the new one")
            try Remembering.checkCarriedOver()
            try await checkBotAnswers(new)
            try checkNobodyIsAsked("after an app is uninstalled")
            try await quit(new)
            let again = try await start(count: 3)
            try await checkWindows(again)
            try await checkSearchMoves(again)
            try await checkSaysHotkeyAndCopy(again)
            try await checkBotStays(again)
            try await checkRemembers(again, "the notes, also reopened")
            try Remembering.checkCarriedOver()
            try checkNobodyIsAsked("after Hako is opened again")
            try await quit(again)
            say("ok: the windows and the uninstall work, also reopened")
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
/// What the user chose for the right half.
private let rightKeys = Pressed.controlOptionK
private let filesOfObsidian = "Application Support/obsidian"
private let appKeys = Pressed.f5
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

private func withFirst(
    _ app: String, seesScreen: Bool = false, before talk: () throws -> Void = {},
    _ body: (Hako) async throws -> Void
) async throws {
    try HakoApp.requireCI()
    try? Hako.killAll()
    try put(app)
    try StartAtLogin.remove()
    try Permission.control.give()
    defer { for permission in Permission.allCases { try? permission.forget() } }
    if seesScreen {
        try Permission.seeScreen.give(asked: false)
    } else {
        try Permission.seeScreen.forget()
    }
    func before() throws {
        if seesScreen { try Remembered.forgetAskedAboutPictures() }
        try talk()
    }
    try await withHako(["--login"], start: .opened, before: before) { hako in
        if seesScreen {
            try await Permission.waitAskingAboutPictures(hako, "macOS asks as Hako starts")
            try Permission.allowPictures()
        }
        try await body(hako)
    }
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
        for: "the page of the launcher is ready", in: hako,
        lines: "the launcher's page (has drawn|did not draw within)", count: count)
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
    try await waitHotkey(waiting, hako)
    try await launcherKeys.press()
    try await waitHotkey(rightKeys.name, hako)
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
    try await waitAppHotkey(waiting, hako)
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

/// Waits until TextEdit fills the half.
private func waitHalf(isRight: Bool, _ hako: Hako) async throws {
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

/// A place found in the search of the launcher moves the window in front.
private func checkSearchMoves(_ hako: Hako) async throws {
    try await TextEdit.typeInEmptyDocument("1")
    try await rightKeys.press()
    try await waitHalf(isRight: true, hako)
    try await showLauncher(hako)
    try await Keyboard.paste("左半分", into: hako)
    try await waitView(hako, "左半分 is the first one") {
        $0.input == "左半分"
            && $0.selected.hasPrefix("左半分 ウィンドウ コントロール オプション 左矢印")
    }
    try await Keyboard.press(.enter)
    try await Launcher.waitHidden(hako, "Enter hides the launcher")
    try await waitHalf(isRight: false, hako)
    try await Keyboard.type("2")
    try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard")
    say("ok: 左半分 from the search moves the window")
}

/// The selected row says the hotkey the user chose, and an answer that is copied is
/// said to be, while the keyboard is where it was.
private func checkSaysHotkeyAndCopy(_ hako: Hako) async throws {
    try await TextEdit.typeInEmptyDocument("1")
    try await showLauncher(hako)
    try await Keyboard.paste("右半分", into: hako)
    try await waitView(hako, "右半分 says the hotkey that was chosen") {
        $0.input == "右半分" && $0.selected == "右半分 ウィンドウ コントロール オプション K"
    }
    try await Keyboard.press(.escape)
    try await Launcher.waitHidden(hako, "Escape hides the launcher")
    try await calculate(hako)
    try await Keyboard.press(.enter)
    try await Notice.waitShown(hako, "a notice says that it was copied")
    try await Keyboard.press(.v, .maskCommand)
    try await TextEdit.wait(toHold: "125.4 cm", in: hako, "TextEdit gets the answer")
    try await Notice.waitGone(hako, "the notice goes away")
    say("ok: the row says its hotkey, and a copy is said to be one")
}

/// The user turned the AI features on before the update.
private func checkAiStaysOn(_ hako: Hako) async throws {
    try await WayIn.menuBar.open(hako)
    try await waitSwitch(on: true, hako)
    try await Keyboard.press(.w, .maskCommand)
    try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
    say("ok: the AI features stayed on")
}

/// The one that was open last is open first, which is the second Bot.
private func openHako(_ hako: Hako) async throws {
    try await waitBot("Hako", hako)
    let row = try BotsWindow.buttonFrame(starting: "Hako", in: hako)
    try await Pointer.click(at: CGPoint(x: row.midX, y: row.midY))
    try await Pointer.park()
    try await waitText(saidBefore, hako, "the conversation from before is there")
}

/// The workflow shows it.
private func keepPicture(_ name: String) async throws {
    try await pause(.seconds(1), while: "the window settles")
    try FileManager.default.createDirectory(
        atPath: evidenceFolder, withIntermediateDirectories: true)
    try run("/usr/sbin/screencapture", ["-x", "\(evidenceFolder)/\(name).png"])
}

/// The conversation from before goes on. Claude Code is downloaded first.
private func checkBotAnswers(_ hako: Hako) async throws {
    try await openBots(hako)
    try await openHako(hako)
    try await Keyboard.type("how are you")
    try await Keyboard.press(.enter)
    try await waitText(
        "Fine, thanks.", hako, "the Bot answers", timeout: .seconds(120))
    try await keepPicture("answered")
    try await closeBots(hako)
    say("ok: the Bot from before answers")
}

/// The user makes a second Bot in the last release, without a sign-in to Claude. The first
/// one is there from the start.
private func makeBot(_ hako: Hako) async throws {
    try await openBots(hako)
    try await waitBot("Hako", hako)
    try await waitText(saidBefore, hako, "the conversation is there in the last release")
    try await BotsWindow.press("Bot を作成", in: hako)
    try await wait(
        for: "the keyboard is on the name of the new Bot", in: hako,
        seen: BotsWindow.focused(in: hako)
    ) { BotsWindow.focused(in: hako) == "名前" }
    try await Keyboard.type(botName)
    try await Keyboard.press(.enter)
    try await waitBot(botName, hako)
    try await closeBots(hako)
}

/// The Bots from before are there and can be written to, and macOS asks nothing.
private func checkBotStays(_ hako: Hako) async throws {
    try await openBots(hako)
    try await waitBot("Hako", hako)
    try await waitBot(botName, hako)
    try await wait(for: "the Bot has the box to write in", in: hako) {
        (try? BotsWindow.boxFrame(in: hako)) != nil
    }
    try await pause(.seconds(5), while: "the Bots start")
    say("--- the Bots say: \(BotsWindow.texts(in: hako))")
    try check(BotsWindow.isInFront(hako), "the window of the Bots went away")
    try checkNobodyIsAsked("after the Bots are opened")
    try await closeBots(hako)
    say("ok: the Bots stayed")
}

/// What Claude Code remembered for the Bot Hako before the update, which goes in its notes.
private enum Remembering {
    static let about = "tea-is-liked"
    static let words = "Green tea without sugar."
    private static let file = "tea.md"
    private static let text = """
        ---
        name: tea
        description: \(about)
        metadata:
          type: user
        ---

        \(words)

        """
    private static let written = Date(timeIntervalSince1970: 1_797_000_000)

    /// The folder that the Bot of `TalkedBefore` works in.
    private static func folder() throws -> URL {
        try Remembered.folder().appending(path: "bots/a1b2c3d4e5f6")
    }

    private static func memory() throws -> URL {
        let named = String(
            try folder().path.map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" })
        return FileManager.default.homeDirectoryForCurrentUser
            .appending(path: ".claude/projects/\(named)/memory")
    }

    static func write() throws {
        let files = FileManager.default
        let place = try memory()
        try files.createDirectory(at: place, withIntermediateDirectories: true)
        try Data("- [tea](\(file)): \(about)\n".utf8).write(to: place.appending(path: "MEMORY.md"))
        let kept = place.appending(path: file)
        try Data(text.utf8).write(to: kept)
        try files.setAttributes([.modificationDate: written], ofItemAtPath: kept.path)
    }

    static func checkCarriedOver() throws {
        let files = FileManager.default
        let notes = try folder().appending(path: "knowledge")
        let there = try files.contentsOfDirectory(atPath: notes.path)
        try check(there == [file], "the notes are \(there)")
        let note = notes.appending(path: file)
        try check(try Data(contentsOf: note) == Data(text.utf8), "the note has other words")
        let at = try files.attributesOfItem(atPath: note.path)[.modificationDate] as? Date
        try check(at == written, "the note is of \(String(describing: at))")
        let kept = try memory().appending(path: file)
        try check(try Data(contentsOf: kept) == Data(text.utf8), "what was remembered changed")
        say("ok: what the Bot remembered is a note, with its date")
    }
}

/// The settings of the Bot Hako, from its menu, have it.
private func checkRemembers(_ hako: Hako, _ what: String) async throws {
    func waitFocused(_ name: String) async throws {
        try await wait(
            for: "the keyboard is on \(name)", in: hako, seen: BotsWindow.focused(in: hako)
        ) { BotsWindow.focused(in: hako) == name }
    }
    try await openBots(hako)
    try await waitBot("Hako", hako)
    let row = try BotsWindow.buttonFrame(starting: "Hako", in: hako)
    try await Pointer.rightClick(at: CGPoint(x: row.minX + 80, y: row.midY))
    try await waitFocused("名前を変更")
    try await Keyboard.press(.down, times: 2)
    try await waitFocused("設定")
    try await Keyboard.press(.enter)
    try await waitFocused("名前")
    try await waitBot(Remembering.about, hako)
    let one = try BotsWindow.buttonFrame(starting: Remembering.about, in: hako)
    try await Pointer.click(at: CGPoint(x: one.midX, y: one.midY))
    try await waitText(Remembering.words, hako, "it is there in \(what)")
    try await keepPicture("remembers-\(what.filter { $0.isLetter })")
    try await closeBots(hako)
}

private let botName = "notes"
private let saidBefore = "Said before."

private func waitBot(_ name: String, _ hako: Hako) async throws {
    try await wait(for: "the list has the Bot \(name)", in: hako) {
        (try? BotsWindow.buttonFrame(starting: name, in: hako)) != nil
    }
}

private func closeBots(_ hako: Hako) async throws {
    try BotsWindow.close(hako)
    try await BotsWindow.waitClosed(hako, "the window of the Bots closes")
}

/// An app goes to the Trash with its files.
private func checkUninstalls(_ hako: Hako, _ apps: TestApps, _ library: TestLibrary) async throws {
    try check(apps.isThere("Obsidian") && library.has(filesOfObsidian), "the app is there")
    try await showLauncher(hako)
    let words = try await openFilesOfOneThatRests(hako)
    try check(words.contains("obsidian"), "its folder is listed (read: \(words))")
    let trashed = try countInTrash()
    // A key pressed as the files show does nothing.
    try await pause(.seconds(1))
    try await Keyboard.press(.enter)
    try await wait(
        for: "the app and its folder go", in: hako,
        seen: "words: \(Accessibility.words(in: hako))"
    ) {
        !apps.isThere("Obsidian") && !library.has(filesOfObsidian)
    }
    try await Launcher.waitHidden(hako, "the launcher hides")
    let now = try countInTrash()
    try check(now >= trashed + 2, "they are in the Trash (it had \(trashed), and has \(now))")
    try await Record.wait(
        for: "the record says they went", in: hako,
        lines: "\\] moved .*Obsidian\\.app to the Trash, 0 files stayed")
    say("ok: an app goes to the Trash with its files")
}

/// The hotkeys are those the design has and the one that was chosen, they move a window,
/// and Option+Tab goes to another.
private func checkWindows(_ hako: Hako) async throws {
    try await WayIn.menuBar.open(hako)
    try await SettingsWindow.show(.windows, in: hako)
    try await waitHotkey("オプション タブ", hako, of: .switcher)
    try await waitHotkey("コントロール オプション 左矢印", hako, of: .leftHalf)
    try await waitHotkey(rightKeys.name, hako, of: .rightHalf)
    try await Keyboard.press(.w, .maskCommand)
    try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")

    try await TextEdit.typeInEmptyDocument("1")
    try await Keyboard.press(.left, [.maskControl, .maskAlternate])
    try await waitHalf(isRight: false, hako)
    try await rightKeys.press()
    try await waitHalf(isRight: true, hako)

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
    say("ok: the hotkeys move a window and go to another one")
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
