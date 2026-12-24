import CoreGraphics

/// The notice that something was copied, which Hako leaves at the bottom of the
/// screen as the launcher closes.
public enum Notice {
    /// The layer of its window, which no other window of Hako is on.
    private static let layer = 4

    /// What the record says as Hako makes it.
    public static let made = "the toast shows "

    /// Waits until its page can show it. Something copied before that shows none.
    public static func waitReady(_ hako: Hako) async throws {
        try await Record.wait(
            for: "the notice is ready", in: hako, lines: "the page of the notice is ready")
    }

    /// Its window while it is on the screen, also as it appears and fades away.
    public static func onScreen(of hako: Hako) -> ScreenWindow? {
        ScreenWindow.onScreen().first { $0.pid == hako.pid && $0.layer == layer }
    }

    /// Whether it shows whole.
    public static func isShown(of hako: Hako) -> Bool {
        onScreen(of: hako).map { $0.alpha >= 0.99 } ?? false
    }

    /// Waits until it shows whole, and returns where it is, in points from the top left
    /// of the screens. It stays for about a second after that, so what a check does with
    /// it there comes at once, and `checkStillShown` right after it.
    @discardableResult
    public static func waitShown(_ hako: Hako, _ what: String) async throws -> CGRect {
        var shown: ScreenWindow?
        try await wait(
            for: what, in: hako, every: .milliseconds(20), seen: Evidence.onScreenWindows()
        ) {
            shown = onScreen(of: hako)
            return shown.map { $0.alpha >= 0.99 } ?? false
        }
        return shown!.frame
    }

    public static func checkStillShown(_ hako: Hako, _ what: String) throws {
        try check(isShown(of: hako), "the notice still shows \(what)")
        say("ok: the notice still shows \(what)")
    }

    public static func waitGone(_ hako: Hako, _ what: String) async throws {
        try await wait(
            for: what, in: hako, every: .milliseconds(20), seen: Evidence.onScreenWindows()
        ) {
            onScreen(of: hako) == nil
        }
    }
}
