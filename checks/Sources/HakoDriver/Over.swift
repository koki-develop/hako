import CoreGraphics

/// The clipboard history over the launcher, in a window of its own. The launcher shows
/// under it, with what is typed there.
public enum Over {
    /// What assistive technology knows its window by.
    public static let panel = "over"

    /// The layer of its window, which no other window of Hako is on.
    private static let layer = 7

    /// How far it is from the top left corner of the launcher, and how large.
    public static let offset = CGPoint(x: 20, y: 72)
    public static let size = CGSize(width: 750, height: 385)

    /// Its window while it shows. Until its page has drawn it is on the screen clear,
    /// which is not showing.
    public static func window(of hako: Hako) -> ScreenWindow? {
        ScreenWindow.onScreen().first {
            $0.pid == hako.pid && $0.layer == layer && $0.alpha >= 0.99
        }
    }

    /// What assistive technology reads of it, as of the history in the launcher.
    public static func view(of hako: Hako) -> LauncherView? {
        window(of: hako) == nil ? nil : Accessibility.view(of: hako, panel: panel)
    }

    /// Waits until it shows over the launcher, with what it lists.
    public static func waitShown(
        _ hako: Hako, _ what: String, _ lists: (LauncherView) -> Bool = { _ in true }
    ) async throws {
        try await wait(
            for: what, in: hako,
            seen: "\(view(of: hako) as Any), \(Launcher.windows(of: hako).count) launchers"
        ) {
            Launcher.windows(of: hako).count == 1 && view(of: hako).map(lists) == true
        }
    }

    /// Waits until it is gone, and the launcher shows or not.
    public static func waitClosed(_ hako: Hako, _ what: String, launcher shows: Bool = true)
        async throws
    {
        try await wait(
            for: what, in: hako,
            seen: "\(window(of: hako) as Any), \(Launcher.windows(of: hako).count) launchers"
        ) {
            window(of: hako) == nil && Launcher.windows(of: hako).count == (shows ? 1 : 0)
        }
    }
}
