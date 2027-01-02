import ApplicationServices

/// The card with the translation of what is selected in another app.
public enum TranslationCard {
    private static let panel = "translationCard"

    /// Over the windows other apps keep in front of the rest, as the launcher is.
    private static let layer = 5

    /// Where it is, on the screen and not clear.
    public static func frame(of hako: Hako) -> CGRect? {
        guard let window = Accessibility.window(of: hako, panel) else { return nil }
        let at = Accessibility.frame(window)
        return ScreenWindow.onScreen().first {
            $0.pid == hako.pid && $0.layer == layer && $0.alpha >= 0.99 && $0.frame == at
        }?.frame
    }

    /// The texts in it, from the top.
    public static func texts(in hako: Hako) -> [String] {
        Accessibility.window(of: hako, panel).map {
            all("AXStaticText", in: $0).compactMap {
                Accessibility.attribute($0, "AXValue") as? String
            }
        } ?? []
    }

    public static func waitShows(
        _ text: String, _ hako: Hako, _ what: String, timeout: Duration = patience
    ) async throws {
        try await wait(
            for: what, in: hako, timeout: timeout,
            seen: "at \(String(describing: frame(of: hako))): \(texts(in: hako))"
        ) { frame(of: hako) != nil && texts(in: hako).contains(text) }
    }

    public static func waitClosed(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: "\(texts(in: hako))") { frame(of: hako) == nil }
    }

    /// Clicks the button whose name begins with that.
    public static func press(_ name: String, in hako: Hako) async throws {
        let buttons = buttons(in: hako)
        guard let button = buttons.first(where: { Accessibility.name($0).hasPrefix(name) }) else {
            throw CheckFailure("the card has no \(name), only \(buttons.map(Accessibility.name))")
        }
        let at = Accessibility.frame(button)
        try await Pointer.click(at: CGPoint(x: at.midX, y: at.midY))
    }

    /// Until the button can be pressed, which is a moment after all of the text shows.
    public static func waitToPress(_ name: String, in hako: Hako) async throws {
        try await wait(for: "\(name) can be pressed", in: hako, seen: "\(texts(in: hako))") {
            buttons(in: hako).contains {
                Accessibility.name($0).hasPrefix(name)
                    && Accessibility.attribute($0, "AXEnabled") as? Bool == true
            }
        }
    }

    private static func buttons(in hako: Hako) -> [AXUIElement] {
        Accessibility.window(of: hako, panel).map {
            all("AXButton", in: $0) + all("AXPopUpButton", in: $0) + all("AXMenuButton", in: $0)
        } ?? []
    }

    private static func all(_ role: String, in element: AXUIElement) -> [AXUIElement] {
        let below = Accessibility.children(element).flatMap { all(role, in: $0) }
        let found = Accessibility.attribute(element, "AXRole") as? String == role
        return found ? [element] + below : below
    }
}
