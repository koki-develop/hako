import Foundation

/// Hako as macOS starts it at login: a job of launchd, with the settings the
/// login item Hako writes has.
public enum LoginItem {
    private static let label = "Hako"

    static func start(_ executable: String, _ arguments: [String]) throws {
        let job: [String: Any] = [
            "Label": label,
            "ProgramArguments": [executable] + arguments,
            "RunAtLoad": true,
        ]
        let file = FileManager.default.temporaryDirectory
            .appending(path: "hako-login-\(UUID().uuidString).plist")
        try PropertyListSerialization.data(fromPropertyList: job, format: .xml, options: 0)
            .write(to: file)
        try run("/bin/launchctl", ["bootstrap", "gui/\(getuid())", file.path])
    }

    /// Has launchd forget the job, and stop what is left of it.
    public static func remove() {
        _ = try? run("/bin/launchctl", ["bootout", "gui/\(getuid())/\(label)"])
    }
}
