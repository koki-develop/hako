import Foundation

/// An app to run, and what with. Two paths to the same app are the same: Hako
/// writes the one without links, and the checks may know it by another.
public struct StartCommand: Equatable {
    public let executable: URL
    public let arguments: [String]

    public init(_ executable: URL, arguments: [String]) {
        self.executable = executable.resolvingSymlinksInPath()
        self.arguments = arguments
    }
}

/// What has macOS start Hako at login: a file Hako writes, which launchd reads
/// at the next login.
public enum StartAtLogin {
    private static let file = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: "Library/LaunchAgents/Hako.plist")

    /// What macOS runs at login, or nil when it does not start Hako.
    public static func command() throws -> StartCommand? {
        guard let data = FileManager.default.contents(atPath: file.path) else { return nil }
        let job = try PropertyListSerialization.propertyList(from: data, format: nil)
        guard let command = (job as? [String: Any])?["ProgramArguments"] as? [String],
            let executable = command.first
        else { throw CheckFailure("\(file.path) names nothing to run") }
        return StartCommand(
            URL(filePath: executable), arguments: Array(command.dropFirst()))
    }

    /// Has macOS not start Hako at login.
    public static func remove() throws {
        if FileManager.default.fileExists(atPath: file.path) {
            try FileManager.default.removeItem(at: file)
        }
    }
}
