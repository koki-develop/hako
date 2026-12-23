import ApplicationServices
import Foundation

/// The window of the settings.
public enum SettingsWindow: OrdinaryWindow {
    public static let title = "Hako の設定"
    public static let label = "settings"
    /// The name of the setting that is the hotkey of the launcher.
    private static let hotkeyName = "ランチャーを開く"

    public static func isWhole(_ hako: Hako) -> Bool {
        launchAtLogin(in: hako) != nil
    }

    /// Whether the switch for starting Hako at login is on, or nil while there is
    /// none to press.
    public static func launchAtLogin(in hako: Hako) -> Bool? {
        try? readSwitch(in: hako)
    }

    /// Whether the switch for starting Hako at login is on, once the settings show
    /// it. macOS does not always answer what is in the window of an app.
    public static func shownLaunchAtLogin(in hako: Hako) throws -> Bool {
        try allowing("the switch in the settings could not be read") {
            try readSwitch(in: hako)
        }
    }

    private static func readSwitch(in hako: Hako) throws -> Bool {
        guard let control = control(in: hako) else {
            throw CheckFailure("there is none")
        }
        let enabled = Accessibility.attribute(control, "AXEnabled") as? Bool
        let value = Accessibility.attribute(control, "AXValue") as? NSNumber
        guard enabled == true, let value else {
            throw CheckFailure(
                "it is enabled: \(enabled as Any), and its value: \(value as Any)")
        }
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

    private static func hotkeyButton(in window: AXUIElement) -> AXUIElement? {
        all("AXButton", in: window).first { words(of: $0).hasPrefix(hotkeyName) }
    }

    private static func hotkeyWords(_ button: AXUIElement) -> String {
        words(of: button).dropFirst(hotkeyName.count)
            .trimmingCharacters(in: .whitespaces)
    }

    public static func pressRepository(in hako: Hako) async throws {
        try await press("GitHub", in: hako)
    }

    private static func control(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { Accessibility.find("AXCheckBox", in: $0) }
    }
}
