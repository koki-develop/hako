import AppKit
import Foundation
import HakoDriver
import Testing

private func ms() -> Int { Int(Date().timeIntervalSince1970 * 1000) }
private func note(_ words: String) { say("PROBE \(ms()) \(words)") }

extension Checks {
    @Suite struct Probe {
        @Test("p1 where macOS finds it")
        func p1places() async throws {
            let path = try HakoApp.path()
            note("given at \(path), found at \(found())")
            try run("/usr/bin/open", [path, "--args", "--login"])
            try await pause(.seconds(4))
            note("opened, found at \(found())")
            try Hako.killAll()
            let home = FileManager.default.homeDirectoryForCurrentUser.path
            for folder in [
                "\(FileManager.default.temporaryDirectory.path)probe-place", "/tmp/probe-place",
                "\(home)/probe-place",
            ] {
                try run("/bin/mkdir", ["-p", folder])
                let copy = "\(folder)/Hako.app"
                try run("/usr/bin/ditto", [path, copy])
                note("copied to \(copy), found at \(found())")
                register(copy)
                try await pause(.seconds(1))
                note("registered \(copy), found at \(found())")
                forget(copy)
                try run("/bin/rm", ["-r", folder])
                try await pause(.seconds(1))
                note("gone, found at \(found())")
            }
        }

        @Test("p2 given in the middle of asking, as it is")
        func p2before() async throws { try await race("as it is") }

        @Test("p3 given in the middle of asking, once it is registered")
        func p3after() async throws {
            register(try HakoApp.path())
            try await pause(.seconds(1))
            note("registered where it is, found at \(found())")
            try await race("registered")
        }

        @Test("p4 given in the middle of asking, in a folder of the home, registered")
        func p4home() async throws {
            let copy = FileManager.default.homeDirectoryForCurrentUser
                .appending(path: "probe-home/Hako.app").path
            try run("/usr/bin/ditto", [try HakoApp.path(), copy])
            register(copy)
            try await pause(.seconds(1))
            note("in the home, found at \(found())")
            try await HakoApp.$other.withValue(copy) { try await race("home") }
        }
    }
}

private let lsregister =
    "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"

private func register(_ path: String) {
    note("lsregister: \((try? run(lsregister, ["-f", path])) ?? "failed")")
}

private func forget(_ path: String) {
    _ = try? run(lsregister, ["-u", path])
}

/// Where a new process finds the app by its identifier.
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

/// Gives the permission around the time the page asks, and tells whether it stays.
private func race(_ name: String) async throws {
    try Permission.forget()
    defer { try? Permission.forget() }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "the history is open", in: hako, lines: "opened the clipboard history")
        try await TextEdit.typeInEmptyDocument("1")
        try await Keyboard.press(.v, [.maskShift, .maskCommand])
        try await PermissionsWindow.waitInFront(hako, "the permissions show")
        try await pause(.seconds(1))
        note("\(name): found at \(found())")
        var lost = 0
        let rounds = 36
        for round in 0..<rounds {
            try Permission.turnOff()
            try await pause(.milliseconds(600))
            let asked = try Record.count("probe [0-9]+ asked")
            while try Record.count("probe [0-9]+ asked") == asked {
                try await pause(.milliseconds(3))
            }
            // The next ask comes half a second later.
            try await pause(.milliseconds(400 + (round % 12) * 15))
            let written = try give()
            try await pause(.milliseconds(800))
            let kept = row()
            if !kept.hasPrefix("2") { lost += 1 }
            note("round \(round): written \(written) then \(kept)")
        }
        note("\(name): lost \(lost) of \(rounds)")
        note("\(name): \(told(seconds: 90))")
    }
}

private let database = "/Library/Application Support/com.apple.TCC/TCC.db"

private func sql(_ statement: String) throws -> String {
    try run("/usr/bin/sudo", ["/usr/bin/sqlite3", "-cmd", ".timeout 5000", database, statement])
}

private func give() throws -> String {
    try sql(
        "insert or replace into access"
            + " (service, client, client_type, auth_value, auth_reason, auth_version, flags)"
            + " values ('kTCCServiceAccessibility', 'me.koki.hako', 0, 2, 4, 1, 0);"
            + " select strftime('%H:%M:%f', 'now');")
}

private func row() -> String {
    (try? sql(
        "select auth_value, last_modified from access"
            + " where service = 'kTCCServiceAccessibility' and client = 'me.koki.hako'")) ?? "?"
}

/// What the log of macOS says of the permission: how often it was asked, what it said
/// last, and who changed it.
private func told(seconds: Int) -> String {
    let start = ms()
    guard
        let text = try? run(
            "/usr/bin/sudo",
            [
                "/usr/bin/log", "show", "--last", "\(seconds)s", "--style", "ndjson", "--info",
                "--debug", "--predicate",
                "process == \"tccd\" AND (eventMessage CONTAINS \"AUTHREQ_SUBJECT\""
                    + " OR eventMessage CONTAINS \"AUTHREQ_RESULT\""
                    + " OR eventMessage CONTAINS \"Update Access Record\""
                    + " OR eventMessage CONTAINS \"function=TCCAccessSetInternal\")",
            ])
    else { return "no log" }
    var subjects: Set<String> = []
    var answers: [String: Int] = [:]
    var last = ""
    var changes: [String] = []
    var asked = 0
    for line in text.split(separator: "\n") {
        guard
            let entry = try? JSONSerialization.jsonObject(with: Data(line.utf8))
                as? [String: Any],
            let message = entry["eventMessage"] as? String,
            let stamp = entry["timestamp"] as? String
        else { continue }
        let time = stamp.dropFirst(11).prefix(12)
        let id = message.firstMatch(of: /msgID=([0-9.]+)/).map { String($0.1) } ?? ""
        if message.contains("AUTHREQ_SUBJECT") {
            if message.contains("subject=me.koki.hako") { subjects.insert(id) }
        } else if message.contains("AUTHREQ_RESULT") {
            guard subjects.contains(id),
                let value = message.firstMatch(of: /authValue=([0-9]+)/)
            else { continue }
            asked += 1
            answers[String(value.1), default: 0] += 1
            last = "\(value.1) at \(time)"
        } else if message.contains("me.koki.hako") || message.contains("sender_pid") {
            changes.append("\(time) \(message.prefix(170))")
        }
    }
    return "asked \(asked), answers \(answers), last \(last), read in \(ms() - start) ms, changes"
        + " \(changes.count):\n" + changes.suffix(12).joined(separator: "\n")
}
