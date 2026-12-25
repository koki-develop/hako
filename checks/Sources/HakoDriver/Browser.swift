import AppKit

/// The browser macOS opens a web page in.
public enum Browser {
    /// Whether it is running, and in front of the other apps.
    public static func isInFront() throws -> Bool {
        guard let identifier = identifier() else { return false }
        return try Desktop.processes(of: identifier).contains {
            (try? Desktop.isInFront($0)) == true
        }
    }

    /// Opens the page in it, and waits until the page has the keyboard, which it
    /// says with the title: a browser just started is in front long before.
    public static func open(html: String, ready title: String) async throws {
        let file = FileManager.default.temporaryDirectory
            .appending(path: "hako-page-\(UUID().uuidString).html")
        try Data(html.utf8).write(to: file)
        try open(file)
        try await wait(for: "the page in the browser has the keyboard") {
            try isInFront() && ScreenWindow.onScreen().contains { $0.title == title }
        }
    }

    /// Opens the image in it, alone, and gives it the keyboard with a click.
    public static func open(png: Data) async throws {
        let name = "hako-image-\(UUID().uuidString)"
        let file = FileManager.default.temporaryDirectory.appending(path: "\(name).png")
        try png.write(to: file)
        try open(file)
        var window: ScreenWindow?
        try await wait(for: "the browser shows the image") {
            // The size of the image is in the title as well.
            window = ScreenWindow.onScreen().first { $0.title.hasPrefix(name) }
            return try isInFront() && window != nil
        }
        if let frame = window?.frame {
            try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
            // Nothing says when the image can be copied.
            try await pause(.seconds(1), while: "the browser takes the click")
        }
    }

    private static func open(_ file: URL) throws {
        guard let identifier = identifier() else {
            throw CheckFailure("macOS has no browser")
        }
        try run("/usr/bin/open", ["-b", identifier, file.path])
    }

    public static func quit() throws {
        guard let identifier = identifier() else { return }
        try Desktop.quit(identifier)
    }

    private static func identifier() -> String? {
        URL(string: "https://github.com")
            .flatMap { NSWorkspace.shared.urlForApplication(toOpen: $0) }
            .flatMap { Bundle(url: $0)?.bundleIdentifier }
    }
}
