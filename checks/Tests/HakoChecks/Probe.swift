import Foundation
import HakoDriver
import Testing

private func ms() -> Int { Int(Date().timeIntervalSince1970 * 1000) }
private func note(_ words: String) { say("PROBE \(ms()) \(words)") }
private let installed = "/Applications/Hako.app"

extension Checks {
    @Suite struct Probe {
        @Test("p1 given as it is asked")
        func p1asked() async throws { try await race([]) }

        @Test("p2 each way to ask, not in the list")
        func p2absent() async throws { try await ways { try Permission.forget() } }

        @Test("p3 each way to ask, off in the list")
        func p3off() async throws { try await ways { try Permission.turnOff() } }

        @Test("p4 each way to ask, given")
        func p4given() async throws { try await ways { try Permission.give() } }

        @Test("p5 given as it is asked, the other way")
        func p5safe() async throws { try await race(["--probe-safe"]) }
    }
}

private func ways(_ prepare: @escaping () throws -> Void) async throws {
    try await inApplications {
        try prepare()
        defer { try? Permission.forget() }
        try await withHako(japanese + ["--login", "--probe-apis"], start: .opened) { hako in
            try await Record.wait(for: "every way", in: hako, lines: "probe-ways done")
            note("the row: \(row())")
            note("tccd\n\(tccd(last: "40s"))")
        }
    }
}

/// Gives the permission so long after the page asked, and tells whether it stays.
private func race(_ arguments: [String]) async throws {
    try await inApplications {
        try Permission.forget()
        defer { try? Permission.forget() }
        try await withHako(japanese + ["--login"] + arguments, start: .opened) { hako in
            try await Record.wait(
                for: "the history is open", in: hako, lines: "opened the clipboard history")
            try await TextEdit.typeInEmptyDocument("1")
            try await Keyboard.press(.v, [.maskShift, .maskCommand])
            try await PermissionsWindow.waitInFront(hako, "the permissions show")
            try await pause(.seconds(1))
            var lost = 0
            let rounds = 36
            for round in 0..<rounds {
                let delay = (round % 12) * 10
                try Permission.turnOff()
                try await pause(.milliseconds(700))
                let asked = try Record.count("probe [0-9]+ asked")
                while try Record.count("probe [0-9]+ asked") == asked {
                    try await pause(.milliseconds(3))
                }
                let seen = ms()
                try await pause(.milliseconds(delay))
                let written = try give()
                try await pause(.milliseconds(900))
                let kept = row()
                if !kept.hasPrefix("2") { lost += 1 }
                note("round \(round): asked \(seen) written \(written) then \(kept)")
            }
            note("lost \(lost) of \(rounds) \(arguments)")
            note("tccd\n\(tccd(last: "90s"))")
        }
    }
}

private func inApplications(_ body: () async throws -> Void) async throws {
    if !FileManager.default.fileExists(atPath: installed) {
        try run("/usr/bin/ditto", [try HakoApp.path(), installed])
    }
    try await HakoApp.$other.withValue(installed) { try await body() }
}

private let database = "/Library/Application Support/com.apple.TCC/TCC.db"

private func sql(_ statement: String) throws -> String {
    try run("/usr/bin/sudo", ["/usr/bin/sqlite3", "-cmd", ".timeout 5000", database, statement])
}

/// Gives it as `Permission.give` does, and says when that was written.
private func give() throws -> String {
    try sql(
        "insert or replace into access"
            + " (service, client, client_type, auth_value, auth_reason, auth_version, flags)"
            + " values ('kTCCServiceAccessibility', 'me.koki.hako', 0, 2, 4, 1, 0);"
            + " select strftime('%H:%M:%f', 'now');")
}

private func row() -> String {
    (try? sql(
        "select auth_value, auth_reason, last_modified from access"
            + " where service = 'kTCCServiceAccessibility' and client = 'me.koki.hako'")) ?? "?"
}

/// Who asked tccd to change or read the entry, one line for each.
private func tccd(last: String) -> String {
    guard
        let text = try? run(
            "/usr/bin/sudo",
            [
                "/usr/bin/log", "show", "--last", last, "--style", "ndjson", "--info", "--debug",
                "--predicate",
                "process == \"tccd\" AND (eventMessage CONTAINS \"TCCAccessSetInternal\""
                    + " OR eventMessage CONTAINS \"Update Access Record\""
                    + " OR eventMessage CONTAINS \"CopyInformation\""
                    + " OR eventMessage CONTAINS \"AUTHREQ_RESULT\")",
            ])
    else { return "no log" }
    var senders: Set<String> = []
    var lines: [String] = []
    for line in text.split(separator: "\n") {
        guard
            let entry = try? JSONSerialization.jsonObject(with: Data(line.utf8))
                as? [String: Any],
            let message = entry["eventMessage"] as? String,
            let stamp = entry["timestamp"] as? String
        else { continue }
        let words = message.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        if words.contains("TCCAccessSetInternal"),
            let found = words.firstMatch(of: /msgID=([0-9]+)\./)
        {
            senders.insert(String(found.1))
        }
        lines.append("\(stamp.dropFirst(11).prefix(12)) \(words.prefix(210))")
    }
    let who = senders.map {
        (try? run("/bin/ps", ["-o", "pid=,user=,comm=", "-p", $0])) ?? "\($0) is gone"
    }
    return (["who set it: \(who)"] + lines.suffix(1200)).joined(separator: "\n")
}
