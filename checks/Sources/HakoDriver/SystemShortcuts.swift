import Carbon
import Foundation

/// The shortcuts macOS has itself, and what they open.
public enum SystemShortcuts {
    /// Whether Spotlight shows. Its icon in the menu bar is a window too, on a
    /// higher layer.
    public static func spotlightShows() -> Bool {
        ScreenWindow.onScreen().contains { $0.owner == "Spotlight" && $0.layer < 25 }
    }

    /// Quits Spotlight, which closes it. macOS starts it again.
    public static func quitSpotlight() async throws {
        try run("/usr/bin/killall", ["Spotlight"])
        try await wait(for: "Spotlight is gone from the screen") { !spotlightShows() }
    }

    /// Whether Mission Control shows, which the Dock draws over every window.
    public static func missionControlShows() -> Bool {
        ScreenWindow.onScreen().contains { $0.owner == "Dock" && $0.layer == 18 }
    }

    /// Turns Command+Space for Spotlight on or off, as System Settings does under
    /// Keyboard Shortcuts, and waits until macOS has it so.
    public static func setSpotlight(_ on: Bool) async throws {
        // 64 is "Show Spotlight search". Its parameters are the character, the
        // key and what is held, as NSEvent has it.
        let shortcut = """
            <dict><key>enabled</key><\(on)/><key>value</key><dict><key>parameters</key>\
            <array><integer>32</integer><integer>49</integer><integer>1048576</integer></array>\
            <key>type</key><string>standard</string></dict></dict>
            """
        try run(
            "/usr/bin/defaults",
            [
                "write", "com.apple.symbolichotkeys", "AppleSymbolicHotKeys", "-dict-add", "64",
                shortcut,
            ])
        try run(
            "/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings",
            ["-u"])
        try await wait(
            for: "macOS has Command+Space for Spotlight \(on ? "on" : "off")",
            timeout: .seconds(10)
        ) {
            try has(.space, cmdKey) == on
        }
    }

    private static func has(_ key: Key, _ held: Int) throws -> Bool {
        var list: Unmanaged<CFArray>?
        let status = CopySymbolicHotKeys(&list)
        guard status == noErr, let shortcuts = list?.takeRetainedValue() as? [[String: Any]]
        else { throw CheckFailure("macOS does not list its shortcuts: \(status)") }
        return shortcuts.contains {
            $0[kHISymbolicHotKeyCode as String] as? Int == Int(key.rawValue)
                && $0[kHISymbolicHotKeyModifiers as String] as? Int == held
                && $0[kHISymbolicHotKeyEnabled as String] as? Bool == true
        }
    }
}

/// A hotkey of an app other than Hako: of the checks themselves.
public final class OtherHotkey {
    private var registered: EventHotKeyRef?

    public init(_ key: Key, control: Bool, option: Bool, command: Bool) throws {
        let held =
            (control ? controlKey : 0) | (option ? optionKey : 0) | (command ? cmdKey : 0)
        let status = RegisterEventHotKey(
            UInt32(key.rawValue), UInt32(held), EventHotKeyID(signature: 0x6368_636b, id: 1),
            GetApplicationEventTarget(), 0, &registered)
        try check(status == noErr, "the checks could not register a hotkey: \(status)")
    }

    public func remove() {
        UnregisterEventHotKey(registered)
    }
}
