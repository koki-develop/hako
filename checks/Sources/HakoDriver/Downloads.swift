import Foundation

/// The downloads folder, where Hako makes the file of its record to hand on.
public enum Downloads {
    private static let folder = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: "Downloads")

    /// What macOS gives the folder: the user alone may use it.
    private static let usual = 0o700

    /// Deletes the files Hako made there, and unlocks the folder, which a check
    /// that was stopped may have left locked.
    public static func clear() throws {
        try HakoApp.requireCI()
        try allow(usual)
        for name in try FileManager.default.contentsOfDirectory(atPath: folder.path)
        where name.hasPrefix("Hako ログ ") {
            try FileManager.default.removeItem(at: folder.appending(path: name))
        }
    }

    /// Lets nothing be made there while the body runs.
    public static func locked(_ body: () async throws -> Void) async throws {
        try HakoApp.requireCI()
        try allow(0o500)
        defer {
            do {
                try allow(usual)
            } catch {
                say("could not unlock the downloads folder: \(error)")
            }
        }
        try await body()
    }

    private static func allow(_ permissions: Int) throws {
        try FileManager.default.setAttributes(
            [.posixPermissions: permissions], ofItemAtPath: folder.path)
    }
}
