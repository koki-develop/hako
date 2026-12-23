import AppKit
import ApplicationServices
import Foundation

/// The look of the Mac in System Settings (light or dark, and the style of the
/// icons), and what may run in the background. The checks run on a runner in
/// English, whose words these are.
public enum SystemSettings {
    private static let identifier = "com.apple.systempreferences"

    /// The heading the buttons of the icon styles are under, in the Appearance
    /// pane.
    private static let iconStyleHeading = "Icon & widget style"

    /// Whether the Mac is in dark.
    public static func isDark() throws -> Bool {
        try osascript(
            "tell application \"System Events\" to tell appearance preferences to get dark mode")
            == "true"
    }

    /// Puts the Mac in dark or in light, as System Settings does.
    public static func setDark(_ dark: Bool) throws {
        try osascript(
            "tell application \"System Events\" to tell appearance preferences"
                + " to set dark mode to \(dark)")
    }

    /// Opens the Appearance pane and waits until its icon styles can be pressed,
    /// then hides System Settings, so that nothing of it is behind the launcher.
    /// macOS 27 says the icon style changed when the pane opens, so a check
    /// opens it before Hako starts.
    public static func openAppearance() throws {
        try run(
            "/usr/bin/open", ["x-apple.systempreferences:com.apple.Appearance-Settings.extension"])
        let end = Date().addingTimeInterval(30)
        while iconStyle("Default") == nil {
            try check(
                Date() < end,
                "System Settings shows no icon style named Default under \"\(iconStyleHeading)\":"
                    + " the Appearance pane is not there, or its layout changed")
            Thread.sleep(forTimeInterval: 0.5)
        }
        try setVisible(false)
    }

    /// Presses the icon style with the name, such as "Tinted" or "Default", in
    /// the Appearance pane that `openAppearance` left hidden, then the choice
    /// under it with the name `variant`, when one is given: how the style takes
    /// light or dark ("Light", "Dark" or "Auto" for Tinted and Clear, "Always"
    /// or "Auto" for Dark). A choice stays when another style is chosen, so a
    /// check that chooses a style names its choice. It hides the pane again.
    public static func chooseIconStyle(_ name: String, _ variant: String? = nil) throws {
        try setVisible(true)
        defer { try? setVisible(false) }
        guard let button = iconStyle(name) else {
            throw CheckFailure(
                "System Settings shows no icon style named \(name) under \"\(iconStyleHeading)\":"
                    + " the Appearance pane is not open, or its layout changed")
        }
        try press(button, name)
        guard let variant else {
            say("ok: chose the icon style \(name)")
            return
        }
        // The choices of a style show once it is chosen.
        let end = Date().addingTimeInterval(5)
        var choice = iconStyleChoice(variant)
        while choice == nil, Date() < end {
            Thread.sleep(forTimeInterval: 0.2)
            choice = iconStyleChoice(variant)
        }
        guard let choice else {
            throw CheckFailure(
                "System Settings shows no choice named \(variant) under the icon style \(name):"
                    + " its layout changed")
        }
        try press(choice, "\(variant) of \(name)")
        say("ok: chose the icon style \(name), \(variant)")
    }

    /// Turns the switch with the name under App Background Activity, in the Login
    /// Items pane, on or off, and quits System Settings. macOS keeps what the
    /// switch was even when what it is for is gone.
    public static func setBackground(_ name: String, _ on: Bool) async throws {
        try run(
            "/usr/bin/open", ["x-apple.systempreferences:com.apple.LoginItems-Settings.extension"])
        try await wait(for: "System Settings shows a switch for \(name)") {
            backgroundSwitch(name) != nil
        }
        if isOn(backgroundSwitch(name)) != on, let found = backgroundSwitch(name) {
            try press(found, name)
        }
        try await wait(for: "the switch for \(name) is \(on ? "on" : "off")") {
            isOn(backgroundSwitch(name)) == on
        }
        try quit()
    }

    private static func isOn(_ element: AXUIElement?) -> Bool? {
        guard let element else { return nil }
        return (Accessibility.attribute(element, "AXValue") as? NSNumber)?.boolValue
    }

    private static func backgroundSwitch(_ name: String) -> AXUIElement? {
        guard let app = process() else { return nil }
        // The button that shows the file in the Finder has the same identifier.
        return find(in: AXUIElementCreateApplication(app)) { element in
            Accessibility.attribute(element, "AXIdentifier") as? String
                == "background-switch-\(name)"
                && Accessibility.attribute(element, "AXSubrole") as? String == "AXSwitch"
        }
    }

    /// Puts the Mac back in the Default icon style, which a runner starts in,
    /// and in light or dark as `dark` says, and quits System Settings. It does
    /// not throw and does not wait for anything to be scheduled, so that it runs
    /// whole when a check fails or runs out of time: what it leaves would be the
    /// next check's Mac.
    public static func restore(dark: Bool) {
        do {
            if iconStyle("Default") == nil {
                try openAppearance()
            }
            try chooseIconStyle("Default")
        } catch {
            say("could not put the icon style back: \(error)")
        }
        do {
            try setDark(dark)
        } catch {
            say("could not put the appearance back: \(error)")
        }
        do {
            try quit()
        } catch {
            say("could not quit System Settings: \(error)")
        }
    }

    public static func quit() throws {
        try Desktop.quit(identifier)
    }

    /// Shows or hides System Settings, without giving it the keyboard.
    private static func setVisible(_ visible: Bool) throws {
        try osascript(
            "tell application \"System Events\" to set visible of process \"System Settings\""
                + " to \(visible)")
        Thread.sleep(forTimeInterval: 0.5)
    }

    /// The button of the icon style with the name: one of the buttons beside the
    /// heading of the icon styles.
    private static func iconStyle(_ name: String) -> AXUIElement? {
        guard let group = iconStyleGroup() else { return nil }
        return Accessibility.children(group).first { element in
            Accessibility.attribute(element, "AXRole") as? String == "AXButton"
                && Accessibility.attribute(element, "AXDescription") as? String == name
        }
    }

    /// The group that holds the heading of the icon styles, their buttons and
    /// the choices of the one chosen.
    private static func iconStyleGroup() -> AXUIElement? {
        guard let app = process(),
            let heading = find(in: AXUIElementCreateApplication(app), where: isIconStyleHeading),
            let group = Accessibility.attribute(heading, "AXParent")
        else { return nil }
        let element: AXUIElement = group as! AXUIElement
        return element
    }

    /// The choice with the name among the ones the chosen icon style shows
    /// under the buttons of the styles.
    private static func iconStyleChoice(_ name: String) -> AXUIElement? {
        guard let group = iconStyleGroup() else { return nil }
        let choices = Accessibility.children(group).filter { element in
            Accessibility.attribute(element, "AXRole") as? String == "AXRadioGroup"
        }
        return choices.flatMap(Accessibility.children).first { radio in
            Accessibility.attribute(radio, "AXRole") as? String == "AXRadioButton"
                && Accessibility.attribute(radio, "AXDescription") as? String == name
        }
    }

    private static func press(_ element: AXUIElement, _ name: String) throws {
        let pressed = AXUIElementPerformAction(element, kAXPressAction as CFString)
        try check(pressed == .success, "System Settings did not take a press on \(name)")
    }

    /// The process of System Settings, while it runs.
    private static func process() -> pid_t? {
        let running = NSRunningApplication.runningApplications(withBundleIdentifier: identifier)
        return running.first?.processIdentifier
    }

    private static func isIconStyleHeading(_ element: AXUIElement) -> Bool {
        Accessibility.attribute(element, "AXRole") as? String == "AXStaticText"
            && Accessibility.attribute(element, "AXValue") as? String == iconStyleHeading
    }

    /// The first element under `element` that `holds`, looking breadth first.
    private static func find(in element: AXUIElement, where holds: (AXUIElement) -> Bool)
        -> AXUIElement?
    {
        var queue = [element]
        var looked = 0
        while !queue.isEmpty, looked < 5000 {
            let next = queue.removeFirst()
            looked += 1
            if holds(next) { return next }
            queue.append(contentsOf: Accessibility.children(next))
        }
        return nil
    }
}

/// The list of the apps that may control others, in System Settings.
extension SystemSettings {
    /// Turns the switch of Hako there, as the user does.
    public static func letHakoControl(_ on: Bool) async throws {
        try await openControl()
        guard let found = control("Hako_Toggle") else { throw CheckFailure("no switch of Hako") }
        let before = Accessibility.attribute(found, "AXValue") as? Int
        if before != (on ? 1 : 0) { try press(found, "the switch of Hako") }
        try await wait(for: "the switch of Hako in System Settings is \(on ? "on" : "off")") {
            control("Hako_Toggle").flatMap { Accessibility.attribute($0, "AXValue") as? Int }
                == (on ? 1 : 0)
        }
    }

    /// Takes Hako off the list with the button under it, as the user does.
    public static func takeHakoOffTheList() async throws {
        try await openControl()
        guard let name = control("Hako_Title") else { throw CheckFailure("no row of Hako") }
        let frame = Accessibility.frame(name)
        try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
        try await pause(.seconds(1), while: "the row is chosen")
        guard
            let button = found({ element in
                Accessibility.attribute(element, "AXRole") as? String == "AXButton"
                    && ["AXTitle", "AXDescription"].contains { name in
                        Accessibility.attribute(element, name) as? String == "Remove"
                    }
            })
        else { throw CheckFailure("no button that removes, but \(buttons())") }
        try press(button, "Remove")
        try await wait(for: "Hako is off the list", seen: Evidence.onScreenWindows()) {
            control("Hako_Title") == nil
        }
    }

    /// The buttons there are, for a try that does not find one.
    private static func buttons() -> [String] {
        guard let app = process() else { return [] }
        return PermissionsWindow.all("AXButton", in: AXUIElementCreateApplication(app)).map {
            button in
            ["AXTitle", "AXDescription", "AXIdentifier"]
                .map { Accessibility.attribute(button, $0) as? String ?? "-" }
                .joined(separator: "|")
        }
    }

    /// Shows the list, once Hako is on it.
    public static func openControl() async throws {
        try run(
            "/usr/bin/open",
            ["x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"])
        try await wait(for: "System Settings lists Hako") { control("Hako_Toggle") != nil }
    }

    private static func control(_ identifier: String) -> AXUIElement? {
        found { Accessibility.attribute($0, "AXIdentifier") as? String == identifier }
    }

    private static func found(_ matches: (AXUIElement) -> Bool) -> AXUIElement? {
        process().flatMap { find(in: AXUIElementCreateApplication($0), where: matches) }
    }
}

/// What macOS shows when an app asks to control others.
public enum ControlPrompt {
    /// The names of the buttons, when it shows.
    public static func buttons() -> [String] {
        elements().compactMap { Accessibility.attribute($0, "AXTitle") as? String }
    }

    public static func deny() throws {
        guard
            let button = elements().first(where: {
                Accessibility.attribute($0, "AXTitle") as? String == "Deny"
            })
        else { throw CheckFailure("macOS does not ask") }
        try check(
            AXUIElementPerformAction(button, kAXPressAction as CFString) == .success,
            "Deny was not pressed")
    }

    private static func elements() -> [AXUIElement] {
        let pids = ScreenWindow.onScreen().filter { $0.owner == "universalAccessAuthWarn" }
            .map(\.pid)
        guard let pid = pids.first else { return [] }
        return PermissionsWindow.all("AXButton", in: AXUIElementCreateApplication(pid))
    }
}
