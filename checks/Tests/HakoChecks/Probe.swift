import AppKit
import Foundation
import HakoDriver
import Testing

private func note(_ words: String) { say("PROBE \(words)") }

extension Checks {
    @Suite(.serialized) struct Probe {
        @Test("b2 macOS says no though it is on")
        func b2() async throws {
            do {
                try await asked { hako in
                    let requirement = NSTemporaryDirectory() + "/probe.csreq"
                    try run(
                        "/usr/bin/csreq",
                        ["-r=identifier \"com.apple.Safari\" and anchor apple", "-b", requirement])
                    let hex = try Data(contentsOf: URL(filePath: requirement))
                        .map { String(format: "%02x", $0) }.joined()
                    // Whatever row a check writes is for another Hako.
                    try sql(
                        "create trigger probe after insert on access"
                            + " when new.client = 'me.koki.hako' and new.auth_value = 2 begin"
                            + " update access set csreq = X'\(hex)' where client = new.client"
                            + " and service = new.service; end;")
                    defer { _ = try? sql("drop trigger probe;") }
                    await fails("b2") { try await PermissionsWindow.giveControl(hako) }
                    for line in ((try? log("Handling access request")) ?? []).suffix(4) {
                        note("raw \(line)")
                    }
                }
            }
        }

        @Test("b3 the page no longer asks")
        func b3() async throws {
            do {
                try await asked { hako in
                    try run("/usr/bin/pkill", ["-STOP", "-f", "com.apple.WebKit.WebContent"])
                    defer {
                        _ = try? run(
                            "/usr/bin/pkill", ["-CONT", "-f", "com.apple.WebKit.WebContent"])
                    }
                    try await pause(.seconds(2))
                    await fails("b3") { try await PermissionsWindow.giveControl(hako) }
                }
            }
        }

        @Test("b4 it is taken back by macOS")
        func b4() async throws { try await takenBack() }

        @Test("b5 the same, when it was not")
        func b5() async throws { if !lost { try await takenBack() } }
    }
}

private func fails(_ name: String, _ body: () async throws -> Void) async {
    do {
        try await body()
        note("\(name): did not fail")
    } catch {
        note("\(name): \(error)")
    }
}

private let lsregister =
    "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
private func forget(_ path: String) { _ = try? run(lsregister, ["-u", path]) }

nonisolated(unsafe) private var lost = false

/// Where macOS does not find Hako, until a permission is lost while a check waits.
private func takenBack() async throws {
    forget(try HakoApp.path())
    try await asked { hako in
        let end = Date.now + 115
        var rounds = 0
        while Date.now < end {
            rounds += 1
            do {
                try await PermissionsWindow.giveControl(hako)
            } catch {
                note("taken back in round \(rounds): \(error)")
                lost = true
                return
            }
            try Permission.control.turnOff()
            try await pause(.milliseconds(520 + rounds * 37 % 200))
        }
        note("not taken back in \(rounds) rounds")
    }
}

/// Runs the body while the window with the permission shows, which is not given.
private func asked(_ body: (Hako) async throws -> Void) async throws {
    try Permission.control.forget()
    defer { try? Permission.control.forget() }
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
