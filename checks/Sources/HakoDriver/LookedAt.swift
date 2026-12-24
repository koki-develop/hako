import Foundation

/// Only to look at the window: some Bots that were talked to.
public struct LookedAt {
    public struct Talk: Sendable {
        let name: String
        let said: [(String, String)]
        public init(_ name: String, _ said: [(String, String)]) {
            self.name = name
            self.said = said
        }
    }
    private let claude = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".claude")

    public init(_ talks: [Talk], server: ModelServer) throws {
        let files = FileManager.default
        try? files.removeItem(at: claude)
        try write(
            [
                "env": [
                    "ANTHROPIC_BASE_URL": server.address, "ANTHROPIC_API_KEY": "none",
                    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
                ]
            ], to: claude.appending(path: "settings.json"))
        try run("/usr/bin/defaults", ["write", try HakoApp.identifier(), "bots", "true"])
        let bots = try Remembered.folder().appending(path: "bots")
        for (index, talk) in talks.enumerated() {
            let id = "a1b2c3d4e5f\(index)"
            let session = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a5\(index)"
            let folder = bots.appending(path: id)
            try files.createDirectory(at: folder, withIntermediateDirectories: true)
            try write(
                ["name": talk.name, "mark": index, "sessions": [session]],
                to: bots.appending(path: "\(id).json"))
            var lines: [[String: Any]] = []
            for said in talk.said {
                for (type, content) in [
                    ("user", said.0 as Any), ("assistant", [["type": "text", "text": said.1]]),
                ] {
                    var line: [String: Any] = [
                        "type": type, "uuid": UUID().uuidString.lowercased(),
                        "parentUuid": lines.last?["uuid"] ?? NSNull(), "isSidechain": false,
                        "sessionId": session, "cwd": folder.path, "version": "2.1.352",
                        "timestamp": "2026-12-24T00:00:00.000Z", "userType": "external",
                        "message": ["role": type, "content": content],
                    ]
                    if type == "user" { line["origin"] = ["kind": "human"] }
                    lines.append(line)
                }
            }
            let named = String(
                folder.path.map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "-" })
            let kept = claude.appending(path: "projects/\(named)/\(session).jsonl")
            try files.createDirectory(
                at: kept.deletingLastPathComponent(), withIntermediateDirectories: true)
            let text = try lines.map {
                String(decoding: try JSONSerialization.data(withJSONObject: $0), as: UTF8.self)
                    + "\n"
            }
            try Data(text.joined().utf8).write(to: kept)
        }
    }

    private func write(_ value: [String: Any], to file: URL) throws {
        try FileManager.default.createDirectory(
            at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try JSONSerialization.data(withJSONObject: value).write(to: file)
    }

    /// Puts the picture into the log, as nothing else gets out of the Mac.
    public static func shoot(_ name: String, _ hako: Hako) throws {
        guard let window = BotsWindow.windows(of: hako).first else {
            throw CheckFailure("no window to take a picture of")
        }
        let file = FileManager.default.temporaryDirectory.appending(path: "\(name).png")
        try Screen.shoot(window: window.id, to: file)
        let text = Array(try Data(contentsOf: file).base64EncodedString())
        for (number, start) in stride(from: 0, to: text.count, by: 4000).enumerated() {
            print("PIC \(name) \(number) \(String(text[start..<min(start + 4000, text.count)]))")
        }
    }
}
