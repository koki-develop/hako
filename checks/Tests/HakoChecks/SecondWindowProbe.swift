import AppKit
import Foundation
import HakoDriver
import Testing

/// A probe, not for merge.
@Suite(.serialized, .timeLimit(.minutes(8))) struct SecondWindowProbe {
    @Test func probe() async throws {
        let words = (ProcessInfo.processInfo.environment["PROBE_MODE"] ?? "current,plain,before")
            .split(separator: ",").map(String.init)
        let modes = [(words[0], words[1], words[2])]
        for (mode, close, policy) in modes {
            probeEnvironment = [
                "HAKO_PROBE_MODE": mode, "HAKO_PROBE_CLOSE": close, "HAKO_PROBE_POLICY": policy,
            ]
            say("\n######## mode=\(mode) close=\(close) policy=\(policy)")
            do {
                try await scenario()
            } catch {
                say("PROBE FAILED: \(error)")
            }
        }
    }
}

private func windows(_ hako: Hako) -> String {
    let all =
        CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
        as? [[String: Any]] ?? []
    return all.compactMap { window in
        let owner = window[kCGWindowOwnerName as String] as? String ?? "?"
        let layer = window[kCGWindowLayer as String] as? Int ?? 0
        guard layer < 20, ["hako", "Hako", "TextEdit", "Finder", "Calculator"].contains(owner),
            let bounds = window[kCGWindowBounds as String] as? NSDictionary,
            let frame = CGRect(dictionaryRepresentation: bounds as CFDictionary)
        else { return nil }
        let what =
            owner.lowercased() == "hako" ? (frame.width >= 700 ? "LAUNCHER" : "OTHER") : owner
        return "\(what)@\(layer)\(frame.width >= 1000 ? "(full)" : "")"
    }.joined(separator: " > ")
}

private func document() -> String {
    textEdit().map { Accessibility.areaText(of: $0.processIdentifier) } ?? "not running"
}

private func textEdit() -> NSRunningApplication? {
    NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit").first
}

private func look(_ hako: Hako, _ what: String) async throws {
    try await pause(.milliseconds(900))
    let front = (try? Desktop.frontmostApp()) ?? "?"
    let kind =
        (try? run("/usr/bin/lsappinfo", ["info", "\(hako.pid)"])) ?? "?"
    let active = kind.contains("(in front)") ? "ACTIVE" : "-"
    let type = kind.contains("type=\"Foreground\"") ? "Dock" : "no Dock"
    let input = Accessibility.view(of: hako)?.input ?? "-"
    say(
        "[\(what)] front=\(front) | \(windows(hako)) | hako \(active) \(type) | launcher='\(input)'"
            + " other='\(Accessibility.otherText(in: hako))' textedit='\(document())'")
}

private func cursor() -> String {
    let selector = NSSelectorFromString("currentSystemCursor")
    guard
        let now = (NSCursor.self as AnyObject).perform(selector)?.takeUnretainedValue() as? NSCursor
    else { return "?" }
    return "system \(now.hotSpot) \(now.image.size), ibeam \(NSCursor.iBeam.hotSpot)"
        + " \(NSCursor.iBeam.image.size), arrow \(NSCursor.arrow.hotSpot)"
}

private func clickTextEdit() async throws {
    try await Pointer.click(at: CGPoint(x: 870, y: 710))
}

private func scenario() async throws {
    try HakoApp.requireCI()
    try? Desktop.closeFinderWindows()
    _ = try? run("/usr/bin/killall", ["TextEdit", "Calculator"])
    try Record.clear()
    let file = "/tmp/probe-\(UUID().uuidString).txt"
    FileManager.default.createFile(atPath: file, contents: Data())
    try run("/usr/bin/open", ["-a", "TextEdit", file])
    try await pause(.seconds(2))
    say(
        "placed TextEdit: "
            + (textEdit().map {
                Accessibility.place(
                    windowOf: $0.processIdentifier, CGRect(x: 100, y: 230, width: 820, height: 510))
            } ?? "not running"))
    try run("/usr/bin/open", ["-a", "TextEdit"])
    try await Pointer.park()
    let hako = try Hako.start(["--login"])
    defer {
        say((try? Record.text()) ?? "no record")
        hako.stop()
    }
    try await pause(.seconds(5))
    try await clickTextEdit()
    try await look(hako, "start")

    say("-- 1 only the launcher")
    try await Keyboard.optionSpace()
    try await look(hako, "1 shown")
    picture("shown")
    try await Keyboard.type("abc")
    try await look(hako, "1 typed abc")
    picture("typed")
    if let input = Accessibility.inputFrame(in: hako) {
        try await Pointer.move(to: CGPoint(x: input.midX + 5, y: input.midY))
        try await Pointer.move(to: CGPoint(x: input.midX, y: input.midY))
        try await pause(.milliseconds(500))
        say("cursor over the input: \(cursor())")
        try await Pointer.click(at: CGPoint(x: input.midX, y: input.midY))
        try await look(hako, "1 clicked in the input")
    }
    try await Pointer.park()
    try await Keyboard.press(.w, .maskCommand)
    try await look(hako, "1 cmd+W in the launcher")
    try await Keyboard.press(.escape)
    try await look(hako, "1 escape")
    try await Keyboard.type("T1")
    try await look(hako, "1 typed T1")

    say("-- 2 click on the app in front while the launcher shows")
    try await Keyboard.optionSpace()
    try await look(hako, "2 shown")
    try await clickTextEdit()
    try await look(hako, "2 clicked TextEdit")
    try await Keyboard.type("T2")
    try await look(hako, "2 typed T2")

    try await Keyboard.press(.escape)

    say("-- 2b right click and the menu bar")
    try await Keyboard.optionSpace()
    try await look(hako, "2b shown")
    try await Pointer.click(at: CGPoint(x: 700, y: 10))
    try await look(hako, "2b clicked the menu bar")
    try await Keyboard.press(.escape)
    say("cursor parked: \(cursor())")

    say("-- 2c cmd+Tab")
    try run("/usr/bin/open", ["-a", "Calculator"])
    try await pause(.seconds(2))
    try run("/usr/bin/open", ["-a", "TextEdit"])
    try await pause(.seconds(1))
    try await Keyboard.optionSpace()
    try await look(hako, "2c shown")
    try await Keyboard.commandTab()
    try await look(hako, "2c cmd+Tab")
    _ = try? run("/usr/bin/killall", ["Calculator"])
    try run("/usr/bin/open", ["-a", "TextEdit"])

    say("-- 2d over a full screen app")
    try await fullScreen(hako, "2d")

    say("-- 3 open the other window")
    try await Keyboard.press(.o, [.maskAlternate, .maskShift])
    try await pause(.seconds(1))
    try await look(hako, "3 other opened")
    try await Keyboard.type("O3")
    try await look(hako, "3 typed O3")
    try await Keyboard.optionSpace()
    try await look(hako, "3 launcher over the other")
    try await Keyboard.type("abc")
    try await look(hako, "3 typed abc")
    try await Keyboard.press(.escape)
    try await look(hako, "3 escape")
    try await Keyboard.type("O4")
    try await look(hako, "3 typed O4")

    say("-- 4 TextEdit in front of the other window")
    try await clickTextEdit()
    try await look(hako, "4 clicked TextEdit")
    try await Keyboard.optionSpace()
    try await look(hako, "4 shown")
    try await Keyboard.press(.escape)
    try await look(hako, "4 escape")
    try await Keyboard.type("T4")
    try await look(hako, "4 typed T4")

    say("-- 4b over a full screen app, with the other window open")
    try await fullScreen(hako, "4b")

    say("-- 5 open an app")
    try await Keyboard.optionSpace()
    try await pause(.seconds(1))
    try await Keyboard.type("calculator")
    try await look(hako, "5 typed calculator")
    try await Keyboard.press(.enter)
    try await pause(.seconds(3))
    try await look(hako, "5 enter, not running")
    try run("/usr/bin/open", ["-a", "TextEdit"])
    try await Keyboard.optionSpace()
    try await pause(.seconds(1))
    try await Keyboard.type("calculator")
    try await pause(.seconds(1))
    try await Keyboard.press(.enter)
    try await pause(.seconds(1))
    try await look(hako, "5 enter, running")
    _ = try? run("/usr/bin/killall", ["Calculator"])
    try run("/usr/bin/open", ["-a", "TextEdit"])
    try await look(hako, "5 TextEdit again")

    say("-- 6 close the other window")
    try await Keyboard.press(.o, [.maskAlternate, .maskShift])
    try await look(hako, "6 other in front")
    try await Keyboard.press(.w, .maskCommand)
    try await pause(.seconds(1))
    try await look(hako, "6 cmd+W")
    try await Keyboard.type("T6")
    try await look(hako, "6 typed T6")
    try await Keyboard.optionSpace()
    try await look(hako, "6 launcher shown")
    try await Keyboard.press(.escape)
    try await look(hako, "6 escape")
}

/// The screen, small, in the log.
private func picture(_ name: String) {
    _ = try? run("/usr/sbin/screencapture", ["-x", "-t", "png", "/tmp/shot.png"])
    _ = try? run(
        "/usr/bin/sips",
        ["-Z", "900", "-s", "format", "jpeg", "-s", "formatOptions", "55", "/tmp/shot.png"]
            + ["--out", "/tmp/shot.jpg"])
    let data = FileManager.default.contents(atPath: "/tmp/shot.jpg") ?? Data()
    say("PICTURE \(name) \(data.base64EncodedString())")
}

private func fullScreen(_ hako: Hako, _ step: String) async throws {
    guard let pid = textEdit()?.processIdentifier else { return }
    say("full screen: \(Accessibility.fullScreen(windowOf: pid, true))")
    try await pause(.seconds(3))
    try await look(hako, "\(step) full screen")
    try await Keyboard.optionSpace()
    try await pause(.seconds(1))
    try await look(hako, "\(step) shown")
    try await Keyboard.type("abc")
    try await look(hako, "\(step) typed abc")
    try await Keyboard.press(.escape)
    try await look(hako, "\(step) escape")
    try await Keyboard.type("F")
    try await look(hako, "\(step) typed F")
    say("full screen off: \(Accessibility.fullScreen(windowOf: pid, false))")
    try await pause(.seconds(3))
}
