import Foundation

/// The browser that says nothing of its pages to an app which reads the screen. It is on the Macs
/// of CI.
public enum Firefox {
    private static let identifier = "org.mozilla.firefox"

    /// Opens the page in it, with nothing of an earlier time, and waits until the page is there.
    public static func open(html: String, ready title: String) async throws {
        let folder = FileManager.default.temporaryDirectory
            .appending(path: "hako-firefox-\(UUID().uuidString)")
        let profile = folder.appending(path: "profile")
        try FileManager.default.createDirectory(at: profile, withIntermediateDirectories: true)
        // The pages of the first start would lie over this one.
        let preferences = ["browser.preonboarding.enabled", "browser.aboutwelcome.enabled"]
        let lines = preferences.map { "user_pref(\"\($0)\", false);\n" }
        try Data(lines.joined().utf8).write(to: profile.appending(path: "user.js"))
        let page = folder.appending(path: "page.html")
        try Data(html.utf8).write(to: page)
        try run(
            "/usr/bin/open",
            [
                "-n", "-b", identifier, "--args", "-profile", profile.path, "-no-remote",
                page.absoluteString,
            ])
        try await wait(for: "the page in Firefox", seen: Evidence.onScreenWindows()) {
            try Desktop.processes(of: identifier).contains { try Desktop.isInFront($0) }
                && ScreenWindow.onScreen().contains { $0.title.hasPrefix(title) }
        }
        // Nothing says when the page has the keyboard.
        try await pause(.seconds(2), while: "the page takes the keyboard")
    }

    public static func quit() throws {
        try Desktop.quit(identifier)
    }
}
