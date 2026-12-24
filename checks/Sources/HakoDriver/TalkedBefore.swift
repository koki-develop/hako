import Foundation

/// A Mac where the user talked to a Bot before: what Hako and Claude Code keep of it,
/// and settings that have Claude Code ask `ModelServer` in the place of Anthropic.
public struct TalkedBefore {
    private static let bot = "a1b2c3d4e5f6"
    private static let session = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a59"
    private let claude = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude")
    /// What the user has of Claude Code, out of the way until the check is over.
    private let before = FileManager.default.temporaryDirectory
        .appending(path: "claude-\(UUID().uuidString)")

    /// `answers` are what Claude said, each to a "question", in Markdown. Called before
    /// Hako starts.
    public init(_ answers: [String], server: ModelServer) throws {
        let files = FileManager.default
        if files.fileExists(atPath: claude.path) {
            try files.moveItem(at: claude, to: before)
        }
        let environment = [
            "ANTHROPIC_BASE_URL": server.address, "ANTHROPIC_API_KEY": "none",
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        ]
        try write(["env": environment], to: claude.appending(path: "settings.json"))

        let bots = try Remembered.folder().appending(path: "bots")
        let folder = bots.appending(path: Self.bot)
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        try write(
            ["name": "Hako", "mark": 0, "sessions": [Self.session]],
            to: bots.appending(path: "\(Self.bot).json"))
        try run("/usr/bin/defaults", ["write", try HakoApp.identifier(), "bots", "true"])

        var lines: [[String: Any]] = []
        for (number, answer) in answers.enumerated() {
            for (type, role, content) in [
                ("user", "user", "question \(number + 1)" as Any),
                ("assistant", "assistant", [["type": "text", "text": answer]]),
            ] {
                var line: [String: Any] = [
                    "type": type, "uuid": UUID().uuidString.lowercased(),
                    "parentUuid": lines.last?["uuid"] ?? NSNull(), "isSidechain": false,
                    "sessionId": Self.session, "cwd": folder.path, "version": "2.1.352",
                    "timestamp": "2026-12-24T00:00:00.000Z", "userType": "external",
                    "message": ["role": role, "content": content],
                ]
                if type == "user" { line["origin"] = ["kind": "human"] }
                lines.append(line)
            }
        }
        // Claude Code names the folder of the conversations by the one it works in.
        let named = String(
            folder.path.map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" })
        let kept = claude.appending(path: "projects/\(named)/\(Self.session).jsonl")
        try files.createDirectory(
            at: kept.deletingLastPathComponent(), withIntermediateDirectories: true)
        let text = try lines.map {
            String(decoding: try JSONSerialization.data(withJSONObject: $0), as: UTF8.self) + "\n"
        }
        try Data(text.joined().utf8).write(to: kept)
    }

    /// Puts back what the user has of Claude Code.
    public func restore() throws {
        let files = FileManager.default
        try files.removeItem(at: claude)
        if files.fileExists(atPath: before.path) {
            try files.moveItem(at: before, to: claude)
        }
    }

    private func write(_ value: [String: Any], to file: URL) throws {
        try FileManager.default.createDirectory(
            at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try JSONSerialization.data(withJSONObject: value).write(to: file)
    }
}
