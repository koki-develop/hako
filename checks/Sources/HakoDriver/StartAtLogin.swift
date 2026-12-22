import Foundation

/// What has macOS start Hako at login: a file Hako writes, which launchd reads
/// at the next login.
public enum StartAtLogin {
    private static let file = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: "Library/LaunchAgents/Hako.plist")

    /// What macOS runs at login, or nil when it does not start Hako.
    public static func command() throws -> [String]? {
        guard let data = FileManager.default.contents(atPath: file.path) else { return nil }
        let job = try PropertyListSerialization.propertyList(from: data, format: nil)
        guard let command = (job as? [String: Any])?["ProgramArguments"] as? [String] else {
            throw CheckFailure("\(file.path) names nothing to run")
        }
        return command
    }

    /// Has macOS not start Hako at login.
    public static func remove() throws {
        if FileManager.default.fileExists(atPath: file.path) {
            try FileManager.default.removeItem(at: file)
        }
    }
}
