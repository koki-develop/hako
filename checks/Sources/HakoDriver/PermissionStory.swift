import Foundation

extension Permission {
    /// What became of the permission since a check gave it, for one that Hako does
    /// not show as given: whether macOS still has it, who changed it, and what macOS
    /// said to Hako each time it asked. This tells apart
    /// - a permission that was taken back: it is off, with who did it,
    /// - macOS saying what no longer holds: it is on, and the last answer is no,
    /// - Hako no longer asking: it is on, and the last answer is old, or there is none,
    /// - a page that does not show it: it is on, and the last answer is yes.
    ///
    /// An answer of 0 is no and 2 is yes. Reading the log of macOS takes some seconds, so
    /// this is for a check that failed.
    static func story(since given: Date) -> String {
        "given at \(Entry.time(given)), read at \(Entry.time(.now))\n"
            + "macOS has it as: \(kept())\n" + told(since: given)
    }

    /// 2 is on and 0 off, with when that was written.
    private static func kept() -> String {
        do {
            let row = try read(
                "select auth_value || ' since ' || time(last_modified, 'unixepoch', 'localtime')"
                    + " from access where service = '\(service)'"
                    + " and client = '\(try HakoApp.identifier())'")
            return row.isEmpty ? "not on the list" : row
        } catch {
            return "\(error)"
        }
    }

    /// The log of the part of macOS that keeps the permissions. It names a request by
    /// an identifier, in the line that says for which app it is as in the one with the
    /// answer.
    private static func told(since given: Date) -> String {
        do {
            let hako = try HakoApp.identifier()
            var mine: Set<String> = []
            var answers: [String] = []
            var changes: [String] = []
            var writers: Set<String> = []
            for entry in try Entry.read(since: given) {
                if entry.says("AUTHREQ_SUBJECT"), entry.says("subject=\(hako),") {
                    mine.insert(entry.request)
                } else if entry.says("AUTHREQ_RESULT"), mine.contains(entry.request) {
                    answers.append("\(entry.value(of: "authValue")) at \(entry.time)")
                } else if entry.says("Update Access Record: \(service) for \(hako) ") {
                    changes.append(entry.time)
                } else if entry.says("REQUEST:"), entry.says("function=TCCAccessSetInternal") {
                    writers.insert(process(entry.value(of: "sender_pid")))
                }
            }
            return "macOS changed it \(changes.count) times"
                + (changes.last.map { ", the last at \($0), asked by \(writers.sorted())" } ?? "")
                + "\nit answered Hako \(answers.count) times"
                + (answers.last.map { ", the last with \($0)" } ?? "")
        } catch {
            return "\(error)"
        }
    }

    private static func process(_ pid: String) -> String {
        (try? run("/bin/ps", ["-o", "comm=", "-p", pid]))
            .map { URL(filePath: $0).lastPathComponent } ?? "process \(pid)"
    }
}

/// A line of the log of tccd, the part of macOS that keeps the permissions.
private struct Entry {
    let time: String
    private let message: String

    /// When it was, as the log of macOS writes it.
    static func time(_ date: Date) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyy-MM-dd HH:mm:ss.SSS"
        return formatter.string(from: date)
    }

    static func read(since start: Date) throws -> [Entry] {
        let from = time(start)
        let text = try run(
            "/usr/bin/sudo",
            [
                "/usr/bin/log", "show", "--start", String(from.prefix(19)), "--info", "--debug",
                "--style", "ndjson", "--predicate",
                "process == \"tccd\" AND (eventMessage CONTAINS \"AUTHREQ_SUBJECT\""
                    + " OR eventMessage CONTAINS \"AUTHREQ_RESULT\""
                    + " OR eventMessage CONTAINS \"Update Access Record\""
                    + " OR eventMessage CONTAINS \"function=TCCAccessSetInternal\")",
            ])
        return text.split(separator: "\n").compactMap { line in
            let entry = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any]
            guard let message = entry?["eventMessage"] as? String,
                let time = (entry?["timestamp"] as? String)?.prefix(23), time >= from
            else { return nil }
            return Entry(time: String(time), message: message)
        }
    }

    func says(_ words: String) -> Bool {
        message.contains(words)
    }

    var request: String {
        value(of: "msgID")
    }

    func value(of name: String) -> String {
        guard let start = message.range(of: "\(name)=")?.upperBound else { return "" }
        return String(message[start...].prefix { $0.isNumber || $0 == "." })
    }
}
