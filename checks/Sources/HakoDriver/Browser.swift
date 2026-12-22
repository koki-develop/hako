import AppKit

/// The browser macOS opens a web page in.
public enum Browser {
    /// Whether it is running, and in front of the other apps.
    public static func isInFront() -> Bool {
        running().contains(where: \.isActive)
    }

    public static func quit() {
        for browser in running() {
            browser.terminate()
        }
    }

    private static func running() -> [NSRunningApplication] {
        guard let page = URL(string: "https://github.com"),
            let app = NSWorkspace.shared.urlForApplication(toOpen: page),
            let identifier = Bundle(url: app)?.bundleIdentifier
        else { return [] }
        return NSRunningApplication.runningApplications(withBundleIdentifier: identifier)
    }
}
