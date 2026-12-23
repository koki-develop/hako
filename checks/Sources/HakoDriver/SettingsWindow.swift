import ApplicationServices
import Foundation

/// The window of the settings.
public enum SettingsWindow: OrdinaryWindow {
    public static let title = "Hako の設定"
    public static let label = "settings"
    /// The name of the setting that is the hotkey of the launcher.
    private static let hotkeyName = "ランチャーを開く"

    /// The categories, each by its name in the list on the left. The settings
    /// open with the first.
    public enum Category: String, Sendable {
        case general = "一般"
        case hotkeys = "ホットキー"
    }

    public static func isWhole(_ hako: Hako) -> Bool {
        shows(.general, in: hako) || shows(.hotkeys, in: hako)
    }

    /// Clicks the category in the list, and waits for its page.
    public static func show(_ category: Category, in hako: Hako) async throws {
        try await press(category.rawValue, in: hako)
        try await waitShown(category, hako, "\(category.rawValue) is pressed")
    }

    /// Waits until the page of the category shows.
    public static func waitShown(_ category: Category, _ hako: Hako, _ why: String) async throws {
        try await wait(for: "\(why): the settings show \(category.rawValue)", in: hako) {
            shows(category, in: hako)
        }
    }

    private static func shows(_ category: Category, in hako: Hako) -> Bool {
        switch category {
        case .general: launchAtLogin(in: hako) != nil
        case .hotkeys: hotkey(in: hako).map { !$0.isEmpty } ?? false
        }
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
    /// for keys. Nil while there is none to press, as in another category.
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
