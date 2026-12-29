import ApplicationServices
import Foundation

/// A window of Hako besides the launcher, which is an ordinary window of a Mac
/// app: where it is, what it shows, and pressing what is in it.
public protocol OrdinaryWindow {
    /// What it says in its title bar, which only assistive technology reads.
    static var title: String { get }
    /// What the record calls it.
    static var label: String { get }
    /// Whether its page shows what can be pressed.
    static func isWhole(_ hako: Hako) -> Bool
}

extension OrdinaryWindow {
    /// The window on the screen, however many there are of it.
    public static func windows(of hako: Hako) -> [ScreenWindow] {
        ScreenWindow.onScreen().filter {
            $0.pid == hako.pid && $0.layer == 0 && $0.title == title
        }
    }

    /// Whether it shows once, in front of the windows of the other apps and of
    /// Hako, and has the keyboard.
    public static func isInFront(_ hako: Hako) -> Bool {
        let front = ScreenWindow.onScreen().first { $0.layer == 0 }
        let shown = windows(of: hako)
        return shown.count == 1 && front?.id == shown.first?.id && hasKeyboard(hako)
    }

    /// Waits until it shows in front with the keyboard, and is whole. macOS then
    /// has Hako as the app in front too, which hiding it needs to give the
    /// keyboard to the app before it.
    public static func waitInFront(_ hako: Hako, _ what: String) async throws {
        try await wait(
            for: what, in: hako,
            seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")\n"
                + Evidence.onScreenWindows()
        ) {
            isInFront(hako) && isWhole(hako) && Desktop.isInFront("hako")
        }
        try check(
            try Record.count("the page of \(label) did not draw within") == 0,
            "\(what): the window showed without waiting for its page")
    }

    /// Presses the button that closes the window as assistive technology does,
    /// which macOS does not take for the user touching the mouse.
    public static func close(_ hako: Hako) throws {
        guard let window = window(of: hako),
            let button = Accessibility.attribute(window, "AXCloseButton")
        else { throw CheckFailure("\(title) has no button that closes it") }
        let pressed = AXUIElementPerformAction(
            button as! AXUIElement, kAXPressAction as CFString)
        try check(pressed == .success, "\(title) was not closed: \(pressed.rawValue)")
    }

    /// Waits until the window is closed.
    public static func waitClosed(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: Evidence.onScreenWindows()) {
            window(of: hako) == nil && windows(of: hako).isEmpty
        }
    }

    /// Where the window is, in points from the top left of the screens.
    public static func frame(of hako: Hako) throws -> CGRect {
        guard let window = windows(of: hako).first else {
            throw CheckFailure("\(title) is not showing to be measured")
        }
        return window.frame
    }

    /// Moves the window so that its top left corner is there, and waits until it is.
    public static func move(to corner: CGPoint, in hako: Hako) async throws {
        var origin = corner
        guard let window = window(of: hako), let position = AXValueCreate(.cgPoint, &origin)
        else { throw CheckFailure("\(title) has no window to move") }
        let moved = AXUIElementSetAttributeValue(window, "AXPosition" as CFString, position)
        try check(moved == .success, "\(title) was not moved: \(moved.rawValue)")
        try await wait(
            for: "\(title) is at \(corner)", in: hako,
            seen: "\((try? frame(of: hako)) ?? .null)"
        ) {
            try frame(of: hako).origin == corner
        }
    }

    /// Moves the window there, makes it as large, and waits until it is.
    public static func place(_ frame: CGRect, in hako: Hako) async throws {
        try await move(to: frame.origin, in: hako)
        var size = frame.size
        guard let window = window(of: hako), let extent = AXValueCreate(.cgSize, &size)
        else { throw CheckFailure("\(title) has no window to make another size") }
        let made = AXUIElementSetAttributeValue(window, "AXSize" as CFString, extent)
        try check(made == .success, "\(title) takes no size: \(made.rawValue)")
        try await wait(
            for: "\(title) is \(frame)", in: hako,
            seen: "\((try? Self.frame(of: hako)) ?? .null)"
        ) {
            try Self.frame(of: hako) == frame
        }
    }

    /// Puts the window in the Dock, and waits until it is there.
    public static func putInTheDock(_ hako: Hako) async throws {
        guard let window = window(of: hako) else {
            throw CheckFailure("\(title) has no window to put in the Dock")
        }
        let put = AXUIElementSetAttributeValue(
            window, "AXMinimized" as CFString, kCFBooleanTrue)
        try check(put == .success, "\(title) was not put in the Dock: \(put.rawValue)")
        try await wait(for: "\(title) is in the Dock", in: hako) { isInTheDock(hako) }
    }

    /// Whether the window is in the Dock, and off the screen.
    public static func isInTheDock(_ hako: Hako) -> Bool {
        let isPutAway = window(of: hako).flatMap { Accessibility.attribute($0, "AXMinimized") }
        return isPutAway as? Bool == true && windows(of: hako).isEmpty
    }

    /// The name of what the keyboard works on in Hako, or what kind of thing it is
    /// when it has none.
    public static func focused(in hako: Hako) -> String {
        let app = AXUIElementCreateApplication(hako.pid)
        guard let element = Accessibility.attribute(app, "AXFocusedUIElement") else {
            return "nothing"
        }
        let name = words(of: element as! AXUIElement)
        let role = Accessibility.attribute(element as! AXUIElement, "AXRole") as? String
        return name.isEmpty ? role ?? "?" : name
    }

    /// Where the text is, in points from the top left of the screens.
    public static func textFrame(_ text: String, in hako: Hako) throws -> CGRect {
        try frame(["AXStaticText"], saying: text, in: hako)
    }

    /// Where the button with the name is, in points from the top left of the
    /// screens.
    public static func buttonFrame(_ name: String, in hako: Hako) throws -> CGRect {
        try frame(["AXButton"], saying: name, in: hako)
    }

    /// Clicks the button with the name.
    public static func press(_ name: String, in hako: Hako) async throws {
        try await click(try buttonFrame(name, in: hako))
    }

    /// Double-clicks the button with the name.
    public static func pressTwice(_ name: String, in hako: Hako) async throws {
        let frame = try buttonFrame(name, in: hako)
        try await Pointer.doubleClick(at: CGPoint(x: frame.midX, y: frame.midY))
        try await Pointer.park()
    }

    private static func frame(_ roles: [String], saying words: String, in hako: Hako) throws
        -> CGRect
    {
        guard let window = window(of: hako) else {
            throw CheckFailure("\(title) is not there to be read")
        }
        let found = roles.flatMap { all($0, in: window) }
        guard let element = found.first(where: { Self.words(of: $0) == words }) else {
            throw CheckFailure(
                "\(title) has no \(roles[0]) \"\(words)\", only \(found.map(Self.words))")
        }
        return Accessibility.frame(element)
    }

    static func words(of element: AXUIElement) -> String {
        ["AXTitle", "AXValue", "AXDescription"].lazy
            .compactMap { Accessibility.attribute(element, $0) as? String }
            .first { !$0.isEmpty } ?? ""
    }

    static func click(_ frame: CGRect) async throws {
        try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
        try await Pointer.park()
    }

    private static func hasKeyboard(_ hako: Hako) -> Bool {
        let app = AXUIElementCreateApplication(hako.pid)
        guard Accessibility.attribute(app, "AXFrontmost") as? Bool == true,
            let focused = Accessibility.attribute(app, "AXFocusedWindow")
        else { return false }
        return Accessibility.attribute(focused as! AXUIElement, "AXTitle") as? String == title
    }

    static func window(of hako: Hako) -> AXUIElement? {
        Accessibility.children(AXUIElementCreateApplication(hako.pid)).first {
            Accessibility.attribute($0, "AXTitle") as? String == title
        }
    }

    static func all(_ role: String, in element: AXUIElement) -> [AXUIElement] {
        let below = Accessibility.children(element).flatMap { all(role, in: $0) }
        let found = Accessibility.attribute(element, "AXRole") as? String == role
        return found ? [element] + below : below
    }
}
