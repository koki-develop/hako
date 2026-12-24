import ApplicationServices
import Foundation

/// The window of the Bots.
public enum BotsWindow: OrdinaryWindow {
    public static let title = "Hako Bots"
    public static let label = "bots"

    public static func isWhole(_ hako: Hako) -> Bool {
        box(in: hako) != nil
    }

    /// The texts in it, from the top.
    public static func texts(in hako: Hako) -> [String] {
        window(of: hako).map { all("AXStaticText", in: $0).map(words) } ?? []
    }

    /// What is written in the box to write in.
    public static func written(in hako: Hako) -> String? {
        box(in: hako).flatMap { Accessibility.attribute($0, "AXValue") as? String }
    }

    /// Where the box to write in is, in points from the top left of the screens.
    public static func boxFrame(in hako: Hako) throws -> CGRect {
        guard let box = box(in: hako) else {
            throw CheckFailure("the window of the Bots has no box to write in")
        }
        return Accessibility.frame(box)
    }

    private static func box(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { all("AXTextArea", in: $0).first }
    }
}
