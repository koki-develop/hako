import AppKit
import ApplicationServices
import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let held: CGEventFlags = [.maskControl, .maskAlternate]
private let pressedLine = "the hotkey to move a window was pressed"

/// Presses a hotkey and says how long the window took to stop moving.
private func timed(_ key: Key, _ what: String) async throws {
    let before = try? TextEdit.frame()
    let start = ContinuousClock.now
    try await Keyboard.press(key, held)
    let pressed = ContinuousClock.now
    var last = before
    var changed: ContinuousClock.Instant?
    while ContinuousClock.now - pressed < .seconds(1.5) {
        let now = try? TextEdit.frame()
        if now != last {
            changed = .now
            last = now
        }
        usleep(2_000)
    }
    say(
        "TRIAL \(what): \(before ?? .null) -> \(last ?? .null), \(changed.map { "\($0 - start)" } ?? "no change") from before the 150 ms pause"
    )
}

private func menu(_ names: [String]) throws -> String {
    // The items of the submenu that moves and resizes, by the place they have.
    try osascript(
        """
        tell application "System Events" to tell process "TextEdit"
            set found to ""
            repeat with m in menu bar items of menu bar 1
                try
                    repeat with i in menu items of menu 1 of m
                        set n to name of i
                        if n is in {\(names.map { "\"\($0)\"" }.joined(separator: ", "))} then
                            click i
                            return "clicked " & n
                        end if
                        try
                            repeat with j in menu items of menu 1 of i
                                set k to name of j
                                if k is in {\(names.map { "\"\($0)\"" }.joined(separator: ", "))} then
                                    click j
                                    return "clicked " & k
                                end if
                            end repeat
                        end try
                    end repeat
                end try
            end repeat
            return "not found"
        end tell
        """)
}

private func names() throws -> String {
    try osascript(
        """
        tell application "System Events" to tell process "TextEdit"
            set found to ""
            repeat with m in menu bar items of menu bar 1
                if name of m is in {"Window", "ウインドウ", "ウィンドウ"} then
                    repeat with i in menu items of menu 1 of m
                        set found to found & (name of i as text) & " | "
                        try
                            repeat with j in menu items of menu 1 of i
                                set found to found & ">" & (name of j as text) & " | "
                            end repeat
                        end try
                    end repeat
                end if
            end repeat
            return found
        end tell
        """)
}

private let fill = ["Fill", "フィル", "画面いっぱい", "塗りつぶし"]
private let back = ["Return to Previous Size", "前のサイズに戻す", "以前のサイズに戻す"]

private func defaults(_ arguments: String...) {
    do { try run("/usr/bin/defaults", arguments) } catch { say("TRIAL defaults: \(error)") }
}

private func area() async -> CGRect { (try? Desktop.usableArea()) ?? .null }

private func shoot(_ name: String, window: CGWindowID? = nil) async {
    let file = FileManager.default.temporaryDirectory.appending(path: "\(name).png")
    let small = file.deletingPathExtension().appendingPathExtension("jpg")
    do {
        if let window {
            try Screen.shoot(window: window, to: file)
        } else {
            try Screen.shootAll(to: file)
        }
        try run(
            "/usr/bin/sips",
            ["-s", "format", "jpeg", "-s", "formatOptions", "80", file.path, "--out", small.path])
        let text = Array(try Data(contentsOf: small).base64EncodedString())
        for (part, start) in stride(from: 0, to: text.count, by: 8000).enumerated() {
            say("SHOT \(name) \(part) \(String(text[start..<min(start + 8000, text.count)]))")
        }
    } catch { say("TRIAL no picture: \(error)") }
}

private struct Hand {
    let window: AXUIElement

    init() throws {
        guard
            let app = NSRunningApplication.runningApplications(
                withBundleIdentifier: "com.apple.TextEdit"
            ).first
        else {
            throw CheckFailure("no TextEdit")
        }
        var value: CFTypeRef?
        AXUIElementCopyAttributeValue(
            AXUIElementCreateApplication(app.processIdentifier), "AXFocusedWindow" as CFString,
            &value)
        guard let value else { throw CheckFailure("no window") }
        window = value as! AXUIElement
    }

    func at(_ x: Double, _ y: Double) -> String {
        var point = CGPoint(x: x, y: y)
        let status = AXUIElementSetAttributeValue(
            window, "AXPosition" as CFString, AXValueCreate(.cgPoint, &point)!)
        return "corner \(x) \(y) (\(status.rawValue)) -> \((try? TextEdit.frame()) ?? .null)"
    }

    func size(_ width: Double, _ height: Double) -> String {
        var size = CGSize(width: width, height: height)
        let status = AXUIElementSetAttributeValue(
            window, "AXSize" as CFString, AXValueCreate(.cgSize, &size)!)
        return "size \(width) \(height) (\(status.rawValue)) -> \((try? TextEdit.frame()) ?? .null)"
    }
}

extension Checks {
    @Suite struct Trial {
        private func over(_ body: (Hako) async throws -> Void) async throws {
            try Permission.give()
            defer { try? Permission.forget() }
            try await withHako(japanese + ["--login"], start: .opened) { hako in
                try await Record.wait(
                    for: "it listens", in: hako, lines: "registered the global hotkeys")
                try await TextEdit.typeInEmptyDocument("1")
                try await body(hako)
            }
        }

        @Test func page() async throws {
            for look in [MacLook(.light, .white), MacLook(.dark, .black)] {
                try await withHako(japanese + ["--login"], look: look) { hako in
                    try await Record.wait(
                        for: "it listens", in: hako, lines: "registered the global hotkeys")
                    try await WayIn.menuBar.open(hako)
                    try await SettingsWindow.show(.windows, in: hako)
                    try await pause(.seconds(1))
                    await shoot(
                        "page-\("\(look)".contains("dark") ? "dark" : "light")",
                        window: SettingsWindow.windows(of: hako).first?.id)
                    await shoot("page-screen-\("\(look)".contains("dark") ? "dark" : "light")")
                }
            }
        }

        @Test func timesAndRepeats() async throws {
            try await over { hako in
                for (key, name) in [
                    (Key.left, "left"), (.right, "right"), (.down, "down"), (.up, "up"),
                    (.enter, "max"),
                ] {
                    try await timed(key, name)
                }
                let count = try Record.count(pressedLine)
                try await Keyboard.chord(.left, held, repeats: 20)
                try await pause(.seconds(1))
                say(
                    "TRIAL held for 20 repeats: told \(try Record.count(pressedLine) - count) times"
                )
                // From the search of the launcher, as choosing one there will leave it.
                try await showLauncher(hako)
                try await timed(.right, "right over the launcher")
            }
        }

        @Test func steps() async throws {
            try await over { hako in
                let hand = try Hand()
                func from(
                    _ x: Double, _ y: Double, _ width: Double, _ height: Double, _ what: String,
                    _ steps: [() -> String]
                ) async throws {
                    try TextEdit.place(CGRect(x: 100, y: 100, width: 400, height: 300))
                    try TextEdit.place(CGRect(x: x, y: y, width: width, height: height))
                    try await pause(.milliseconds(500))
                    say("TRIAL steps \(what), from \(try TextEdit.frame())")
                    for step in steps { say("TRIAL   \(step())") }
                    try await pause(.milliseconds(500))
                    say("TRIAL   later \(try TextEdit.frame())")
                }
                let (tall, low) = ([512.0, 31, 512, 676], [0.0, 369, 1024, 338])
                try await from(
                    tall[0], tall[1], tall[2], tall[3], "corner, size, size",
                    [
                        { hand.at(0, 369) }, { hand.size(1024, 338) }, { hand.size(1024, 338) },
                    ])
                try await from(
                    tall[0], tall[1], tall[2], tall[3], "size, corner, size",
                    [
                        { hand.size(1024, 338) }, { hand.at(0, 369) }, { hand.size(1024, 338) },
                    ])
                for height in [338.0, 339] {
                    try await Keyboard.press(.left, held)
                    try await pause(.seconds(1))
                    try await Keyboard.press(.right, held)
                    try await pause(.seconds(1))
                    say("TRIAL steps corner, size after Hako, from \(try TextEdit.frame())")
                    say("TRIAL   \(hand.at(0, 369))")
                    say("TRIAL   \(hand.size(1024, height))")
                    say("TRIAL   \(hand.size(1024, height))")
                }
                try await from(
                    tall[0], tall[1], tall[2], tall[3], "corner, height only",
                    [
                        { hand.at(512, 369) }, { hand.size(512, 338) }, { hand.size(512, 200) },
                    ])
                try await from(
                    low[0], low[1], low[2], low[3], "low to tall, size, corner, size",
                    [
                        { hand.size(512, 676) }, { hand.at(0, 31) }, { hand.size(512, 676) },
                    ])
                try await from(
                    200, 500, 600, 400, "out of the bottom, size, corner, size",
                    [
                        { hand.size(1024, 338) }, { hand.at(0, 31) }, { hand.size(1024, 338) },
                    ])
                try await from(
                    700, 100, 600, 400, "out of the right, size, corner, size",
                    [
                        { hand.size(512, 676) }, { hand.at(0, 31) }, { hand.size(512, 676) },
                    ])
            }
        }

        @Test func leastWindow() async throws {
            try await over { hako in
                let app = try OneWindowApp(least: CGSize(width: 614, height: 300))
                defer { app.quit() }
                try await app.waitInFront()
                for _ in 0..<3 {
                    try await Keyboard.press(.right, held)
                    try await pause(.milliseconds(300))
                    say("TRIAL least \(try app.frame()), usable \(await area())")
                }
                try await pause(.seconds(1))
                say("TRIAL least later \(try app.frame()), usable \(await area())")
            }
        }

        @Test func previousSize() async throws {
            try await over { hako in
                say("TRIAL menus: \(try names())")
                try TextEdit.place(CGRect(x: 200, y: 150, width: 700, height: 500))
                try await pause(.seconds(1))
                say("TRIAL before: \(try TextEdit.frame())")
                try await timed(.left, "left")
                say("TRIAL back: \(try menu(back))")
                try await pause(.seconds(2))
                say("TRIAL after macOS put it back: \(try TextEdit.frame())")
                say("TRIAL fill: \(try menu(fill))")
                try await pause(.seconds(2))
                say(
                    "TRIAL after the fill of macOS: \(try TextEdit.frame()), usable \(await area())"
                )
            }
        }

        @Test func dock() async throws {
            try await over { hako in
                defer {
                    _ = try? osascript(
                        "tell application \"System Events\" to set autohide of dock preferences to false"
                    )
                }
                say("TRIAL usable with the Dock: \(await area())")
                try await timed(.enter, "max with the Dock")
                try osascript(
                    "tell application \"System Events\" to set autohide of dock preferences to true"
                )
                try await timed(.left, "left at once after the Dock hides")
                try await pause(.seconds(2))
                try await timed(.enter, "max 2 s later")
                try osascript(
                    "tell application \"System Events\" to set autohide of dock preferences to false"
                )
                try await timed(.left, "left at once after the Dock shows")
                try await pause(.seconds(2))
                try await timed(.enter, "max 2 s later")
                say("TRIAL usable at the end: \(await area())")
            }
        }

        /// A process that has the same keys.
        private func other() throws -> (Process, URL) {
            let folder = FileManager.default.temporaryDirectory.appending(
                path: "other-\(UUID().uuidString)")
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let source = folder.appending(path: "other.swift")
            let heard = folder.appending(path: "heard")
            try """
            import AppKit
            import Carbon
            let app = NSApplication.shared
            app.setActivationPolicy(.accessory)
            var type = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
            InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in
                let file = CommandLine.arguments[1]
                let old = (try? String(contentsOfFile: file, encoding: .utf8)) ?? ""
                try? (old + "pressed\\n").write(toFile: file, atomically: true, encoding: .utf8)
                return noErr
            }, 1, &type, nil, nil)
            var hotkey: EventHotKeyRef?
            let status = RegisterEventHotKey(123, UInt32(controlKey | optionKey), EventHotKeyID(signature: 1, id: 1), GetApplicationEventTarget(), 0, &hotkey)
            try? "status \\(status)\\n".write(toFile: CommandLine.arguments[1], atomically: true, encoding: .utf8)
            app.run()
            """.write(to: source, atomically: true, encoding: .utf8)
            let binary = folder.appending(path: "other")
            try run("/usr/bin/xcrun", ["swiftc", source.path, "-o", binary.path])
            let process = Process()
            process.executableURL = binary
            process.arguments = [heard.path]
            try process.run()
            return (process, heard)
        }

        @Test func sameKeys() async throws {
            let (first, heardFirst) = try other()
            defer { first.terminate() }
            try await pause(.seconds(1))
            try await TextEdit.typeInEmptyDocument("1")
            try await Keyboard.press(.left, held)
            try await pause(.seconds(1))
            say(
                "TRIAL without Hako the other heard: \((try? String(contentsOf: heardFirst, encoding: .utf8)) ?? "nothing")"
            )
            try await over { hako in
                try TextEdit.place(CGRect(x: 300, y: 150, width: 700, height: 500))
                try await timed(.left, "left, another app had the keys first")
                say(
                    "TRIAL the other heard: \((try? String(contentsOf: heardFirst, encoding: .utf8)) ?? "nothing")"
                )
                say("TRIAL Hako was told \(try Record.count(pressedLine)) times")
                first.terminate()
                let (second, heardSecond) = try other()
                defer { second.terminate() }
                try await pause(.seconds(1))
                try TextEdit.place(CGRect(x: 300, y: 150, width: 700, height: 500))
                try await timed(.left, "left, another app took the keys after")
                say(
                    "TRIAL the other heard: \((try? String(contentsOf: heardSecond, encoding: .utf8)) ?? "nothing")"
                )
                say("TRIAL Hako was told \(try Record.count(pressedLine)) times in all")
            }
        }

        @Test func stageManager() async throws {
            try await over { hako in
                let set = { (on: Bool, hides: Bool) in
                    defaults(
                        "write", "com.apple.WindowManager", "GloballyEnabled", "-bool",
                        on ? "true" : "false")
                    defaults(
                        "write", "com.apple.WindowManager", "AutoHide", "-bool",
                        hides ? "true" : "false")
                }
                defer {
                    defaults("delete", "com.apple.WindowManager", "GloballyEnabled")
                    defaults("delete", "com.apple.WindowManager", "AutoHide")
                }
                defaults("read", "com.apple.WindowManager")
                for (hides, others) in [(false, false), (false, true), (true, true)] {
                    if others {
                        try Desktop.activateFinder()
                        try osascript("tell application \"Finder\" to make new Finder window")
                        try TextEdit.activate()
                    }
                    set(true, hides)
                    try await pause(.seconds(3))
                    try TextEdit.activate()
                    try await pause(.seconds(2))
                    say(
                        "TRIAL stage, hides the list: \(hides), another app: \(others), usable \(await area())"
                    )
                    say("TRIAL fill: \(try menu(fill))")
                    try await pause(.seconds(2))
                    say("TRIAL stage fill of macOS: \(try TextEdit.frame())")
                    try await timed(.left, "stage left")
                    try await timed(.enter, "stage max")
                    say("TRIAL windows: \(Evidence.onScreenWindows())")
                    await shoot("stage-\(hides)-\(others)")
                    try TextEdit.place(CGRect(x: 300, y: 150, width: 500, height: 400))
                    try await pause(.seconds(2))
                    say("TRIAL windows with a small one: \(Evidence.onScreenWindows())")
                    await shoot("stage-small-\(hides)-\(others)")
                }
                set(false, false)
                try await pause(.seconds(2))
                try await timed(.enter, "max after stage")
            }
        }
    }
}
