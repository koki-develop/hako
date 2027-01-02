import ApplicationServices
import Foundation

/// The browser that says nothing of its pages to an app which reads the screen. It is on the Macs
/// of CI.
public final class Firefox {
    private let process = Process()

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
        // Opened through Launch Services, macOS would ask first whether to, as it was downloaded.
        process.executableURL = URL(filePath: "/Applications/Firefox.app/Contents/MacOS/firefox")
        process.arguments = ["-profile", profile.path, "-no-remote", page.absoluteString]
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        try process.run()
        let app = AXUIElementCreateApplication(process.processIdentifier)
        do {
            try await wait(for: "the page in Firefox", seen: Evidence.onScreenWindows()) {
                guard ScreenWindow.onScreen().contains(where: { $0.title.hasPrefix(title) }) else {
                    return false
                }
                // Started like this, it stays behind the app in front.
                AXUIElementSetAttributeValue(app, "AXFrontmost" as CFString, kCFBooleanTrue)
                return try Desktop.isInFront(process.processIdentifier)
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
        kill(process.processIdentifier, SIGKILL)
    }
}
