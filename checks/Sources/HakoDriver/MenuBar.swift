import ApplicationServices
import Foundation

/// Hako's icon in the menu bar and its menu.
public enum MenuBar {
    public struct Item: Equatable, CustomStringConvertible {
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

    /// Where the icon is once it stays there. While Hako starts it is busy, and
    /// macOS moves its icon into place: a click would come late, or miss. The
    /// launcher has drawn at the end of that, or is not waited for any longer.
    public static func settledIconFrame(of hako: Hako) async throws -> CGRect {
        try await Record.waitStarted(hako)
        return try await still("the icon of Hako", in: hako) { iconFrame(of: hako) }
    }

    /// Clicks the icon, and returns the items of the menu once it is open.
    ///
    /// Now and then the menu does not stay open, a few seconds after Hako started. That
    /// fails the check, which says whether the menu opens when the icon is clicked again.
    public static func open(_ hako: Hako) async throws -> [Item] {
        let frame = try await settledIconFrame(of: hako)
        let icon = CGPoint(x: frame.midX, y: frame.midY)
        let front = Desktop.inFrontByNow()
        try await Pointer.click(at: icon)
        do {
            return try await openItems(of: hako)
        } catch {
            say("\(error)\nin front before the click: \(front)\n\(Evidence.onScreenWindows())")
            Evidence.sample(hako, in: FileManager.default.temporaryDirectory)
            if hako.isRunning, !isOpen(hako) {
                do {
                    try await Pointer.click(at: icon)
                    _ = try await openItems(of: hako, timeout: .seconds(5))
                    say("clicked again, the menu of Hako opens and stays")
                    try await Keyboard.press(.escape)
                } catch {
                    say("clicked again: \(error)")
                }
            }
            throw error
        }
    }

    /// The items once the menu is open and they stay in place.
    private static func openItems(of hako: Hako, timeout: Duration = patience) async throws
        -> [Item]
    {
        try await wait(
            for: "the menu of Hako opens", in: hako, timeout: timeout,
            seen: Evidence.onScreenWindows()
        ) { isOpen(hako) }
        let clock = ContinuousClock()
        let opened = clock.now
        var reads: [String] = []
        return try await still("the menu of Hako", in: hako) {
            let items = items(of: hako)
            let first = items.first.map { "\($0.frame)" } ?? "none"
            reads.append(
                "\(first) after \(opened.duration(to: clock.now))"
                    + " with \(Desktop.inFrontByNow()) in front")
            // macOS still tells of the items of a menu that closed, in a corner of the
            // screen, where a click would go to the desktop.
            try check(
                isOpen(hako),
                "the menu of Hako closed by itself; its first item was at "
                    + reads.joined(separator: ", then "))
            return items.isEmpty ? nil : items
        }
    }

    /// Waits until what is read is there and the same twice in a row.
    private static func still<Read: Equatable>(
        _ what: String, in hako: Hako, _ read: () throws -> Read?
    ) async throws -> Read {
        var last: Read?
        try await wait(
            for: "\(what) is there and stays in place", in: hako, every: .milliseconds(500)
        ) {
            let now = try read()
            defer { last = now }
            return now != nil && now == last
        }
        guard let last else { throw CheckFailure("\(what) is gone") }
        return last
    }

    /// Whether a window of Hako is on a layer over the menu bar, where menus are.
    public static func isOpen(_ hako: Hako) -> Bool {
        let menuBar = CGWindowLevelForKey(.statusWindow)
        return ScreenWindow.onScreen().contains { $0.pid == hako.pid && $0.layer > menuBar }
    }

    /// The items of the menu, opened to read them and closed again.
    public static func look(_ hako: Hako) async throws -> [Item] {
        let items = try await open(hako)
        try await Keyboard.press(.escape)
        try await pause(.milliseconds(500))
        return items
    }

    /// Opens the menu and clicks the item with the title. It returns when, as
    /// `Pointer.click` does.
    @discardableResult
    public static func choose(_ title: String, in hako: Hako) async throws -> Double {
        let items = try await open(hako)
        guard let item = items.first(where: { $0.title == title && $0.isEnabled }) else {
            try await Keyboard.press(.escape)
            throw CheckFailure("the menu of Hako has no \"\(title)\" to press: \(items)")
        }
        return try await Pointer.click(at: CGPoint(x: item.frame.midX, y: item.frame.midY))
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
