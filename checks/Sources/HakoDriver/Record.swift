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
}
