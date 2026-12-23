import AppKit
import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let bold = #"{\rtf1\ansi {\b styled}}"#

extension Checks {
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
                try await copy("one")
                try await copy("two")
                try await TextEdit.typeInEmptyDocument("1")
                try await openHistory(hako, listing: ["two", "one"])
                try await Keyboard.press(.down)
                try await Keyboard.chord(.enter, .maskCommand)
                try await Launcher.waitHidden(hako, "Command+Enter hides the launcher")
                try check(onClipboard() == "one", "it is on the clipboard")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "nothing is pasted")

                try await openHistory(hako, listing: ["one", "two"])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "12two", in: hako, "the second is pasted")
                try await openHistory(hako, listing: ["two", "one"])
            }
        }

        @Test("an image is pasted")
        func image() async throws {
            try await withHistory { hako in
                try await copy { [NSPasteboardItem.of(.png, try png())] }
                try await openEmptyStyledDocument()
                try await openHistory(hako, count: 1)
                try await Keyboard.press(.enter)
                try await TextEdit.wait(
                    toHold: "\u{fffc}", in: hako, "the image is in the document")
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
                try await copy("text")
                try await TextEdit.typeInEmptyDocument("1")
                var expected = "1"
                for flags in [CGEventFlags(), .maskCommand] {
                    try await openHistory(hako, listing: ["text"])
                    try await Keyboard.chord(.enter, flags, repeats: 30)
                    try await Launcher.waitHidden(hako, "the launcher hides once it is let go")
                    if flags.isEmpty { expected += "text" }
                    try await pause(.seconds(1), while: "what else is typed")
                    try await TextEdit.wait(toHold: expected, in: hako, "it is pasted once")
                }
            }
        }

        @Test("it is pasted in the app before Hako when the user opened Hako")
        func opened() async throws {
            try await withHistory { hako in
                try await copy("text")
                try await TextEdit.typeInEmptyDocument("1")
                try hako.openAgain()
                try await Launcher.waitShown(hako, "opening Hako again shows the launcher")
                try await openHistory(hako, listing: ["text"])
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1text", in: hako, "TextEdit gets it")
            }
        }

        @Test("nothing is taken for a window of Hako")
        func settings() async throws {
            try await withHistory { hako in
                try await copy("one")
                try await copy("two")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await openHistory(hako, listing: ["two", "one"])
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await holds("the launcher stays", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).count == 1 && onClipboard() == "two"
                }
            }
        }

        @Test("what was copied right before stays in the history")
        func rightBefore() async throws {
            try await withHistory { hako in
                try await copy("one")
                try await TextEdit.typeInEmptyDocument("1")
                try await openHistory(hako, listing: ["one"])
                // A press comes a second after it was asked for.
                async let pressed: Void = Keyboard.press(.enter)
                try await pause(.milliseconds(850), while: "something is copied")
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString("late", forType: .string)
                try await pressed
                try await TextEdit.wait(toHold: "1one", in: hako, "the clip is pasted")
                try await openHistory(hako, listing: ["one", "late"])
            }
        }

        @Test(
            "a click on the steps leaves System Settings in front, and they close with the window")
        func steps() async throws {
            try await withHistory(allowed: false) { hako in
                try await askTwice(hako)
                try await SystemSettings.openControl()
                try await wait(
                    for: "the steps show", in: hako, seen: Evidence.onScreenWindows()
                ) { StepsWindow.window(of: hako) != nil }
                await attach(Evidence.collect(hako))
                let front = try Desktop.frontmostApp()
                guard let frame = StepsWindow.window(of: hako)?.frame else { return }
                for y in [frame.minY + 10, frame.midY] {
                    try await Pointer.click(at: CGPoint(x: frame.midX, y: y))
                    try await pause(.seconds(1), while: "who is in front")
                    let now = try Desktop.frontmostApp()
                    try check(now == front && now != "hako", "\(front) was in front, now \(now)")
                }
                try PermissionsWindow.close(hako)
                try await wait(for: "the steps close", in: hako) {
                    StepsWindow.window(of: hako) == nil
                }
            }
        }

        @Test("the history waits for the permission, and stops without it")
        func permission() async throws {
            try await withHistory(allowed: false) { hako in
                try await copy("text")
                try await TextEdit.typeInEmptyDocument("1")
                try await askTwice(hako)
                try check(PermissionsWindow.switches(of: hako) == [false], "it is not given")
                try await change(to: true, in: hako)
                try await wait(for: "the switch turns on", in: hako) {
                    PermissionsWindow.switches(of: hako) == [true]
                }
                try await PermissionsWindow.waitInFront(hako, "the permissions come forward")
                await attach(Evidence.collect(hako))
                try SystemSettings.quit()
                try TextEdit.activate()
                try await openHistory(hako, listing: ["text"])
                try check(
                    PermissionsWindow.windows(of: hako).isEmpty, "the permissions are closed")
                try await Keyboard.press(.enter)
                try await TextEdit.wait(toHold: "1text", in: hako, "it is pasted")

                try await change(to: false, in: hako)
                try await pause(.seconds(2), while: "macOS tells of it")
                try SystemSettings.quit()
                try TextEdit.activate()
                try await Keyboard.optionSpace()
                try await PermissionsWindow.waitInFront(hako, "the permissions show again")
                try check(Launcher.windows(of: hako).isEmpty, "the history does not show")
                try check(ControlPrompt.buttons().isEmpty, "macOS does not ask by itself")
            }
        }

        @Test("every change of the permission is noticed")
        func changes() async throws {
            try await withHistory(allowed: false) { hako in
                try await askTwice(hako)
                var wrong: [String] = []
                for on in [true, false, true] {
                    try await change(to: on, in: hako)
                    let seen = PermissionsWindow.switches(of: hako)
                    say("the switches of Hako: \(seen)")
                    if seen != [on] { wrong.append("\(on)") }
                }
                do {
                    try await SystemSettings.takeHakoOffTheList()
                } catch {
                    say("DID NOT TAKE IT OFF: \(error)")
                }
                try await pause(.seconds(2), while: "macOS keeps it")
                try say("rows: \(Permission.rows())")
                try picture("off the list")
                if try Permission.isGiven() {
                    say("THE REMOVAL DID NOT TAKE")
                    try Permission.forget()
                }
                try await pause(.seconds(2), while: "Hako looks")
                if PermissionsWindow.switches(of: hako) != [false] { wrong.append("off the list") }
                try SystemSettings.quit()
                try await TextEdit.typeInEmptyDocument("1")
                try await Keyboard.optionSpace()
                try await PermissionsWindow.waitInFront(hako, "the permissions show")
                if try await !pressAndDeny(hako) { wrong.append("macOS does not ask again") }
                try check(wrong.isEmpty, "not noticed: \(wrong)")
            }
        }
    }
}

/// Turns the switch in System Settings, and looks whether macOS keeps that. Where
/// it does not, it is written in its record.
private func change(to on: Bool, in hako: Hako) async throws {
    try await SystemSettings.letHakoControl(on)
    try await pause(.seconds(2), while: "macOS keeps it")
    try say("pressed for \(on), rows: \(Permission.rows())")
    if try Permission.isGiven() != on {
        say("THE PRESS DID NOT TAKE\n\(Evidence.onScreenWindows())")
        try picture("the press for \(on)")
        if on { try Permission.give() } else { try Permission.turnOff() }
        try say("wrote it, rows: \(Permission.rows())")
    }
    try await pause(.seconds(2), while: "Hako looks")
}

/// Prints the screen, as nothing but the log can be had from here.
private func picture(_ name: String) throws {
    let folder = FileManager.default.temporaryDirectory
    let whole = folder.appending(path: "\(UUID().uuidString).png")
    let small = folder.appending(path: "\(UUID().uuidString).jpg")
    try Screen.shootAll(to: whole)
    try run(
        "/usr/bin/sips",
        [
            "-Z", "1200", "-s", "format", "jpeg", "-s", "formatOptions", "50", whole.path, "--out",
            small.path,
        ])
    say("=== picture \(name)")
    say(try Data(contentsOf: small).base64EncodedString(options: .lineLength76Characters))
    say("=== end")
}

/// Opens the permissions, where macOS asks for nothing by itself, and presses the
/// switch twice.
private func askTwice(_ hako: Hako) async throws {
    try Permission.letSettingsChangeIt()
    try await Keyboard.optionSpace()
    try await PermissionsWindow.waitInFront(hako, "the permissions show")
    try await pause(.seconds(2), while: "Hako looks at the permission")
    try check(ControlPrompt.buttons().isEmpty, "macOS asks before the switch is pressed")
    var asked = 0
    for _ in 1...2 {
        if try await pressAndDeny(hako) { asked += 1 }
    }
    // Hako is on the list only once macOS has asked.
    if asked == 0 { try Permission.turnOff() }
}

/// Presses the switch, and tells macOS no if it asks. Says whether it did.
@discardableResult
private func pressAndDeny(_ hako: Hako) async throws -> Bool {
    try PermissionsWindow.pressSwitch(of: hako)
    for _ in 1...16 {
        try await pause(.milliseconds(500), while: "macOS asks")
        guard ControlPrompt.buttons().contains("Deny") else { continue }
        say("macOS asks")
        await attach(Evidence.collect(hako))
        try ControlPrompt.deny()
        try await wait(for: "macOS stops asking", in: hako) { ControlPrompt.buttons().isEmpty }
        return true
    }
    say("MACOS DID NOT ASK: \(ControlPrompt.buttons())")
    return false
}

/// Starts Hako in the background, following the clipboard.
private func withHistory(
    allowed: Bool = true, _ body: (Hako) async throws -> Void
) async throws {
    if allowed { try Permission.give() } else { try Permission.forget() }
    defer { try? Permission.forget() }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        try await Record.wait(for: "the history is open", in: hako, lines: "the history is open")
        try await body(hako)
        let record = try Record.text() ?? ""
        for word in ["styled", "secret", "見積", "one.txt"] {
            try check(!record.contains(word), "the record has what was copied: \(word)")
        }
    }
}

private func openHistory(_ hako: Hako, listing names: [String]) async throws {
    try await openHistory(hako) { $0.names == names }
}

private func openHistory(_ hako: Hako, count: Int) async throws {
    try await openHistory(hako) { $0.names.count == count }
}

private func openHistory(_ hako: Hako, _ lists: (LauncherView) -> Bool) async throws {
    try await Keyboard.optionSpace()
    try await wait(
        for: "the history shows", in: hako,
        seen: "\(Accessibility.view(of: hako) as Any), \(Launcher.windows(of: hako).count) windows"
    ) {
        Launcher.windows(of: hako).count == 1 && Accessibility.view(of: hako).map(lists) == true
    }
}

/// Puts it on the clipboard as an app does, and waits until Hako has read it.
private func copy(_ objects: () throws -> [any NSPasteboardWriting]) async throws {
    NSPasteboard.general.clearContents()
    try check(NSPasteboard.general.writeObjects(try objects()), "nothing was copied")
    try await pause(.seconds(1.5), while: "Hako reads what was copied")
}

private func copy(_ text: String) async throws {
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

private func openEmptyStyledDocument() async throws {
    try TextEdit.quit()
    try await TextEdit.openDocument(rtf: #"{\rtf1\ansi }"#, holding: "")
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
