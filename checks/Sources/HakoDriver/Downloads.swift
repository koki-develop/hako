import Foundation

/// The downloads folder, where Hako makes the file of its record to hand on.
public enum Downloads {
    private static let folder = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: "Downloads")

    /// Deletes the files Hako made there.
    public static func clear() throws {
        for name in try FileManager.default.contentsOfDirectory(atPath: folder.path)
        where name.hasPrefix("Hako ログ ") {
            try FileManager.default.removeItem(at: folder.appending(path: name))
        }
    }

    /// Lets nothing be made there while the body runs.
    public static func locked(_ body: () async throws -> Void) async throws {
        let before = try FileManager.default.attributesOfItem(atPath: folder.path)
        try allow(0o500)
        defer {
            do {
                try allow(before[.posixPermissions] as? Int ?? 0o700)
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
