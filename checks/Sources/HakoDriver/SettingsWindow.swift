import ApplicationServices
import Foundation

/// The window of the settings.
public enum SettingsWindow: OrdinaryWindow {
    public static let title = "Hako の設定"
    public static let label = "settings"

    /// The categories, each by its name in the list on the left. The settings
    /// open with the first.
    public enum Category: String, CaseIterable, Sendable {
        case general = "一般"
        case apps = "アプリ"
        case clipboardHistory = "クリップボード履歴"
        case emoji = "絵文字と記号"
        case windows = "ウィンドウ"
    }

    /// The settings that are a hotkey, each by its name.
    public enum Hotkey: String, Sendable {
        case launcher = "ランチャーを開く"
        case clipboardHistory = "履歴を開く"
        case emoji = "絵文字と記号を開く"
        case switcher = "ウィンドウを切り替える"
        case leftHalf = "左半分"
        case rightHalf = "右半分"
    }

    /// The name of the button that leaves an action or an app without its hotkey.
    public static let removesHotkey = "ホットキーを解除"

    public static func isWhole(_ hako: Hako) -> Bool {
        Category.allCases.contains { shows($0, in: hako) }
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
        case .clipboardHistory: hotkey(.clipboardHistory, in: hako) != nil
        case .emoji: hotkey(.emoji, in: hako) != nil
        case .windows: hotkey(.leftHalf, in: hako) != nil
        }
    }

    /// Clicks the emoji with the color of the skin that is called so.
    public static func pressTone(_ name: String, in hako: Hako) async throws {
        let tones = window(of: hako).map { all("AXRadioButton", in: $0) } ?? []
        guard let tone = tones.first(where: { words(of: $0) == name }) else {
            throw CheckFailure("the settings have no \(name), only \(tones.map(words))")
        }
        try await click(Accessibility.frame(tone))
        try await wait(for: "\(name) is chosen", in: hako) {
            Accessibility.attribute(tone, "AXValue") as? Int == 1
        }
    }

    /// What is typed in the search of the apps.
    public static func searched(in hako: Hako) -> String? {
        window(of: hako).flatMap { all("AXTextField", in: $0).first }
            .flatMap { Accessibility.attribute($0, "AXValue") as? String }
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

    /// The buttons of the group that lists the apps, without those that remove a hotkey.
    private static func rows(in hako: Hako) -> [AXUIElement] {
        let groups = window(of: hako).map { all("AXGroup", in: $0) } ?? []
        let list = groups.first { words(of: $0) == Category.apps.rawValue }
        return list.map { all("AXButton", in: $0) }?.filter { words(of: $0) != removesHotkey } ?? []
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

    /// Whether the switch for the AI features is on, or nil while there is none.
    public static func aiFeatures(in hako: Hako) -> Bool? {
        (aiSwitch(in: hako).flatMap { Accessibility.attribute($0, "AXValue") } as? NSNumber)?
            .boolValue
    }

    /// Clicks the switch for the AI features.
    public static func pressAiFeatures(in hako: Hako) async throws {
        guard let control = aiSwitch(in: hako) else {
            throw CheckFailure("the settings have no switch for the AI features")
        }
        try await click(Accessibility.frame(control))
    }

    /// Presses it as assistive technology does, which works while another window is over it.
    public static func pressCoveredAiFeatures(in hako: Hako) throws {
        guard let control = aiSwitch(in: hako) else {
            throw CheckFailure("the settings have no switch for the AI features")
        }
        let pressed = AXUIElementPerformAction(control, kAXPressAction as CFString)
        try check(
            pressed == .success,
            "the switch for the AI features was not pressed: \(pressed.rawValue)")
    }

    private static func aiSwitch(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { window in
            all("AXCheckBox", in: window).first { words(of: $0) == "AI 機能" }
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

    /// What the hotkey reads as, or what it says while it waits for keys. Nil
    /// while there is none to press, as in another category.
    public static func hotkey(_ hotkey: Hotkey = .launcher, in hako: Hako) -> String? {
        button(of: hotkey, in: hako).map {
            words(of: $0).dropFirst(hotkey.rawValue.count).trimmingCharacters(in: .whitespaces)
        }
    }

    /// Clicks the hotkey.
    public static func pressHotkey(_ hotkey: Hotkey = .launcher, in hako: Hako) async throws {
        try await click(try hotkeyFrame(hotkey, in: hako))
    }

    /// Where the hotkey is, in points from the top left of the screens.
    public static func hotkeyFrame(_ hotkey: Hotkey = .launcher, in hako: Hako) throws -> CGRect {
        guard let button = button(of: hotkey, in: hako) else {
            throw CheckFailure("the settings have no hotkey \"\(hotkey.rawValue)\" to press")
        }
        return Accessibility.frame(button)
    }

    private static func button(of hotkey: Hotkey, in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { window in
            all("AXButton", in: window).first { words(of: $0).hasPrefix(hotkey.rawValue) }
        }
    }

    /// How long the clipboard history is kept, by its name in the menu. Nil while
    /// another category shows.
    public static func period(in hako: Hako) -> String? {
        periodMenu(in: hako).flatMap { Accessibility.attribute($0, "AXValue") as? String }
    }

    /// Where that is, in points from the top left of the screens.
    public static func periodFrame(in hako: Hako) throws -> CGRect {
        guard let menu = periodMenu(in: hako) else {
            throw CheckFailure("the settings do not say how long the history is kept")
        }
        return Accessibility.frame(menu)
    }

    /// Whether the keyboard works on it.
    public static func isOnPeriod(in hako: Hako) -> Bool {
        periodMenu(in: hako).flatMap { Accessibility.attribute($0, "AXFocused") as? Bool } == true
    }

    /// Clicks it, which opens its menu. The pointer stays over the one that is
    /// chosen, from where the keys go on: away from the menu, none is selected.
    public static func pressPeriod(in hako: Hako) async throws {
        let frame = try periodFrame(in: hako)
        try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
    }

    private static func periodMenu(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { Accessibility.find("AXPopUpButton", in: $0) }
    }

    public static func pressRepository(in hako: Hako) async throws {
        try await press("GitHub", in: hako)
    }

    /// Clicks the button that makes a file of the log.
    public static func pressLog(in hako: Hako) async throws {
        try await press("ログ Finder に表示", in: hako)
    }

    private static func control(in hako: Hako) -> AXUIElement? {
        window(of: hako).flatMap { Accessibility.find("AXCheckBox", in: $0) }
    }
}
