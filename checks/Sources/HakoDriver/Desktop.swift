import Foundation

/// The other apps on the desktop, through the tools and AppleScript macOS has.
public enum Desktop {
    /// The name of the app in front.
    public static func frontmostApp() throws -> String {
        try osascript(
            "tell application \"System Events\" to name of first application process"
                + " whose frontmost is true"
        )
    }

    /// Opens the Finder the way a person switching apps does. Without a window
    /// of its own, it opens one.
    public static func openFinder() throws {
        try run("/usr/bin/open", ["-a", "Finder"])
    }

    /// Gives the Finder the keyboard without opening a window. A click on the
    /// desktop would do the same, but macOS then moves windows aside to show it.
    public static func activateFinder() throws {
        try osascript("tell application \"Finder\" to activate")
    }

    public static func closeFinderWindows() throws {
        try osascript("tell application \"Finder\" to close every window")
    }

    /// Quits the app when it is running. Asking an app that is not running to
    /// quit would start it first.
    public static func quit(_ app: String) throws {
        try osascript(
            "if application \"\(app)\" is running then tell application \"\(app)\" to quit")
    }
}
