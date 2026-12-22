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

private func text(_ element: AXUIElement, _ depth: Int = 0) -> AXUIElement? {
    if depth > 20 { return nil }
    let role = value(element, "AXRole") as? String ?? ""
    if role == "AXTextField" || role == "AXComboBox" { return element }
    for child in value(element, "AXChildren") as? [AXUIElement] ?? [] {
        if let found = text(child, depth + 1) { return found }
    }
    return nil
}

private func look(_ hako: Hako, _ what: String) {
    let app = AXUIElementCreateApplication(hako.pid)
    let focused = value(app, "AXFocusedUIElement").map { value($0 as! AXUIElement, "AXRole") as? String ?? "?" } ?? "nothing"
    let typed = text(app).flatMap { value($0, "AXValue") as? String } ?? "unread"
    let windows = (CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]] ?? [])
        .filter { ($0["kCGWindowOwnerPID"] as? Int32) == hako.pid }
        .map { "layer \($0["kCGWindowLayer"] ?? "?") \(($0["kCGWindowBounds"] as? [String: Any]).map { "\($0["Width"] ?? 0)x\($0["Height"] ?? 0)" } ?? "")" }
    say("PROBE \(what): shown=\(Launcher.window(of: hako) != nil) focused=\(focused) input=[\(typed)] windows=\(windows) menu=\(menus(app).map(\.0))")
}

private func rightClick(_ point: CGPoint) async throws {
    try await Pointer.move(to: point)
    for type in [CGEventType.rightMouseDown, .rightMouseUp] {
        let event = CGEvent(
            mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .right)
        event?.flags = []
        event?.post(tap: .cghidEventTap)
        try await pause(.milliseconds(150))
    }
    try await pause(.seconds(1))
}

private func place(_ hako: Hako, down: CGFloat) throws -> CGPoint {
    guard let frame = Launcher.window(of: hako)?.frame else { throw CheckFailure("no launcher") }
    return CGPoint(x: frame.midX, y: frame.minY + down)
}

extension Checks {
    @Suite struct Probe {
        @Test func tab() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("s")
                try await pause(.seconds(1))
                look(hako, "tab 0 typed s")
                try await Keyboard.press(.tab)
                try await pause(.seconds(1))
                look(hako, "tab 1 after tab")
                try await Keyboard.type("a")
                try await pause(.seconds(1))
                look(hako, "tab 2 typed a")
                try await Keyboard.press(.escape)
                try await pause(.seconds(2))
                look(hako, "tab 3 escape")
            }
        }

        @Test(arguments: [("row", 87.0), ("input", 30.0)])
        func menu(_ name: String, _ down: Double) async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("s")
                try await pause(.seconds(1))
                look(hako, "\(name) 0 typed s")
                try await rightClick(try place(hako, down: down))
                look(hako, "\(name) 1 right click")
                let items = menus(AXUIElementCreateApplication(hako.pid))
                guard let reload = items.first(where: { $0.0.contains("読み込") || $0.0.contains("Reload") }) else {
                    try await Keyboard.press(.escape)
                    try await pause(.seconds(1))
                    look(hako, "\(name) 2 escape, no reload in the menu")
                    return
                }
                AXUIElementPerformAction(reload.1, "AXPress" as CFString)
                try await pause(.milliseconds(300))
                look(hako, "\(name) 2 just after reload")
                try await pause(.seconds(3))
                look(hako, "\(name) 3 later after reload")
                try await Keyboard.type("a")
                try await pause(.seconds(1))
                look(hako, "\(name) 4 typed a")
                try await Keyboard.press(.escape)
                try await pause(.seconds(2))
                look(hako, "\(name) 5 escape")
            }
        }
    }
}
