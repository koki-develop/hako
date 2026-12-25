import ApplicationServices

/// The window that asks before an extension is installed.
public enum InstallWindow: OrdinaryWindow {
    public static let title = "拡張機能をインストール"
    public static let label = "install"

    public static func isWhole(_ hako: Hako) -> Bool {
        !heading(in: hako).isEmpty && !buttons(in: hako).isEmpty
    }

    /// What it asks, or says.
    public static func heading(in hako: Hako) -> String {
        guard let window = window(of: hako) else { return "" }
        return all("AXHeading", in: window).map { heading in
            let own = words(of: heading)
            return own.isEmpty ? all("AXStaticText", in: heading).map(words).joined() : own
        }.joined()
    }

    public static func buttons(in hako: Hako) -> [String] {
        guard let window = window(of: hako) else { return [] }
        return all("AXButton", in: window).map(words).filter { !$0.isEmpty }
    }

    /// Waits until it asks that, in front with the keyboard, and the user has seen it: a key
    /// pressed as it shows does nothing.
    public static func waitAsks(_ question: String, _ hako: Hako) async throws {
        try await waitInFront(hako, "the window shows: \(question)")
        try await wait(for: "it says \(question)", in: hako, seen: heading(in: hako)) {
            heading(in: hako) == question
        }
        try await pause(.seconds(1), while: "the user reads it")
    }
}
