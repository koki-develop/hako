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
    /// Items pane, on or off, until `isSet` says that macOS has it so, and quits
    /// System Settings. macOS keeps what the switch was even when what it is for
    /// is gone.
    ///
    /// Now and then macOS takes a press back: the switch shows it for a second,
    /// and nothing was set. So what the switch shows is not enough, and a switch
    /// that is not turned five seconds after a press is pressed again, up to three
    /// presses in all. One that turns does so in about a second.
    public static func setBackground(
        _ name: String, _ on: Bool, until isSet: () -> Bool
    ) async throws {
        try run(
            "/usr/bin/open", ["x-apple.systempreferences:com.apple.LoginItems-Settings.extension"])
        try await wait(for: "System Settings shows a switch for \(name)") {
            isOn(backgroundSwitch(name)) != nil
        }
        let clock = ContinuousClock()
        var presses = 0
        var pressed = clock.now
        var shown: Bool?
        try await wait(
            for: "the switch for \(name) is \(on ? "on" : "off")",
            seen:
                "it shows \(shown.map { $0 ? "on" : "off" } ?? "nothing"), pressed \(presses) times"
        ) {
            let found = backgroundSwitch(name)
            shown = isOn(found)
            guard let found, let shown else { return false }
            if shown == on { return isSet() }
            if presses > 0, clock.now - pressed < .seconds(5) { return false }
            try check(presses < 3, "\(presses) presses did not turn the switch for \(name)")
            try press(found, name)
            presses += 1
            pressed = clock.now
            return false
        }
        for press in 1..<max(presses, 1) {
            sayAllowed("macOS did not keep press \(press) on the switch for \(name)")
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

    /// What the title of its window says, which is the name of the pane it
    /// shows, or nothing while it has no window.
    public static func title() -> String? {
        guard let app = process(),
            let window = Accessibility.children(AXUIElementCreateApplication(app)).first(where: {
                Accessibility.attribute($0, "AXRole") as? String == "AXWindow"
            })
        else { return nil }
        return Accessibility.attribute(window, "AXTitle") as? String
    }

    /// Whether its window has the words in sight.
    public static func shows(_ words: String) -> Bool {
        guard let app = process() else { return false }
        for window in Accessibility.children(AXUIElementCreateApplication(app)) {
            let bounds = Accessibility.frame(window)
            let found = find(in: window) { element in
                ["AXValue", "AXTitle", "AXDescription"].contains {
                    (Accessibility.attribute(element, $0) as? String)?
                        .localizedCaseInsensitiveContains(words) == true
                } && element != window && !Accessibility.frame(element).isEmpty
                    && bounds.contains(
                        CGPoint(
                            x: Accessibility.frame(element).midX,
                            y: Accessibility.frame(element).midY))
            }
            if found != nil { return true }
        }
        return false
    }

    /// How many sheets its windows have open.
    public static func sheets() -> Int {
        guard let app = process() else { return 0 }
        return Accessibility.children(AXUIElementCreateApplication(app))
            .flatMap(Accessibility.children)
            .filter { Accessibility.attribute($0, "AXRole") as? String == "AXSheet" }.count
    }

    public static func open(_ address: String) throws {
        try run("/usr/bin/open", [address])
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
