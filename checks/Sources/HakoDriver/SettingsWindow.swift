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
        case apps = "アプリ"
    }

    public static func isWhole(_ hako: Hako) -> Bool {
        shows(.general, in: hako) || shows(.apps, in: hako)
    }

    /// Clicks the category in the list, and waits for its page.
    public static func show(_ category: Category, in hako: Hako) async throws {
        try await press(category.rawValue, in: hako)
        try await waitShown(category, hako, "\(category.rawValue) is pressed")
    }

    /// Waits until the page of the category shows.
    public static func waitShown(_ category: Category, _ hako: Hako, _ why: String) async throws {
        try await wait(for: "the settings show \(category.rawValue) once \(why)", in: hako) {
            shows(category, in: hako)
        }
    }

    private static func shows(_ category: Category, in hako: Hako) -> Bool {
        switch category {
        case .general: launchAtLogin(in: hako) != nil
        case .apps: !apps(in: hako).isEmpty
        }
    }

    /// The rows of the apps, from the top, each as its name and what its hotkey
    /// reads as. Empty while another category shows.
    public static func apps(in hako: Hako) -> [String] {
        rows(in: hako).map(words)
    }

    /// What the hotkey of the app reads as, or what it says while it waits for keys.
    /// Nil while the app is not listed.
    public static func hotkey(ofApp name: String, in hako: Hako) -> String? {
        row(of: name, in: hako).map {
            words(of: $0).dropFirst(name.count).trimmingCharacters(in: .whitespaces)
        }
    }

    /// Where the first row is, in points from the top left of the screens.
    public static func firstAppFrame(in hako: Hako) -> CGRect? {
        rows(in: hako).first.map(Accessibility.frame)
    }

    /// Where the row of the app is, in points from the top left of the screens.
    public static func appFrame(_ name: String, in hako: Hako) throws -> CGRect {
        guard let row = row(of: name, in: hako) else {
            throw CheckFailure("the settings do not list \(name), only \(apps(in: hako))")
        }
        return Accessibility.frame(row)
    }

    /// Clicks the row of the app.
    public static func pressApp(_ name: String, in hako: Hako) async throws {
        try await click(try appFrame(name, in: hako))
    }

    private static func row(of name: String, in hako: Hako) -> AXUIElement? {
        rows(in: hako).first { words(of: $0).hasPrefix("\(name) ") }
    }

    /// The buttons of the group that lists the apps.
    private static func rows(in hako: Hako) -> [AXUIElement] {
        let groups = window(of: hako).map { all("AXGroup", in: $0) } ?? []
        let list = groups.first { words(of: $0) == Category.apps.rawValue }
        return list.map { all("AXButton", in: $0) } ?? []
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
