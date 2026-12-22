import AppKit

/// The browser macOS opens a web page in.
public enum Browser {
    /// Whether it is running, and in front of the other apps.
    public static func isInFront() -> Bool {
        running().contains(where: \.isActive)
    }

    /// Opens the page in it, and waits until it is in front.
    public static func open(html: String) async throws {
        let file = FileManager.default.temporaryDirectory
            .appending(path: "hako-page-\(UUID().uuidString).html")
        try Data(html.utf8).write(to: file)
        guard let identifier = identifier() else {
            throw CheckFailure("macOS has no browser")
        }
        try run("/usr/bin/open", ["-b", identifier, file.path])
        try await wait(for: "the browser is in front with the page") { isInFront() }
        try await pause(.seconds(2), while: "the browser shows the page")
    }

    public static func quit() {
        for browser in running() {
            browser.terminate()
        }
    }

    private static func running() -> [NSRunningApplication] {
        identifier().map(NSRunningApplication.runningApplications(withBundleIdentifier:)) ?? []
    }

    private static func identifier() -> String? {
        URL(string: "https://github.com")
            .flatMap { NSWorkspace.shared.urlForApplication(toOpen: $0) }
            .flatMap { Bundle(url: $0)?.bundleIdentifier }
    }
}
