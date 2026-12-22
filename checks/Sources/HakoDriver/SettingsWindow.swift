import ApplicationServices
import Foundation

/// The window of the settings: what it shows, and pressing what is in it.
public enum SettingsWindow {
    /// What it says in its title bar, which only assistive technology reads.
    private static let title = "Hako の設定"
    /// How wide the list of the categories is, in points.
    private static let sidebar: CGFloat = 200

    /// The windows of the settings on the screen: the ordinary ones of Hako.
    public static func windows(of hako: Hako) -> [ScreenWindow] {
        ScreenWindow.onScreen().filter { $0.pid == hako.pid && $0.layer == 0 }
    }

    /// Whether they show in one window, in front of those of the other apps, and
    /// have the keyboard.
    public static func isInFront(_ hako: Hako) -> Bool {
        let front = ScreenWindow.onScreen().first { $0.layer == 0 }
        return windows(of: hako).count == 1 && front?.pid == hako.pid && hasKeyboard(hako)
    }

    /// Waits until the settings show in front with the keyboard, and are whole.
    public static func waitInFront(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: Evidence.onScreenWindows()) {
            isInFront(hako) && launchAtLogin(in: hako) != nil
        }
        try check(
            try Record.count("the page of the settings was not ready") == 0,
            "\(what): the window showed without waiting for its page")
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
            throw CheckFailure("the settings are not showing to be measured")
        }
        return window.frame
    }

    /// Where the settings of the category are, right of the list.
    public static func pageFrame(of hako: Hako) throws -> CGRect {
        let frame = try frame(of: hako)
        return CGRect(
            x: frame.minX + sidebar, y: frame.minY, width: frame.width - sidebar,
            height: frame.height)
    }

    /// Whether the switch for starting Hako at login is on, or nil while there is
    /// none to press.
    public static func launchAtLogin(in hako: Hako) -> Bool? {
        guard let control = control(in: hako),
            Accessibility.attribute(control, "AXEnabled") as? Bool == true,
            let value = Accessibility.attribute(control, "AXValue") as? NSNumber
        else { return nil }
        return value.boolValue
    }

    /// Clicks the switch for starting Hako at login.
    public static func pressLaunchAtLogin(in hako: Hako) async throws {
        guard let control = control(in: hako) else {
            throw CheckFailure("the settings have no switch to press")
        }
        try await click(Accessibility.frame(control))
    }

    public static func pressRepository(in hako: Hako) async throws {
        try await click(try buttonFrame("GitHub", in: hako))
    }

    /// Where the text is, in points from the top left of the screens.
    public static func textFrame(_ text: String, in hako: Hako) throws -> CGRect {
        try frame("AXStaticText", saying: text, in: hako)
    }

    /// Where the button with the name is, in points from the top left of the
    /// screens.
    public static func buttonFrame(_ name: String, in hako: Hako) throws -> CGRect {
        try frame("AXButton", saying: name, in: hako)
    }

    private static func frame(_ role: String, saying words: String, in hako: Hako) throws
        -> CGRect
    {
        guard let window = window(of: hako) else {
            throw CheckFailure("the settings are not there to be read")
        }
        let found = all(role, in: window)
        guard let element = found.first(where: { Self.words(of: $0) == words }) else {
            throw CheckFailure(
                "the settings have no \(role) \"\(words)\", only \(found.map(Self.words))")
        }
        return Accessibility.frame(element)
    }

    private static func words(of element: AXUIElement) -> String {
        ["AXTitle", "AXValue", "AXDescription"].lazy
            .compactMap { Accessibility.attribute(element, $0) as? String }
            .first { !$0.isEmpty } ?? ""
    }

    private static func click(_ frame: CGRect) async throws {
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

    private static func window(of hako: Hako) -> AXUIElement? {
        Accessibility.children(AXUIElementCreateApplication(hako.pid)).first {
            Accessibility.attribute($0, "AXTitle") as? String == title
        }
    }

    private static func control(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { Accessibility.find("AXCheckBox", in: $0) }
    }

    private static func all(_ role: String, in element: AXUIElement) -> [AXUIElement] {
        let below = Accessibility.children(element).flatMap { all(role, in: $0) }
        let found = Accessibility.attribute(element, "AXRole") as? String == role
        return found ? [element] + below : below
    }
}
