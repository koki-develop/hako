import AppKit
import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// Not for merge: the last release (`PROBE_LAST`) updates itself from the release to
/// the next one (`PROBE_NEW`), and what a person has stays.
extension Checks {
    @Suite struct Probe {
        @Test("by itself") func byItself() async throws {
            try await keepsSettings(replacedBy: byItselfOnce)
        }

        @Test("bots by itself") func botsByItself() async throws {
            let server = try ModelServer(saying: "Fine, thanks.", uses: [])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let talk: () throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore([saidBefore], did: [], server: server)
            }
            try await withFirst(named("PROBE_LAST"), before: talk) { hako in
                try await waitReady(hako, count: 1)
                try await askBot("how are you", hako, in: named("PROBE_LAST_CLAUDE"))
                try await waitUpdated(hako)
                try await waitReady(hako, count: 2)
                try await askBot("and now", hako, in: named("PROBE_NEW_CLAUDE"))
                try await Record.wait(
                    for: "Hako got the new Claude Code", in: hako,
                    lines: "got Claude Code \(named("PROBE_NEW_CLAUDE"))", count: 1)
                try await quit(hako)
                let again = try await start(count: 3)
                try await askBot("and again", again, in: named("PROBE_NEW_CLAUDE"))
                try await quit(again)
                say("ok: the Bot answers before and after the update, also reopened")
            }
        }
    }
}

private let saidBefore = "Said before."

/// The conversation from before is there, and the Bot answers one more time.
private func askBot(_ question: String, _ hako: Hako, in version: String) async throws {
    try await openBots(hako)
    try await waitText(saidBefore, hako, "the conversation is there")
    let answers = { BotsWindow.texts(in: hako).filter { $0 == "Fine, thanks." }.count }
    let before = answers()
    try await Keyboard.type(question)
    try await Keyboard.press(.enter)
    var ran: Set<String> = []
    try await wait(
        for: "the Bot answers \"\(question)\"", in: hako, timeout: .seconds(120),
        seen: "\(BotsWindow.texts(in: hako)), run: \(ran)"
    ) {
        ran.formUnion(try claudeCodesRunning())
        return answers() > before
    }
    let kept = try FileManager.default.contentsOfDirectory(
        atPath: try Remembered.folder().appending(path: "claude-code").path)
    say("--- Claude Code for \"\(question)\": run \(ran.sorted()), kept \(kept.sorted())")
    try check(ran.contains(version), "the Bot did not run Claude Code \(version): \(ran)")
    try BotsWindow.close(hako)
    try await BotsWindow.waitClosed(hako, "the window of the Bots closes")
}

/// The versions of the copies of Hako that run.
private func claudeCodesRunning() throws -> [String] {
    try run("/bin/ps", ["-axww", "-o", "command="]).split(separator: "\n").compactMap {
        $0.firstMatch(of: /\/claude-code\/([0-9.]+)\/claude/).map { String($0.1) }
    }
}

/// Gives the Hako that took the place of the first one.
private typealias Replace = (Hako) async throws -> Hako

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

private let launcherKeys = Pressed.controlOptionK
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
