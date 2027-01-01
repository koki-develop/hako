import ApplicationServices

/// The screen of the emoji and the symbols in the launcher, as assistive technology reads it.
public struct EmojiView: CustomStringConvertible {
    /// What the input holds.
    public let input: String
    /// The name of the one the input points at, or nothing when it points at none.
    public let selected: String
    /// Whether the keys at the bottom are there, which they are with one to take.
    public let canTake: Bool

    public var description: String { "input=\(input) selected=\(selected) can_take=\(canTake)" }
}

public enum Emoji {
    /// What the input says while it is empty, which is also what the screen is called.
    public static let placeholder = "絵文字と記号"

    /// What is read of it, or nil while the launcher shows another screen or none.
    public static func view(of hako: Hako) -> EmojiView? {
        guard Launcher.windows(of: hako).count == 1,
            let window = Accessibility.window(of: hako),
            let input = Accessibility.find("AXComboBox", in: window),
            Accessibility.attribute(input, "AXPlaceholderValue") as? String == placeholder
        else { return nil }
        let pointedAt = Accessibility.attribute(input, "AXSelectedChildren") as? [AXUIElement] ?? []
        return EmojiView(
            input: Accessibility.attribute(input, "AXValue") as? String ?? "",
            selected: pointedAt.first.map(Accessibility.name) ?? "",
            canTake: Accessibility.keys(in: hako).contains { $0.name.hasPrefix("貼り付け") })
    }

    /// Waits until it shows, with what the body looks for.
    public static func wait(
        _ hako: Hako, _ what: String, _ holds: (EmojiView) -> Bool = { _ in true }
    ) async throws {
        try await HakoDriver.wait(
            for: what, in: hako,
            seen: """
                \(view(of: hako) as Any), \(Accessibility.view(of: hako)?.placeholder ?? "no input"), \
                \(Launcher.windows(of: hako).count) windows
                """
        ) {
            view(of: hako).map(holds) ?? false
        }
    }

    /// Whether the viewer that macOS opens with the same keys shows.
    public static func viewerShows() -> Bool {
        ScreenWindow.onScreen().contains {
            $0.owner.contains("CharacterPalette") || $0.owner.contains("Character Viewer")
                || $0.owner == "文字ビューア"
        }
    }
}
