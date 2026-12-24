import Foundation

/// What Hako remembers from one run to the next, such as the apps opened from
/// the launcher: its database in its data folder.
public enum Remembered {
    /// The folder macOS keeps the data of apps in, named by the app's identifier.
    public static func folder() throws -> URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appending(path: "Library/Application Support/\(try HakoApp.identifier())")
    }

    /// Removes it, and the settings macOS keeps for Hako, so that Hako starts
    /// remembering nothing but that macOS asked about pictures of the screen. One started
    /// by its executable may see the screen, and would have macOS ask over the check.
    public static func clear() throws {
        let folder = try folder()
        if FileManager.default.fileExists(atPath: folder.path) {
            try FileManager.default.removeItem(at: folder)
        }
        // It fails when there are none.
        _ = try? run("/usr/bin/defaults", ["delete", try HakoApp.identifier()])
        try run(
            "/usr/bin/defaults",
            ["write", try HakoApp.identifier(), askedAboutPictures, "-string", "true"])
    }

    private static let askedAboutPictures = "askedToTakePictures"

    public static func forgetAskedAboutPictures() throws {
        try run("/usr/bin/defaults", ["delete", try HakoApp.identifier(), askedAboutPictures])
    }

    /// Puts an empty database there, which holds nothing but tells Hako that it
    /// was started before.
    public static func startBefore() throws {
        let folder = try folder()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data().write(to: folder.appending(path: "hako.db"))
    }
}
