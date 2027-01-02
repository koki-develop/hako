import Foundation

/// The browser that says nothing of its pages to an app which reads the screen. It is on the Macs
/// of CI.
public final class Firefox {
    private static let identifier = "org.mozilla.firefox"

    /// Opens the page in it, with nothing of an earlier time, and waits until the page is there.
    public init(html: String, ready title: String) async throws {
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
        // Started as a process, it stays behind the app in front. It keeps what `open` was given
        // to write to, which `run` would wait for the end of.
        let open = Process()
        open.executableURL = URL(filePath: "/usr/bin/open")
        open.arguments = [
            "-n", "-b", Self.identifier, "--args",
            "-profile", profile.path, "-no-remote", page.absoluteString,
        ]
        open.standardOutput = FileHandle.nullDevice
        open.standardError = FileHandle.nullDevice
        try open.run()
        do {
            try await wait(for: "the page in Firefox", seen: Evidence.onScreenWindows()) {
                guard let process = try Desktop.processes(of: Self.identifier).first else {
                    return false
                }
                return try Desktop.isInFront(process)
                    && ScreenWindow.onScreen().contains { $0.title.hasPrefix(title) }
            }
        } catch {
            quit()
            throw error
        }
        // Nothing says when the page has the keyboard.
        try await pause(.seconds(2), while: "the page takes the keyboard")
    }

    /// Asked to quit, it can ask back.
    public func quit() {
        for process in (try? Desktop.processes(of: Self.identifier)) ?? [] {
            kill(process, SIGKILL)
        }
    }
}
