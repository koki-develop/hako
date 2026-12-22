// swift-format-ignore-file
import AppKit
import ApplicationServices
import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let shots = URL(filePath: ProcessInfo.processInfo.environment["PROBE_SHOTS"] ?? "/tmp")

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

private func look(_ hako: Hako, _ what: String) {
    let system = AXUIElementCreateApplication(hako.pid)
    var focused = "nothing"
    if let element = value(system, "AXFocusedUIElement") {
        let element = element as! AXUIElement
        focused = "\(value(element, "AXRole") as? String ?? "?")"
    }
    say(
        "PROBE \(what): shown=\(Launcher.window(of: hako) != nil) focused=\(focused)"
            + " view=\(Accessibility.view(of: hako).map { "input=\($0.input) drawn=\($0.drawn) first=\($0.first) selected=\($0.selected) expanded=\($0.expanded)" } ?? "none")"
            + " menu=\(menus(system).map(\.0))")
    try? Screen.shootAll(
        to: shots.appending(path: "\(what.replacingOccurrences(of: " ", with: "-")).png"))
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

extension Checks {
    @Suite struct Probe {
        @Test func tab() async throws {
            try await withHako(japanese) { hako in
                for (name, flags) in [("tab", CGEventFlags()), ("shift tab", .maskShift)] {
                    _ = try await showAgain(hako)
                    try await Keyboard.type("s")
                    try await pause(.seconds(1))
                    look(hako, "\(name) 0 typed s")
                    try await Keyboard.press(.tab, flags)
                    try await pause(.seconds(1))
                    look(hako, "\(name) 1 after tab")
                    try await Keyboard.type("a")
                    try await pause(.seconds(1))
                    look(hako, "\(name) 2 typed a")
                    try await Keyboard.press(.down)
                    try await pause(.seconds(1))
                    look(hako, "\(name) 3 down")
                    try await Keyboard.press(.escape)
                    try await pause(.seconds(2))
                    look(hako, "\(name) 4 escape")
                    if Launcher.window(of: hako) == nil {
                        try await Keyboard.optionSpace()
                        try await pause(.seconds(2))
                    }
                }
            }
        }

        @Test func menu() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("s")
                try await pause(.seconds(1))
                look(hako, "menu 0 typed s")
                let first = Accessibility.view(of: hako)?.first ?? ""
                let row = try point(Accessibility.middle(ofRow: first, in: hako), "row")
                try await rightClick(row)
                look(hako, "menu 1 right click on a row")
                let items = menus(AXUIElementCreateApplication(hako.pid))
                if let reload = items.first(where: {
                    $0.0.contains("読み込") || $0.0.contains("Reload")
                }) {
                    AXUIElementPerformAction(reload.1, "AXPress" as CFString)
                    try await pause(.milliseconds(300))
                    look(hako, "menu 2 just after reload")
                    try await pause(.seconds(3))
                    look(hako, "menu 3 later after reload")
                    try await Keyboard.type("a")
                    try await pause(.seconds(1))
                    look(hako, "menu 4 typed a")
                    try await Keyboard.press(.escape)
                    try await pause(.seconds(2))
                    look(hako, "menu 5 escape")
                    try await Keyboard.optionSpace()
                    try await pause(.seconds(2))
                    look(hako, "menu 6 shown again")
                } else {
                    try await Keyboard.press(.escape)
                    try await pause(.seconds(1))
                    look(hako, "menu 2 escape without reload")
                }
            }
        }

        @Test func inputMenu() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("s")
                try await pause(.seconds(1))
                let input = try point(
                    Accessibility.inputFrame(in: hako).map { CGPoint(x: $0.midX, y: $0.midY) },
                    "input")
                try await rightClick(input)
                look(hako, "input menu 1 right click on the input")
                try await Keyboard.press(.escape)
                try await pause(.seconds(1))
                look(hako, "input menu 2 escape")
            }
        }
    }
}
