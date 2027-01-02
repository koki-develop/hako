import ApplicationServices

/// The window to translate in.
public enum TranslationWindow: OrdinaryWindow {
    public static let title = "翻訳"
    public static let label = "translation"

    public static func isWhole(_ hako: Hako) -> Bool {
        written(in: hako) != nil
    }

    /// What the user wrote.
    public static func written(in hako: Hako) -> String? {
        box(in: hako).flatMap { Accessibility.attribute($0, "AXValue") as? String }
    }

    /// What of it is selected.
    public static func selected(in hako: Hako) -> String? {
        box(in: hako).flatMap { Accessibility.attribute($0, "AXSelectedText") as? String }
    }

    /// The texts in it, from the top.
    public static func texts(in hako: Hako) -> [String] {
        window(of: hako).map { all("AXStaticText", in: $0).map(words) } ?? []
    }

    private static func box(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { Accessibility.find("AXTextArea", in: $0) }
    }
}
