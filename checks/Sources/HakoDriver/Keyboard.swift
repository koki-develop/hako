import CoreGraphics
import Foundation

/// The keys the checks press, by their key codes.
public enum Key: CGKeyCode {
    case v = 9
    case w = 13
    case o = 31
    case enter = 36
    case p = 35
    case n = 45
    case space = 49
    case escape = 53
}

/// Presses keys the way a person does, through the events macOS gets from the
/// keyboard.
public enum Keyboard {
    /// A moment after the window has changed, as a person presses.
    static let beforePress: Duration = .seconds(1)
    /// As fast as a held key repeats.
    static let repeatInterval: Duration = .milliseconds(30)

    public static func press(_ key: Key, _ flags: CGEventFlags = []) async throws {
        try await pause(beforePress)
        post(key.rawValue, flags)
    }

    /// Option+Space, which shows and hides the launcher.
    public static func optionSpace() async throws {
        try await press(.space, .maskAlternate)
    }

    public static func commandTab() async throws {
        try await pause(beforePress)
        let source = CGEventSource(stateID: .hidSystemState)
        for (key, down, flags) in [
            (55, true, CGEventFlags.maskCommand), (48, true, .maskCommand),
            (48, false, .maskCommand), (55, false, []),
        ] {
            let event = CGEvent(
                keyboardEventSource: source, virtualKey: CGKeyCode(key), keyDown: down)
            event?.flags = flags
            event?.post(tap: .cghidEventTap)
            usleep(150_000)
        }
    }

    /// Presses ctrl and a key as many times, as fast as a held key repeats.
    public static func pressWithControl(_ key: Key, times: Int) async throws {
        try await pause(beforePress)
        for _ in 0..<times {
            post(key.rawValue, .maskControl)
            try await pause(repeatInterval)
        }
    }

    /// Types text a character at a time, each with its own key down and up, as
    /// System Events' keystroke does: the page searches for every one.
    public static func type(_ text: String) async throws {
        try await pause(beforePress)
        let source = CGEventSource(stateID: .hidSystemState)
        for unit in text.utf16 {
            var character = unit
            for down in [true, false] {
                let event = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down)
                event?.flags = []
                event?.keyboardSetUnicodeString(stringLength: 1, unicodeString: &character)
                event?.post(tap: .cghidEventTap)
            }
            try await pause(repeatInterval)
        }
    }

    /// Pastes text through the clipboard: Japanese cannot be typed with key
    /// events. The record must not keep it.
    public static func paste(_ text: String, into hako: Hako) async throws {
        try run("/usr/bin/pbcopy", [], input: text)
        hako.remember(pasted: text)
        try await press(.v, .maskCommand)
    }

    private static func post(_ key: CGKeyCode, _ flags: CGEventFlags) {
        let source = CGEventSource(stateID: .hidSystemState)
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)
            event?.flags = flags
            event?.post(tap: .cghidEventTap)
            usleep(30_000)
        }
    }
}
