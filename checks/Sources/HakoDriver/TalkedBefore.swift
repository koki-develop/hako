import Foundation

/// A Mac where the user talked to a Bot before: what Hako and Claude Code keep of it,
/// and settings that have Claude Code ask `ModelServer` in the place of Anthropic.
public struct TalkedBefore {
    /// A tool that Claude used, with what Claude is told of it and what Claude Code
    /// keeps of it besides.
    public struct Did {
        let tool: String
        let input: [String: Any]
        let told: String
        let kept: [String: Any]

        public init(
            _ tool: String, _ input: [String: Any], told: String, kept: [String: Any]
        ) {
            self.tool = tool
            self.input = input
            self.told = told
            self.kept = kept
        }
    }

    private static let bot = "a1b2c3d4e5f6"
    private static let session = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a59"
    private let claude = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude")
    /// What the user has of Claude Code, out of the way until the check is over.
    private let before = FileManager.default.temporaryDirectory
        .appending(path: "claude-\(UUID().uuidString)")

    /// What there is of the Bot: what Hako keeps, its folder and its conversations.
    private let all: [URL]

    /// 30 pixels wide and 20 high, in one color.
    private static let image =
        "iVBORw0KGgoAAAANSUhEUgAAAB4AAAAUCAIAAAAVyRqTAAAAIUlEQVR4nGP8z0ArwEQzk0eNHjV61OhRo0eNHjWa"
        + "hkYDAKmaASfq+1XNAAAAAElFTkSuQmCC"

    /// `answers` are what Claude said, each to a "question", in Markdown, and `did` what it
    /// did before the last one, which the user asked with an image. Called before Hako
    /// starts.
    public init(
        _ answers: [String], did: [Did], server: ModelServer, asked: [String] = [],
        others: [(id: String, name: String, mark: Int, said: String)] = []
    ) throws {
        let files = FileManager.default
        let bots = try Remembered.folder().appending(path: "bots")
        let folder = bots.appending(path: Self.bot)
        // Claude Code names the folder of the conversations by the one it works in.
        let named = String(
            folder.path.map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" })
        let conversations = claude.appending(path: "projects/\(named)")
        all = [bots.appending(path: "\(Self.bot).json"), folder, conversations]
        if files.fileExists(atPath: claude.path) {
            try files.moveItem(at: claude, to: before)
        }
        let environment = [
            "ANTHROPIC_BASE_URL": server.address, "ANTHROPIC_API_KEY": "none",
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        ]
        // The user is asked before this one alone.
        let permissions = ["ask": ["Bash(touch *)"]]
        try write(
            ["env": environment, "permissions": permissions],
            to: claude.appending(path: "settings.json"))

        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        try write(
            [
                "name": others.isEmpty ? "Hako" : "整理", "mark": others.isEmpty ? 0 : 2,
                "sessions": [Self.session],
            ],
            to: bots.appending(path: "\(Self.bot).json"))

        var lines: [[String: Any]] = []
        func add(_ type: String, _ content: Any, _ more: [String: Any]) {
            let line: [String: Any] = [
                "type": type, "uuid": UUID().uuidString.lowercased(),
                "parentUuid": lines.last?["uuid"] ?? NSNull(), "isSidechain": false,
                "sessionId": Self.session, "cwd": folder.path, "version": "2.1.352",
                "timestamp": "2026-12-24T00:00:00.000Z", "userType": "external",
                "message": ["role": type, "content": content],
            ]
            lines.append(line.merging(more) { $1 })
        }
        for (number, answer) in answers.enumerated() {
            let isLast = number == answers.count - 1
            let question = asked.isEmpty ? "question \(number + 1)" : asked[number]
            let source = ["type": "base64", "media_type": "image/png", "data": Self.image]
            let withImage: [[String: Any]] = [
                ["type": "text", "text": "\(question) [画像1]"], ["type": "image", "source": source],
            ]
            add(
                "user", isLast && asked.isEmpty ? withImage : question,
                ["origin": ["kind": "human"]])
            for (index, did) in did.enumerated() where asked.isEmpty ? isLast : number == 0 {
                let id = "toolu_\(index)"
                add(
                    "assistant",
                    [["type": "tool_use", "id": id, "name": did.tool, "input": did.input]], [:])
                add(
                    "user", [["type": "tool_result", "tool_use_id": id, "content": did.told]],
                    ["toolUseResult": did.kept])
            }
            add("assistant", [["type": "text", "text": answer]], [:])
        }
        let kept = conversations.appending(path: "\(Self.session).jsonl")
        try files.createDirectory(
            at: kept.deletingLastPathComponent(), withIntermediateDirectories: true)
        let text = try lines.map {
            String(decoding: try JSONSerialization.data(withJSONObject: $0), as: UTF8.self) + "\n"
        }
        try Data(text.joined().utf8).write(to: kept)
        if !others.isEmpty {
            for number in 1...12 {
                try Data().write(to: folder.appending(path: "sample_\(number).png"))
            }
        }
        for other in others {
            let place = bots.appending(path: other.id)
            try files.createDirectory(at: place, withIntermediateDirectories: true)
            let session = UUID().uuidString.lowercased()
            try write(
                ["name": other.name, "mark": other.mark, "sessions": [session]],
                to: bots.appending(path: "\(other.id).json"))
            lines = []
            add("user", "お願いします", ["origin": ["kind": "human"], "sessionId": session])
            add(
                "assistant", [["type": "text", "text": other.said]],
                ["sessionId": session, "cwd": place.path])
            let folder = conversations.deletingLastPathComponent().appending(
                path: named.replacing(Self.bot, with: other.id))
            try files.createDirectory(at: folder, withIntermediateDirectories: true)
            let text = try lines.map {
                String(decoding: try JSONSerialization.data(withJSONObject: $0), as: UTF8.self)
                    + "\n"
            }
            try Data(text.joined().utf8).write(to: folder.appending(path: "\(session).jsonl"))
        }
    }

    /// What there still is of the Bot, by the names.
    public func left() -> [String] {
        all.filter { FileManager.default.fileExists(atPath: $0.path) }.map(\.lastPathComponent)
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
