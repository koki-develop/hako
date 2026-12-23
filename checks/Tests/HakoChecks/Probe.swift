// swift-format-ignore-file
import AppKit
import ApplicationServices
import CoreGraphics
import Foundation
import HakoDriver
import Testing

private func value(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success
        ? value : nil
}

/// The titles of every menu item that is open anywhere in Hako.
private func menus(_ element: AXUIElement, _ depth: Int = 0) -> [(String, AXUIElement)] {
    if depth > 12 { return [] }
    var found: [(String, AXUIElement)] = []
    for child in value(element, "AXChildren") as? [AXUIElement] ?? [] {
        let role = value(child, "AXRole") as? String ?? ""
        if role == "AXMenuBar" { continue }
        if role == "AXMenuItem" { found.append((value(child, "AXTitle") as? String ?? "?", child)) }
        found += menus(child, depth + 1)
    }
    return found
}

/// The menu bar of Hako: its titles, or the items of one of its menus.
private func bar(_ hako: Hako) -> [(String, AXUIElement)] {
    guard let bar = value(AXUIElementCreateApplication(hako.pid), "AXMenuBar") else { return [] }
    return (value(bar as! AXUIElement, "AXChildren") as? [AXUIElement] ?? []).map {
        (value($0, "AXTitle") as? String ?? "?", $0)
    }
}

private func frame(_ element: AXUIElement) -> CGRect {
    var position = CGPoint.zero
    var size = CGSize.zero
    if let value = value(element, "AXPosition") { AXValueGetValue(value as! AXValue, .cgPoint, &position) }
    if let value = value(element, "AXSize") { AXValueGetValue(value as! AXValue, .cgSize, &size) }
    return CGRect(origin: position, size: size)
}

private func look(_ hako: Hako, _ what: String) {
    let app = AXUIElementCreateApplication(hako.pid)
    let front = (try? Desktop.frontmostApp()) ?? "?"
    let input = Accessibility.view(of: hako)?.input ?? "unread"
    say(
        "PROBE \(what): launcher=\(Launcher.window(of: hako) != nil) input=[\(input)]"
            + " settings=\(SettingsWindow.windows(of: hako).count) settingsKeys=\(SettingsWindow.isInFront(hako))"
            + " hotkey=[\(SettingsWindow.hotkey(in: hako) ?? "none")]"
            + " front=\(front) textedit=[\(TextEdit.text() ?? "none")] menu=\(menus(app).map(\.0))")
}

private func click(_ point: CGPoint, right: Bool = false, control: Bool = false) async throws {
    try await Pointer.move(to: point)
    let types: [CGEventType] = right ? [.rightMouseDown, .rightMouseUp] : [.leftMouseDown, .leftMouseUp]
    for type in types {
        let event = CGEvent(
            mouseEventSource: nil, mouseType: type, mouseCursorPosition: point,
            mouseButton: right ? .right : .left)
        event?.flags = control ? .maskControl : []
        event?.post(tap: .cghidEventTap)
        try await pause(.milliseconds(150))
    }
    try await pause(.seconds(1))
}

private func spot(_ name: String, _ window: CGRect, _ hako: Hako) throws -> CGPoint {
    switch name {
    case "page": return CGPoint(x: window.midX + 150, y: window.maxY - 20)
    case "sidebar": return CGPoint(x: window.minX + 100, y: window.midY)
    case "title": return CGPoint(x: window.midX + 100, y: window.minY + 20)
    case "hotkey":
        let hotkey = try SettingsWindow.hotkeyFrame(in: hako)
        return CGPoint(x: hotkey.midX, y: hotkey.midY)
    default:
        let text = try SettingsWindow.textFrame("ログイン時に起動", in: hako)
        return CGPoint(x: window.maxX - 40, y: text.midY)
    }
}

extension Checks {
    @Suite struct Probe {
        /// What a right click opens in the settings, and what its reload does.
        @Test(arguments: ["page", "sidebar", "hotkey", "switch", "title"])
        func menu(_ name: String) async throws {
            try await withHako(["--login"] + japanese) { hako in
                try await WayIn.menuBar.open(hako)
                let window = try SettingsWindow.frame(of: hako)
                let point = try spot(name, window, hako)
                try await click(point, right: true)
                look(hako, "\(name) 1 right click")
                let items = menus(AXUIElementCreateApplication(hako.pid))
                guard let reload = items.first(where: { $0.0.contains("読み込") || $0.0.contains("Reload") }) else {
                    try await Keyboard.press(.escape)
                    return
                }
                AXUIElementPerformAction(reload.1, "AXPress" as CFString)
                try await pause(.seconds(2))
                look(hako, "\(name) 2 after reload")
            }
        }

        @Test func controlClick() async throws {
            try await withHako(["--login"] + japanese) { hako in
                try await WayIn.menuBar.open(hako)
                let window = try SettingsWindow.frame(of: hako)
                try await click(CGPoint(x: window.midX + 150, y: window.maxY - 20), control: true)
                look(hako, "control click")
                try await Keyboard.press(.escape)
            }
        }

        /// The launcher over the settings, and a press on the menu bar, where the
        /// menus are those of Hako.
        @Test(arguments: ["empty", "hide", "settings", "outside"])
        func overSettings(_ press: String) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try TextEdit.place(try await Desktop.usableArea())
                try await WayIn.menuBar.open(hako)
                let window = try SettingsWindow.frame(of: hako)
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "shown")
                try await pause(.seconds(1))
                look(hako, "over \(press) 0")
                switch press {
                case "empty": try await click(Desktop.emptyMenuBar())
                case "outside": try await click(CGPoint(x: 40, y: 400))
                case "settings": try await click(CGPoint(x: window.midX + 150, y: window.maxY - 10))
                default:
                    guard let menu = bar(hako).first(where: { $0.0 == "Hako" || $0.0 == "hako" }) else {
                        say("PROBE over hide: no menu, \(bar(hako).map(\.0))")
                        return
                    }
                    try await click(CGPoint(x: frame(menu.1).midX, y: frame(menu.1).midY))
                    look(hako, "over hide 1 menu open")
                    guard let item = menus(menu.1).first(where: { $0.0.contains("隠す") }) else { return }
                    try await click(CGPoint(x: frame(item.1).midX, y: frame(item.1).midY))
                }
                try await pause(.seconds(1))
                look(hako, "over \(press) 2 after")
                try await Keyboard.type("z")
                try await pause(.seconds(1))
                look(hako, "over \(press) 3 typed z")
                try await Keyboard.press(.escape)
                try await pause(.seconds(1))
                look(hako, "over \(press) 4 escape")
                try await Keyboard.type("y")
                try await pause(.seconds(1))
                look(hako, "over \(press) 5 typed y")
            }
        }

        /// The settings hidden with Command+H, and the launcher shown and left.
        @Test func hiddenSettings() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.menuBar.open(hako)
                try await Keyboard.press(.h, .maskCommand)
                try await pause(.seconds(1))
                look(hako, "hidden 1")
                try await Keyboard.optionSpace()
                try await pause(.seconds(1))
                look(hako, "hidden 2 launcher")
                try await Keyboard.press(.escape)
                try await pause(.seconds(1))
                try await Keyboard.type("y")
                try await pause(.seconds(1))
                look(hako, "hidden 3 escape, typed y")
            }
        }

        /// The settings closed while the launcher shows over them.
        @Test func closedUnder() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.menuBar.open(hako)
                try await Keyboard.optionSpace()
                try await pause(.seconds(1))
                try SettingsWindow.close(hako)
                try await pause(.seconds(1))
                look(hako, "closed under 1")
                try await Keyboard.type("z")
                try await pause(.seconds(1))
                look(hako, "closed under 2 typed z")
                try await Keyboard.press(.escape)
                try await pause(.seconds(1))
                try await Keyboard.type("y")
                try await pause(.seconds(1))
                look(hako, "closed under 3 escape, typed y")
            }
        }
    }
}
