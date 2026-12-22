import ApplicationServices
import Foundation

/// The window of the settings: what it shows, and pressing what is in it.
public enum SettingsWindow {
    /// What it says in its title bar, which only assistive technology reads.
    private static let title = "Hako の設定"
    /// The name of the setting that is the hotkey of the launcher.
    private static let hotkeyName = "ランチャーを開く"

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
    /// macOS then has Hako as the app in front too, which hiding it needs to
    /// give the keyboard to the app before it.
    public static func waitInFront(_ hako: Hako, _ what: String) async throws {
        try await wait(
            for: what, in: hako,
            seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")\n"
                + Evidence.onScreenWindows()
        ) {
            try isInFront(hako) && launchAtLogin(in: hako) != nil
                && Desktop.frontmostApp() == "hako"
        }
        try check(
            try Record.count("the page of the settings was not ready") == 0,
            "\(what): the window showed without waiting for its page")
    }

    /// Presses the button that closes the window as assistive technology does,
    /// which macOS does not take for the user touching the mouse.
    public static func close(_ hako: Hako) throws {
        guard let window = window(of: hako),
            let button = Accessibility.attribute(window, "AXCloseButton")
        else { throw CheckFailure("the settings have no button that closes them") }
        let pressed = AXUIElementPerformAction(
            button as! AXUIElement, kAXPressAction as CFString)
        try check(pressed == .success, "the settings were not closed: \(pressed.rawValue)")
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

    /// What the hotkey of the launcher reads as, or what it says while it waits
    /// for keys. Nil while there is none to press.
    public static func hotkey(in hako: Hako) -> String? {
        window(of: hako).flatMap(hotkeyButton).map(hotkeyWords)
    }

    /// Clicks the hotkey of the launcher.
    public static func pressHotkey(in hako: Hako) async throws {
        try await click(try hotkeyFrame(in: hako))
    }

    /// Where the hotkey of the launcher is, in points from the top left of the
    /// screens.
    public static func hotkeyFrame(in hako: Hako) throws -> CGRect {
        guard let button = window(of: hako).flatMap(hotkeyButton) else {
            throw CheckFailure("the settings have no hotkey to press")
        }
        return Accessibility.frame(button)
    }

    /// What is said under the hotkey of keys that cannot be it, or nil when
    /// nothing is.
    public static func refusal(in hako: Hako) -> String? {
        window(of: hako).flatMap { window in
            all("AXStaticText", in: window).map(words).first { $0.hasSuffix("使えないキーです") }
        }
    }

    private static func hotkeyButton(in window: AXUIElement) -> AXUIElement? {
        all("AXButton", in: window).first { words(of: $0).hasPrefix(hotkeyName) }
    }

    private static func hotkeyWords(_ button: AXUIElement) -> String {
        words(of: button).dropFirst(hotkeyName.count)
            .trimmingCharacters(in: .whitespaces)
    }

    public static func pressRepository(in hako: Hako) async throws {
        try await click(try buttonFrame("GitHub", in: hako))
    }

    /// The name of what the keyboard works on in the window, or what kind of
    /// thing it is when it has none.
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
