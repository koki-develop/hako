import AppKit
import Foundation
import HakoDriver
import Testing

private func note(_ words: String) { say("PROBE \(words)") }

extension Checks {
    @Suite(.serialized) struct Probe {
        @Test("c0 where macOS finds a copy")
        func c0() async throws {
            let path = try HakoApp.path()
            note("given \(path), found at \(found())")
            for line in ((try? run(lsregister, ["-dump"])) ?? "").split(separator: "\n")
            where line.contains("Hako.app") { note("dump: \(line)") }
            note("again: \((try? run(lsregister, ["-f", "-v", path])) ?? "failed")")
            try await pause(.seconds(1))
            note("found at \(found())")
            let real = try run("/bin/realpath", [path])
            note("real: \((try? run(lsregister, ["-f", "-v", real])) ?? "failed")")
            try await pause(.seconds(1))
            note("\(real) found at \(found())")
            let temporary = FileManager.default.temporaryDirectory.path
            for folder in [
                temporary, temporary + "/place", temporary + "/tmp.place/app",
                NSHomeDirectory() + "/place",
            ] {
                forget(path)
                try run("/bin/mkdir", ["-p", folder])
                let copy = "\(folder)/Hako.app"
                try run("/usr/bin/ditto", [path, copy])
                register(copy)
                try await pause(.seconds(1))
                note("\(copy) found at \(found())")
                forget(copy)
                try run("/bin/rm", ["-r", copy])
            }
        }

        @Test("c1 in the home folder")
        func c1() async throws { try await at(home) { try await race("home") } }

        @Test("c2 in the applications")
        func c2() async throws {
            try await at("/Applications") { try await race("applications") }
        }

        @Test("b2 macOS says no though it is on")
        func b2() async throws {
            try await at(home) {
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
                }
            }
        }

        @Test("b3 the page no longer asks")
        func b3() async throws {
            try await at(home) {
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
private func register(_ path: String) { _ = try? run(lsregister, ["-f", path]) }
private func forget(_ path: String) { _ = try? run(lsregister, ["-u", path]) }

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
            try Permission.turnOff()
            try await pause(.milliseconds(520 + rounds * 37 % 200))
        }
        note("not taken back in \(rounds) rounds")
    }
}

private let home = NSHomeDirectory() + "/hako-place"

/// Runs the body with a copy in the folder, which macOS alone knows.
private func at(_ folder: String, _ body: () async throws -> Void) async throws {
    let path = try HakoApp.path()
    forget(path)
    try run("/bin/mkdir", ["-p", folder])
    let copy = "\(folder)/Hako.app"
    try run("/usr/bin/ditto", [path, copy])
    register(copy)
    defer {
        forget(copy)
        _ = try? run("/bin/rm", ["-r", copy])
    }
    try await pause(.seconds(1))
    try await HakoApp.$other.withValue(copy) { try await body() }
}

/// Runs the body while the window with the permission shows, which is not given.
private func asked(_ body: (Hako) async throws -> Void) async throws {
    try Permission.forget()
    defer { try? Permission.forget() }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "the history is open", in: hako, lines: "opened the clipboard history")
        note("windows before:\n\(Evidence.onScreenWindows())")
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
        note("windows after:\n\(Evidence.onScreenWindows())")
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
