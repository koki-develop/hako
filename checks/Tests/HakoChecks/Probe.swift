import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// Not for merge: what happens around the first Option+Tab after Hako starts.
extension Checks {
    @Suite struct Probe {
        /// The launcher stays out of sight long after its page is ready, and the list
        /// is closed with Escape meanwhile.
        @Test("a key typed after the list closed while the launcher is out of sight")
        func unseen() async throws {
            try hold("hold-launcher", "25000")
            defer { letGo("hold-launcher") }
            try await withProbed { hako in
                try await Record.wait(
                    for: "the launcher is out of sight", in: hako,
                    lines: "the launcher is out of sight, held")
                let app = try WindowsApp([.red, .green, .blue])
                defer { app.quit() }
                for colour in [WindowsApp.Colour.red, .green, .blue] {
                    try await app.activate(colour)
                }
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Switcher.wait(
                        for: [.blue, .green, .red], chosen: .green, in: hako,
                        "the windows are listed")
                    try await Keyboard.press(.escape, .maskAlternate)
                    try await Switcher.waitHidden(hako, "Escape hides the list")
                }
                try await app.type("1", into: .blue, in: hako)
            }
        }

        @Test("the first Option+Tab chooses the window before")
        func first() async throws {
            try await firstPress()
        }

        /// The window server is stopped for a while right after Tab goes down, and Tab is
        /// let go meanwhile: nothing of that is passed on until it runs again.
        @Test(
            "the first Option+Tab chooses the window before, when the window server stalls at once")
        func firstStalledEarly() async throws {
            try await firstPress(stalledAfter: 3000)
        }

        @Test(
            "the first Option+Tab chooses the window before, when the window server stalls a little later"
        )
        func firstStalledLate() async throws {
            try await firstPress(stalledAfter: 20000)
        }

        @Test("the first Option+Tab chooses the window before, on a busy Mac")
        func firstBusy() async throws {
            let burners = try (0..<ProcessInfo.processInfo.activeProcessorCount * 2).map { _ in
                let burner = Process()
                burner.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
                burner.standardOutput = FileHandle(forWritingAtPath: "/dev/null")
                try burner.run()
                return burner
            }
            defer { for burner in burners { burner.terminate() } }
            try await firstPress()
        }

        @Test("the first Option+Tab chooses the window before, with a tap that is slow to open")
        func firstSlowTap() async throws {
            try hold("slow-tap", "700")
            defer { letGo("slow-tap") }
            try await firstPress()
        }
    }
}

/// Stops the window server for a while when asked, and lets it run again by itself.
private final class Staller {
    private let process = Process()
    private let asks = Pipe()
    private let answers = Pipe()

    init(seconds: Double) throws {
        let server = try run("/usr/bin/pgrep", ["-x", "WindowServer"])
            .trimmingCharacters(in: .whitespacesAndNewlines)
        process.executableURL = URL(fileURLWithPath: "/usr/bin/sudo")
        process.arguments = [
            "/bin/sh", "-c",
            "read go; kill -STOP \(server); echo stopped; sleep \(seconds); kill -CONT \(server)",
        ]
        process.standardInput = asks
        process.standardOutput = answers
        try process.run()
    }

    /// Returns once the window server is stopped.
    func stall() {
        asks.fileHandleForWriting.write(Data("go\n".utf8))
        _ = answers.fileHandleForReading.availableData
    }

    func wait() {
        process.waitUntilExit()
    }
}

private func post(_ code: CGKeyCode, down: Bool) {
    let source = CGEventSource(stateID: .hidSystemState)
    let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)
    event?.flags = .maskAlternate
    event?.post(tap: .cghidEventTap)
}

/// Presses Tab with Option held, and has the window server stall so many microseconds
/// after it went down, before it is let go.
private func pressAndStall(after: UInt32) throws {
    let staller = try Staller(seconds: 0.7)
    usleep(300_000)
    post(48, down: true)
    usleep(after)
    staller.stall()
    post(48, down: false)
    say("--- the window server is stopped, and Tab let go")
    staller.wait()
    say("--- the window server runs again")
}

private func hold(_ name: String, _ value: String) throws {
    try value.write(toFile: "/tmp/hako-probe-\(name)", atomically: true, encoding: .utf8)
}

private func letGo(_ name: String) {
    try? FileManager.default.removeItem(atPath: "/tmp/hako-probe-\(name)")
}

/// Starts Hako as the checks of the switcher do. Its record is printed at the end.
private func withProbed(_ body: (Hako) async throws -> Void) async throws {
    for permission in Permission.allCases { try permission.give(asked: true) }
    defer { for permission in Permission.allCases { try? permission.forget() } }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "Hako listens for its hotkeys", in: hako, lines: "registered the global hotkeys")
        try await body(hako)
    }
}

/// As the probe of an update did it: TextEdit, then two windows, then Option+Tab once,
/// and once more.
private func firstPress(stalledAfter: UInt32? = nil) async throws {
    try await withProbed { hako in
        try await TextEdit.typeInEmptyDocument("1")
        let app = try WindowsApp([.red, .green])
        defer { app.quit() }
        try await app.activate(.red)
        try await app.activate(.green)
        try await Keyboard.hold(.maskAlternate) {
            if let stalledAfter {
                try pressAndStall(after: stalledAfter)
            } else {
                try await Keyboard.press(.tab, .maskAlternate)
            }
            try await wait(
                for: "the list has the windows, and the one before is chosen", in: hako,
                timeout: .seconds(5),
                seen: "\(Switcher.titles(in: hako)), chosen: \(Switcher.chosen(in: hako))"
            ) {
                Switcher.window(of: hako) != nil
                    && Switcher.titles(in: hako).starts(with: ["green-window", "red-window"])
                    && Switcher.titles(in: hako).count > 2
                    && Switcher.chosen(in: hako) == ["red-window"]
            }
            try await pause(.seconds(1), while: "the list stays")
            try await Keyboard.press(.tab, .maskAlternate)
            let third = Switcher.titles(in: hako).dropFirst(2).first ?? ""
            try await wait(
                for: "Tab again chooses the next", in: hako, timeout: .seconds(5),
                seen: "\(Switcher.titles(in: hako)), chosen: \(Switcher.chosen(in: hako))"
            ) {
                Switcher.chosen(in: hako) == [third]
            }
            try await pause(.seconds(1), while: "the choice stays")
            try check(
                Switcher.chosen(in: hako) == [third],
                "the choice went on to \(Switcher.chosen(in: hako))")
        }
    }
}
