import Foundation

/// The window that asks before the AI features are turned on.
public enum AiWindow: AskingWindow {
    public static let title = "AI 機能を有効化"
    public static let label = "ai"

    /// Waits until it asks, in front with the keyboard, and the user has seen it.
    public static func waitAsks(_ hako: Hako) async throws {
        try await waitAsks("AI 機能を有効にしますか？", hako)
    }
}

/// What the AI features have on this Mac.
public enum AiFeatures {
    /// Has Hako start with them turned on, or off, as the user left them.
    public static func write(on: Bool) throws {
        try run(
            "/usr/bin/defaults",
            ["write", try HakoApp.identifier(), "aiFeatures", "-string", "\(on)"])
    }

    /// Has Hako know nothing of what the user chose, as one that is new to them.
    public static func forget() throws {
        try run("/usr/bin/defaults", ["delete", try HakoApp.identifier(), "aiFeatures"])
    }

    /// The processes that they started, by their numbers and what they are: Hako Bots, and
    /// the Claude Code of Hako.
    public static func processes() throws -> String {
        let copies = try Remembered.folder().appending(path: "claude-code").path
        return try HakoDriver.processes(matching: "Hako Bots.app|\(copies)")
            .map { "\($0.pid) \($0.command)" }.joined(separator: "\n")
    }

    /// Whether anything was got of Claude Code.
    public static func isClaudeCodeThere() throws -> Bool {
        let copies = try Remembered.folder().appending(path: "claude-code")
        return FileManager.default.fileExists(atPath: copies.path)
    }

    /// How many bytes there are of the Claude Code that is on its way, or nil while none is.
    /// All of them are there while it is checked, and it has another place after that.
    public static func gotSoFar() throws -> Int? {
        let new = try Remembered.folder().appending(path: "claude-code/new")
        guard FileManager.default.fileExists(atPath: new.path) else { return nil }
        let file = new.appending(path: "claude").path
        return (try? FileManager.default.attributesOfItem(atPath: file))?[.size] as? Int ?? 0
    }

    /// What Hako is at for them: Claude Code that is on its way, and the processes. Empty
    /// while it is at nothing.
    public static func atWork() throws -> String {
        let new = try gotSoFar().map { "claude-code/new with \($0) bytes" }
        return [new ?? "", try processes()].filter { !$0.isEmpty }.joined(separator: "\n")
    }
}
