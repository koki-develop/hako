import AppKit
import ApplicationServices
import Foundation
import HakoDriver
import Testing

/// A probe, not for merge.
@Suite(.serialized, .timeLimit(.minutes(15))) struct SecondWindowProbe {
    @Test func probe() async throws {
        try HakoApp.requireCI()
        let first = scenarios[0]
        let short = scenarios.filter { "BF".contains($0.0.first ?? " ") }
        for (name, scenario) in [first, first, first, first] + short {
            say("\n######## \(name)")
            do {
                try await withTestApps(TestApps.init) { apps in
                    try apps.make("HakoLogGone")
                    try await withHako(["--login"]) { hako in
                        hako.opensAnAppThatFails = true
                        try await Record.wait(
                            for: "hotkeys", in: hako, lines: "registered the global hotkeys")
                        try await TextEdit.typeInEmptyDocument("1")
                        try TextEdit.place(CGRect(x: 500, y: 300, width: 500, height: 390))
                        try await scenario(hako, apps)
                    }
                }
            } catch {
                say("PROBE FAILED: \(name): \(error)")
            }
        }
    }
}

private let onTextEdit = CGPoint(x: 520, y: 600)
private let onOther = CGPoint(x: 100, y: 600)

private typealias Scenario = @Sendable (Hako, TestApps) async throws -> Void

private let scenarios: [(String, Scenario)] = [
    (
        "A window in front: the launcher over it, Escape",
        { hako, _ in
            try await openOther(hako)
            try await Keyboard.type("a")
            try await look(hako, "typed a in other")
            try await launch(hako)
            try await Keyboard.press(.escape)
            try await look(hako, "escape")
            try await Keyboard.type("b")
            try await look(hako, "typed b: other=ab")
            try await launch(hako)
            try await Keyboard.press(.w, .maskCommand)
            try await Keyboard.press(.m, .maskCommand)
            try await look(hako, "cmd+W cmd+M in the launcher: nothing changes")
            try await Keyboard.press(.escape)
            try await Keyboard.press(.w, .maskCommand)
            try await look(hako, "escape, cmd+W: other gone, no Dock")
            try await Keyboard.type("2")
            try await look(hako, "typed 2: textedit=12")
        }
    ),
    (
        "B TextEdit in front of the window",
        { hako, _ in
            try await openOther(hako)
            try await Pointer.click(at: onTextEdit)
            try await look(hako, "clicked TextEdit: other stays behind")
            try await launch(hako)
            try await Keyboard.press(.escape)
            try await look(hako, "escape: same order")
            try await Keyboard.type("2")
            try await look(hako, "typed 2: textedit=12")
            try await launch(hako)
            try await Pointer.click(at: onOther)
            try await look(hako, "clicked other: launcher gone")
            try await Keyboard.type("a")
            try await look(hako, "typed a: other=a")
            try await Pointer.click(at: onTextEdit)
            try await launch(hako)
            try await Keyboard.press(.o, [.maskAlternate, .maskShift])
            try await look(hako, "other called up while the launcher shows")
            try await Keyboard.type("b")
            try await look(hako, "typed b: other=ab")
        }
    ),
    (
        "C opened while the launcher shows",
        { hako, _ in
            try await launch(hako)
            try await openOther(hako)
            try await Keyboard.type("a")
            try await look(hako, "typed a: other=a")
        }
    ),
    (
        "D the Dock",
        { hako, _ in
            try await openOther(hako)
            try await Pointer.click(at: onTextEdit)
            try await look(hako, "TextEdit in front")
            try await Pointer.click(at: Desktop.dockIcon("Hako"))
            try await pause(.seconds(1))
            try await look(hako, "Dock icon: other in front, no launcher")
            try await Keyboard.type("a")
            try await look(hako, "typed a: other=a")
            try await Keyboard.press(.m, .maskCommand)
            try await pause(.seconds(2))
            try await look(hako, "cmd+M: other put away, still Dock")
            try await Keyboard.type("2")
            try await look(hako, "typed 2 with other put away")
            try await launch(hako)
            try await Keyboard.press(.escape)
            try await look(hako, "escape with other put away")
            try await Pointer.click(at: Desktop.dockIcon("Hako"))
            try await pause(.seconds(2))
            try await look(hako, "Dock icon: other is back")
            try await Keyboard.type("b")
            try await look(hako, "typed b")
            try await Pointer.click(at: onTextEdit)
            try hako.openAgain()
            try await pause(.seconds(1))
            try await look(hako, "opened again: other in front")
        }
    ),
    (
        "E an app that is gone",
        { hako, apps in
            try await openOther(hako)
            try await launch(hako, "hakologgone")
            try apps.remove("HakoLogGone")
            try await Keyboard.press(.enter)
            try await wait(for: "the alert of macOS", in: hako) { try Desktop.closeAlerts() > 0 }
            try await look(hako, "gone app: launcher gone, other stays")
            try await Keyboard.type("a")
            try await look(hako, "typed a: other=a")
        }
    ),
    (
        "F an app that opens",
        { hako, _ in
            try await openOther(hako)
            try await launch(hako, "calculator")
            try await Keyboard.press(.enter)
            try await pause(.seconds(3))
            try await look(hako, "Calculator in front, not running before")
            try await Pointer.click(at: onOther)
            try await launch(hako, "calculator")
            try await Keyboard.press(.enter)
            try await pause(.seconds(2))
            try await look(hako, "Calculator in front, running before")
            _ = try? run("/usr/bin/killall", ["Calculator"])
        }
    ),
    (
        "G the menu bar icon",
        { hako, _ in
            guard let icon = menuBarIcon(hako) else { throw CheckFailure("no icon") }
            try await launch(hako)
            try await Pointer.click(at: icon)
            try await look(hako, "clicked Hako's own icon at \(icon)")
            picture("own-icon")
            try await Keyboard.press(.escape)
            try await look(hako, "escape closes the menu")
            try await Keyboard.type("2")
            try await look(hako, "typed 2")
            try await launch(hako)
            try await Keyboard.press(.escape)
            try await look(hako, "launcher shown and hidden after")
        }
    ),
    (
        "H full screen",
        { hako, _ in
            try await openOther(hako)
            try await Pointer.click(at: onTextEdit)
            try await TextEdit.setFullScreen(true, in: hako)
            try await launch(hako)
            try await Keyboard.press(.escape)
            try await Keyboard.type("2")
            try await look(hako, "escape, typed 2: textedit=12, still full")
            try await TextEdit.setFullScreen(false, in: hako)
        }
    ),
    (
        "I opened from the Finder, then a window",
        { hako, _ in
            try hako.openAgain()
            try await pause(.seconds(1))
            try await look(hako, "opened again")
            try await Keyboard.press(.escape)
            try await look(hako, "escape")
            try await openOther(hako)
            try await Keyboard.type("a")
            try await look(hako, "typed a: other=a")
            try await Keyboard.press(.w, .maskCommand)
            try await look(hako, "cmd+W")
            try await Keyboard.type("2")
            try await look(hako, "typed 2: textedit=12")
            try await launch(hako)
            picture("launcher")
            try await Keyboard.press(.escape)
        }
    ),
]

private func openOther(_ hako: Hako) async throws {
    try await Keyboard.press(.o, [.maskAlternate, .maskShift])
    try await pause(.seconds(2))
    try await look(hako, "other opened")
}

private func launch(_ hako: Hako, _ text: String = "abc") async throws {
    try await Keyboard.optionSpace()
    do {
        try await Launcher.waitShown(hako, "the launcher shows")
    } catch {
        try await look(hako, "NOT SHOWN")
        picture("not-shown")
        try await Keyboard.optionSpace()
        try await look(hako, "PRESSED AGAIN")
        throw error
    }
    try await Keyboard.type(text)
    try await look(hako, "launcher shown, typed \(text)")
}

private func windows(_ hako: Hako) -> String {
    let all =
        CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
        as? [[String: Any]] ?? []
    return all.compactMap { window in
        let owner = window[kCGWindowOwnerName as String] as? String ?? "?"
        let pid = window[kCGWindowOwnerPID as String] as? Int32
        let layer = window[kCGWindowLayer as String] as? Int ?? 0
        guard layer < 20 || pid == hako.pid else { return nil }
        guard let bounds = window[kCGWindowBounds as String] as? NSDictionary,
            let frame = CGRect(dictionaryRepresentation: bounds as CFDictionary)
        else { return nil }
        let what = pid == hako.pid ? "HAKO" : owner
        return "\(what)@\(layer)(\(Int(frame.width))x\(Int(frame.height)))"
    }.joined(separator: " > ")
}

private func look(_ hako: Hako, _ what: String) async throws {
    try await pause(.milliseconds(900))
    let kind = (try? run("/usr/bin/lsappinfo", ["info", "\(hako.pid)"])) ?? "?"
    let active = kind.contains("(in front)") ? "ACTIVE" : "-"
    let type = kind.contains("type=\"Foreground\"") ? "Dock" : "no Dock"
    let shown = Launcher.windows(of: hako).isEmpty ? "hidden" : "SHOWN"
    let input = Accessibility.view(of: hako)?.input ?? "-"
    say(
        "[\(what)] hako \(active) \(type) | launcher \(shown) '\(input)' other='\(other(hako))'"
            + " textedit='\(TextEdit.text() ?? "-")' | \(windows(hako))")
}

private func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success
        ? value : nil
}

private func find(_ role: String, _ element: AXUIElement, _ depth: Int = 0) -> AXUIElement? {
    if attribute(element, "AXRole") as? String == role { return element }
    if depth == 20 { return nil }
    for child in attribute(element, "AXChildren") as? [AXUIElement] ?? [] {
        if let found = find(role, child, depth + 1) { return found }
    }
    return nil
}

/// What the other window holds.
private func other(_ hako: Hako) -> String {
    let app = AXUIElementCreateApplication(hako.pid)
    for window in attribute(app, "AXWindows") as? [AXUIElement] ?? []
    where attribute(window, "AXTitle") as? String == "Other" {
        let away = attribute(window, "AXMinimized") as? Bool == true ? " (put away)" : ""
        return (find("AXTextArea", window).flatMap { attribute($0, "AXValue") as? String } ?? "?")
            + away
    }
    return "none"
}

private func menuBarIcon(_ hako: Hako) -> CGPoint? {
    let app = AXUIElementCreateApplication(hako.pid)
    guard let bar = attribute(app, "AXExtrasMenuBar"),
        let item = (attribute(bar as! AXUIElement, "AXChildren") as? [AXUIElement])?.first,
        let position = attribute(item, "AXPosition"), let size = attribute(item, "AXSize")
    else { return nil }
    var origin = CGPoint.zero
    var extent = CGSize.zero
    AXValueGetValue(position as! AXValue, .cgPoint, &origin)
    AXValueGetValue(size as! AXValue, .cgSize, &extent)
    return CGPoint(x: origin.x + extent.width / 2, y: origin.y + extent.height / 2)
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
