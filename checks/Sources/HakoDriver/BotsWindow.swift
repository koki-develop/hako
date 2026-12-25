import ApplicationServices
import Foundation

/// The window of the Bots.
public enum BotsWindow: OrdinaryWindow {
    public static let title = "Hako Bots"
    public static let label = "bots"

    public static func isWhole(_ hako: Hako) -> Bool {
        box(in: hako) != nil
    }

    public static func place(_ frame: CGRect, in hako: Hako) throws {
        guard let window = window(of: hako) else { throw CheckFailure("no window of the Bots") }
        var origin = frame.origin
        var size = frame.size
        if let position = AXValueCreate(.cgPoint, &origin),
            let extent = AXValueCreate(.cgSize, &size)
        {
            AXUIElementSetAttributeValue(window, "AXSize" as CFString, extent)
            AXUIElementSetAttributeValue(window, "AXPosition" as CFString, position)
        }
    }

    /// The texts in it, from the top.
    public static func texts(in hako: Hako) -> [String] {
        window(of: hako).map { all("AXStaticText", in: $0).map(words) } ?? []
    }

    /// Where the button is whose words start with `words`, in points from the top left of
    /// the screens. What is between them does not count, as macOS adds spaces of its own.
    /// One that opens a menu (`aria-haspopup`) is a pop-up button to macOS.
    public static func buttonFrame(starting words: String, in hako: Hako) throws -> CGRect {
        let buttons =
            window(of: hako).map { window in
                ["AXButton", "AXPopUpButton"].flatMap { all($0, in: window) }
            } ?? []
        func plain(_ button: AXUIElement) -> String {
            self.words(of: button).filter { !$0.isWhitespace }
        }
        guard let button = buttons.first(where: { plain($0).hasPrefix(words) }) else {
            throw CheckFailure("no button starts with \(words): \(buttons.map(plain))")
        }
        return Accessibility.frame(button)
    }

    /// What is written in the box to write in, without the end of the last line, which
    /// WebKit reads out too.
    public static func written(in hako: Hako) -> String? {
        let value = box(in: hako).flatMap { Accessibility.attribute($0, "AXValue") as? String }
        return value.map { $0.hasSuffix("\n") ? String($0.dropLast()) : $0 }
    }

    /// Where the box to write in is, in points from the top left of the screens.
    public static func boxFrame(in hako: Hako) throws -> CGRect {
        guard let box = box(in: hako) else {
            throw CheckFailure("the window of the Bots has no box to write in")
        }
        return Accessibility.frame(box)
    }

    /// The row that is selected in the list above the box, or nothing when there is none.
    /// The keyboard stays in the box, so this is how VoiceOver finds it. What the keyboard
    /// works on is the box in macOS 26, and the row in the WebKit after it.
    public static func offered(in hako: Hako) -> (name: String, frame: CGRect)? {
        let rows = box(in: hako).flatMap { Accessibility.attribute($0, "AXSelectedChildren") }
        guard let row = (rows as? [AXUIElement])?.first else { return nil }
        return (Accessibility.name(row), Accessibility.frame(row))
    }

    /// It is a combo box while there is a list above it.
    private static func box(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap {
            all("AXTextArea", in: $0).first ?? all("AXComboBox", in: $0).first
        }
    }
}
