import AppKit
import Foundation
import HakoDriver
import Testing

private func note(_ words: String) { say("PROBE \(words)") }

extension Checks {
    @Suite(.serialized) struct Probe {
        @Test("d1 where the script puts it")
        func d1() async throws {
            note("\(try HakoApp.path()) found at \(found())")
            try await race("runner")
        }
    }
}

private func found() -> String {
    (try? run(
        "/usr/bin/osascript",
        [
            "-l", "JavaScript", "-e",
            "ObjC.import(\"AppKit\"); const u = $.NSWorkspace.sharedWorkspace"
                + ".URLForApplicationWithBundleIdentifier(\"me.koki.hako\");"
                + " u.isNil() ? \"nowhere\" : u.path.js",
        ])) ?? "?"
}

/// Runs the body while the window with the permission shows, which is not given.
private func asked(_ body: (Hako) async throws -> Void) async throws {
    try Permission.forget()
    defer { try? Permission.forget() }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "the history is open", in: hako, lines: "opened the clipboard history")
        do {
            try await TextEdit.typeInEmptyDocument("1")
        } catch {
            note("\(error)\nwindows then:\n\(Evidence.onScreenWindows())")
            note((try? run("/bin/ps", ["-axo", "pid,comm"])) ?? "")
        }
        try await Keyboard.press(.v, [.maskShift, .maskCommand])
        try await wait(for: "the permissions show", in: hako) {
            PermissionsWindow.switches(of: hako) == [false]
        }
        try await pause(.seconds(1))
        try await body(hako)
    }
}

/// Gives the permission again and again while the page asks, and tells how often macOS
/// switched it off.
private func race(_ name: String) async throws {
    try await asked { hako in
        note("\(name): found at \(found())")
        var gone = 0
        for round in 0..<36 {
            try Permission.turnOff()
            try await pause(.milliseconds(700 + round * 37 % 500))
            try Permission.give()
            try await pause(.milliseconds(700))
            if !row().hasPrefix("2") { gone += 1 }
        }
        note("\(name): lost \(gone) of 36")
        for words in [
            "Update Access Record: kTCCServiceAccessibility for me.koki.hako",
            "failed to find an Application URL for bundle ID: me.koki.hako",
            "subject=me.koki.hako",
        ] {
            let lines = (try? log(words)) ?? ["?"]
            note("\(name): \(lines.count) lines with \(words)")
            for line in lines.suffix(2) { note("   \(line.prefix(260))") }
        }
    }
}

private func log(_ words: String) throws -> [Substring] {
    try run(
        "/usr/bin/sudo",
        [
            "/usr/bin/log", "show", "--last", "70s", "--style", "compact", "--info", "--debug",
            "--predicate", "process == \"tccd\" AND eventMessage CONTAINS \"\(words)\"",
        ]
    ).split(separator: "\n").filter { $0.contains(words) }
}

@discardableResult
private func sql(_ statement: String) throws -> String {
    try run(
        "/usr/bin/sudo",
        [
            "/usr/bin/sqlite3", "-cmd", ".timeout 5000",
            "/Library/Application Support/com.apple.TCC/TCC.db", statement,
        ])
}

private func row() -> String {
    (try? sql(
        "select auth_value from access"
            + " where service = 'kTCCServiceAccessibility' and client = 'me.koki.hako'")) ?? "?"
}
