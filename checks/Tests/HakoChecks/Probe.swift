import AppKit
import Foundation
import HakoDriver
import Testing

private func note(_ words: String) { say("PROBE \(words)") }

extension Checks {
    @Suite(.serialized) struct Probe {
        @Test("a1 the copy, not registered")
        func a1() async throws {
            let path = try HakoApp.path()
            let folder = URL(filePath: path).deletingLastPathComponent().path
            note(
                "at \(path), found at \(found()), the folder can be written:"
                    + " \(FileManager.default.isWritableFile(atPath: folder))")
            forget(path)
            try await race("not registered")
        }

        @Test("a2 the copy, registered")
        func a2() async throws {
            register(try HakoApp.path())
            try await race("registered")
        }

        @Test("a3 in the home folder")
        func a3() async throws {
            forget(try HakoApp.path())
            defer { register((try? HakoApp.path()) ?? "") }
            let folder = NSHomeDirectory() + "/probe-place"
            try run("/bin/mkdir", ["-p", folder])
            let copy = "\(folder)/Hako.app"
            try run("/usr/bin/ditto", [try HakoApp.path(), copy])
            register(copy)
            defer {
                forget(copy)
                _ = try? run("/bin/rm", ["-r", folder])
            }
            try await HakoApp.$other.withValue(copy) { try await race("home") }
        }

        @Test("b1 it is taken back by macOS")
        func b1() async throws {
            forget(try HakoApp.path())
            defer { register((try? HakoApp.path()) ?? "") }
            try await asked { hako in
                // Until one is lost while the check waits.
                for round in 0..<60 {
                    do {
                        try await PermissionsWindow.giveControl(hako)
                        try Permission.turnOff()
                        try await pause(.milliseconds(900 + round * 37 % 500))
                    } catch {
                        note("b1 round \(round): \(error)")
                        return
                    }
                }
                note("b1 none was lost")
            }
        }

        @Test("b2 macOS says no though it is on")
        func b2() async throws {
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

        @Test("b3 the page no longer asks")
        func b3() async throws {
            try await asked { hako in
                try run("/usr/bin/pkill", ["-STOP", "-f", "com.apple.WebKit.WebContent"])
                defer {
                    _ = try? run("/usr/bin/pkill", ["-CONT", "-f", "com.apple.WebKit.WebContent"])
                }
                try await pause(.seconds(2))
                await fails("b3") { try await PermissionsWindow.giveControl(hako) }
            }
        }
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

/// Runs the body while the window with the permission shows, which is not given.
private func asked(_ body: (Hako) async throws -> Void) async throws {
    try Permission.forget()
    defer { try? Permission.forget() }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "the history is open", in: hako, lines: "opened the clipboard history")
        try await TextEdit.typeInEmptyDocument("1")
        try await Keyboard.press(.v, [.maskShift, .maskCommand])
        try await PermissionsWindow.waitInFront(hako, "the permissions show")
        try await pause(.seconds(1))
        try await body(hako)
    }
}

/// Gives the permission again and again while the page asks, and tells how often macOS
/// switched it off.
private func race(_ name: String) async throws {
    try await asked { hako in
        note("\(name): found at \(found())")
        var lost = 0
        for round in 0..<36 {
            try Permission.turnOff()
            try await pause(.milliseconds(700 + round * 37 % 500))
            try Permission.give()
            try await pause(.milliseconds(700))
            if !row().hasPrefix("2") { lost += 1 }
        }
        note("\(name): lost \(lost) of 36")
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
