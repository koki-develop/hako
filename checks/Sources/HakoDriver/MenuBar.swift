import ApplicationServices
import Foundation

/// Hako's icon in the menu bar and its menu.
public enum MenuBar {
    public struct Item: CustomStringConvertible {
        public let title: String
        public let isEnabled: Bool
        /// In points from the top left of the screens.
        public let frame: CGRect

        public var description: String { isEnabled ? title : "\(title) (disabled)" }
    }

    /// Where the icon is, in points from the top left of the screens.
    public static func iconFrame(of hako: Hako) -> CGRect? {
        icon(of: hako).map(Accessibility.frame)
    }

    /// Clicks the icon, and returns the items of the menu that opens.
    public static func open(_ hako: Hako) async throws -> [Item] {
        guard let frame = iconFrame(of: hako) else {
            throw CheckFailure("Hako has no icon in the menu bar")
        }
        try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
        // The menu fades in, and its items are where they will be from the start.
        try await pause(.seconds(1))
        let items = items(of: hako)
        try check(!items.isEmpty, "the menu of Hako has no items")
        return items
    }

    /// The items of the menu, opened to read them and closed again.
    public static func look(_ hako: Hako) async throws -> [Item] {
        let items = try await open(hako)
        try await Keyboard.press(.escape)
        try await pause(.milliseconds(500))
        return items
    }

    /// Opens the menu and clicks the item with the title.
    public static func choose(_ title: String, in hako: Hako) async throws {
        let items = try await open(hako)
        guard let item = items.first(where: { $0.title == title && $0.isEnabled }) else {
            try await Keyboard.press(.escape)
            throw CheckFailure("the menu of Hako has no \"\(title)\" to press: \(items)")
        }
        try await Pointer.click(at: CGPoint(x: item.frame.midX, y: item.frame.midY))
    }

    private static func icon(of hako: Hako) -> AXUIElement? {
        let app = AXUIElementCreateApplication(hako.pid)
        guard let bar = Accessibility.attribute(app, "AXExtrasMenuBar") else { return nil }
        return Accessibility.children(bar as! AXUIElement).first
    }

    /// The separators have no title.
    private static func items(of hako: Hako) -> [Item] {
        guard let menu = icon(of: hako).flatMap({ Accessibility.children($0).first }) else {
            return []
        }
        return Accessibility.children(menu).compactMap { item in
            guard let title = Accessibility.attribute(item, "AXTitle") as? String, !title.isEmpty
            else { return nil }
            return Item(
                title: title,
                isEnabled: Accessibility.attribute(item, "AXEnabled") as? Bool ?? false,
                frame: Accessibility.frame(item))
        }
    }
}
