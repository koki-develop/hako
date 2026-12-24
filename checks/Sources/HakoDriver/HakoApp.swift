import Foundation

/// The built app the checks start: `HAKO_APP` names it.
public enum HakoApp {
    /// The app a check starts in the place of the one `HAKO_APP` names, while it
    /// is set.
    @TaskLocal public static var other: String?

    /// The checks delete Hako's record, settings and what it remembers, close the Finder's
    /// windows, make apps in ~/Applications and /Applications and delete the files Hako
    /// makes in ~/Downloads, so they run on CI alone.
    public static func requireCI() throws {
        try check(
            ProcessInfo.processInfo.environment["CI"] == "true",
            "the checks run on CI alone: they delete ~/Library/Logs/<Hako>,"
                + " ~/Library/Application Support/<Hako> and Hako's settings, close the Finder's"
                + " windows, make apps in ~/Applications and /Applications and delete the files"
                + " Hako makes in ~/Downloads")
    }

    /// Where the app is, or is to be put.
    public static func path() throws -> String {
        guard let path = other ?? ProcessInfo.processInfo.environment["HAKO_APP"] else {
            throw CheckFailure("HAKO_APP does not name the app to check")
        }
        return path
    }

    public static func bundle() throws -> Bundle {
        let path = try path()
        guard let bundle = Bundle(path: path) else {
            throw CheckFailure("there is no app at \(path)")
        }
        return bundle
    }

    public static func executable() throws -> URL {
        guard let url = try bundle().executableURL else {
            throw CheckFailure("the app has no executable")
        }
        return url
    }

    /// The version of the app that is there now. A `Bundle` would go on saying
    /// the version it read first.
    public static func version() throws -> String {
        try run(
            "/usr/bin/plutil",
            [
                "-extract", "CFBundleShortVersionString", "raw",
                try bundle().bundlePath + "/Contents/Info.plist",
            ])
    }

    /// The identifier the app says it has, which names the folder of its record.
    public static func identifier() throws -> String {
        guard let identifier = try bundle().bundleIdentifier else {
            throw CheckFailure("the app has no identifier")
        }
        return identifier
    }

    /// The commit the build says it was made from: CI passes it, and a build
    /// without it says "local".
    public static var commit: String {
        String((ProcessInfo.processInfo.environment["HAKO_COMMIT"] ?? "local").prefix(7))
    }
}
