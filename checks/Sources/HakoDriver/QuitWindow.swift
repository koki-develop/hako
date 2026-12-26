/// The window that asks before Hako quits while a Bot is at work.
public enum QuitWindow: AskingWindow {
    public static let title = "Hako を終了"
    public static let label = "quit"

    /// Waits until it asks, in front with the keyboard, and the user has seen it.
    public static func waitAsks(_ hako: Hako) async throws {
        try await waitAsks("実行中の Bot があります", hako)
    }
}
