import Foundation

/// The record Hako keeps of what it did and what failed.
public enum Record {
    /// The folder macOS keeps the logs of apps in, named by the app's identifier.
    public static func folder() throws -> URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appending(path: "Library/Logs/\(try HakoApp.identifier())")
    }

    public static func file() throws -> URL {
        try folder().appending(path: "hako.log")
    }

    /// Removes the record, and a file in the place of its folder, so that what is
    /// in it comes from the check that runs next.
    public static func clear() throws {
        let folder = try folder()
        if FileManager.default.fileExists(atPath: folder.path) {
            try FileManager.default.removeItem(at: folder)
        }
    }

    /// The text of the record, or nil when there is none.
    public static func text() throws -> String? {
        try? String(contentsOf: file(), encoding: .utf8)
    }

    /// How many lines of the record match the pattern.
    public static func count(_ pattern: String) throws -> Int {
        let regex = try Regex(pattern)
        return try (text() ?? "").split(separator: "\n").filter { $0.contains(regex) }.count
    }

    /// The lines of the record after the last one that matches the pattern, which is there.
    public static func lines(after pattern: String) throws -> [Substring] {
        let regex = try Regex(pattern)
        let lines = try (text() ?? "").split(separator: "\n")
        guard let last = lines.lastIndex(where: { $0.contains(regex) }) else {
            throw CheckFailure("the record has no line like \"\(pattern)\"")
        }
        return Array(lines[(last + 1)...])
    }

    /// The lines of a record that say something failed.
    public static func errors(in text: String) -> [Substring] {
        text.split(separator: "\n").filter { $0.contains("][ERROR][") }
    }

    /// The number of the look of the last rebuild of the list of apps, which
    /// Hako counts up each time the look of the Mac changes, or -1 before the
    /// first.
    public static func lastLook() throws -> Int {
        let regex = /rebuilt the list of apps: .*, look ([0-9]+)/
        return try (text() ?? "").split(separator: "\n").compactMap { line in
            line.firstMatch(of: regex).flatMap { Int($0.1) }
        }.max() ?? -1
    }

    /// How many milliseconds the launcher waited for its icons, when it stopped
    /// before macOS had given an answer for each.
    public static func waitForIcons() throws -> Int? {
        let regex = /stopped waiting for its icons after ([0-9]+) ms/
        return try (text() ?? "").firstMatch(of: regex).flatMap { Int($0.1) }
    }

    /// Waits until the record has at least that many lines matching the pattern.
    /// Hako writes some of them from other threads, so they come a moment later.
    public static func wait(
        for what: String, in hako: Hako, lines pattern: String, count: Int = 1
    ) async throws {
        try await HakoDriver.wait(
            for: what, in: hako,
            seen: "lines like \"\(pattern)\": \((try? Record.count(pattern)) ?? 0)"
        ) {
            try Record.count(pattern) >= count
        }
    }

    /// The line at the end of a start: the launcher's page has drawn, or Hako went on
    /// without it, as it came too late. That is an error in the record, which
    /// `Hako.checkRecord` allows.
    public static let started = "the launcher's page (has drawn|did not draw within)"

    /// Waits until Hako has started that many times.
    public static func waitStarted(_ hako: Hako, times: Int = 1) async throws {
        try await wait(
            for: times == 1 ? "Hako has started" : "Hako has started again", in: hako,
            lines: started, count: times)
    }
}
