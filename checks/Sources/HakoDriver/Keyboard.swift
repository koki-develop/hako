import CoreGraphics
import Foundation

/// The keys the checks press, by their key codes.
public enum Key: CGKeyCode, Sendable {
    case a = 0
    case h = 4
    case x = 7
    case c = 8
    case v = 9
    case q = 12
    case w = 13
    case p = 35
    case enter = 36
    case k = 40
    case comma = 43
    case n = 45
    case m = 46
    case tab = 48
    case space = 49
    case backtick = 50
    case delete = 51
    case escape = 53
    case f5 = 96
    case left = 123
    case right = 124
    case down = 125
    case up = 126

    /// What macOS says is held with the key whether it is or not: fn.
    var always: CGEventFlags {
        switch self {
        case .f5, .left, .right, .down, .up: .maskSecondaryFn
        default: []
        }
    }
}

/// Presses keys the way a person does, through the events macOS gets from the
/// keyboard.
public enum Keyboard {
    /// The time between two keys of a person who types fast. When a key is lost
    /// after this, do not make it longer: a person loses that key too. Where macOS
    /// needs more time and does not say when it is done, the check pauses itself.
    static let beforePress: Duration = .milliseconds(150)
    /// As fast as a held key repeats.
    static let repeatInterval: Duration = .milliseconds(30)

    public static func press(_ key: Key, _ flags: CGEventFlags = []) async throws {
        try await pause(beforePress)
        post(key, flags)
    }

    /// Option+Space, which shows and hides the launcher.
    public static func optionSpace() async throws {
        try await press(.space, .maskAlternate)
    }

    /// Presses a key as many times, as fast as a held key repeats.
    public static func press(_ key: Key, _ flags: CGEventFlags = [], times: Int) async throws {
        try await pause(beforePress)
        for _ in 0..<times {
            post(key, flags)
            try await pause(repeatInterval)
        }
    }

    /// Presses keys together as fingers do: Command and the like first, each with
    /// an event of its own, which `press` leaves out, and they are let go last.
    /// The key repeats as many times before that.
    public static func chord(_ key: Key, _ flags: CGEventFlags, repeats: Int = 0) async throws {
        try await hold(flags) {
            post(key, flags, down: true)
            try await pause(repeats == 0 ? .milliseconds(60) : .milliseconds(300))
            for _ in 0..<repeats {
                post(key, flags, down: true, repeats: true)
                try await pause(repeatInterval)
            }
            post(key, flags, down: false)
        }
    }

    /// Holds Command and the like down while the body runs, each with an event of
    /// its own.
    public static func hold(_ flags: CGEventFlags, _ body: () async throws -> Void) async throws {
        let modifiers = [
            (CGEventFlags.maskControl, CGKeyCode(59)), (.maskAlternate, 58), (.maskShift, 56),
            (.maskCommand, 55),
        ].filter { flags.contains($0.0) }
        try await pause(beforePress)
        var held: CGEventFlags = []
        for (flag, code) in modifiers {
            held.insert(flag)
            post(code, held, down: true)
            try await pause(repeatInterval)
        }
        let result: Result<Void, any Error>
        do {
            result = .success(try await body())
        } catch {
            result = .failure(error)
        }
        for (flag, code) in modifiers.reversed() {
            try await pause(repeatInterval)
            held.remove(flag)
            post(code, held, down: false)
        }
        try result.get()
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

    /// Presses the keys with those codes one after another, for what an input method
    /// composes: it takes the keys, and not the characters `type` sends.
    public static func type(codes: [CGKeyCode]) async throws {
        try await pause(beforePress)
        for code in codes {
            for down in [true, false] {
                post(code, [], down: down)
                try await pause(repeatInterval)
            }
        }
    }

    /// Pastes text through the clipboard: Japanese cannot be typed with key
    /// events. The record must not keep it.
    public static func paste(_ text: String, into hako: Hako) async throws {
        try run("/usr/bin/pbcopy", [], input: text)
        hako.remember(pasted: text)
        try await press(.v, .maskCommand)
    }

    private static func post(_ key: Key, _ flags: CGEventFlags) {
        let clock = ContinuousClock()
        var posted: [ContinuousClock.Instant] = []
        for down in [true, false] {
            posted.append(clock.now)
            post(key, flags, down: down)
            usleep(30_000)
        }
        print("probe: \(key) was held down for \(posted[0].duration(to: posted[1]))")
    }

    private static func post(
        _ key: Key, _ flags: CGEventFlags, down: Bool, repeats: Bool = false
    ) {
        post(key.rawValue, flags.union(key.always), down: down, repeats: repeats)
    }

    private static func post(
        _ code: CGKeyCode, _ flags: CGEventFlags, down: Bool, repeats: Bool = false
    ) {
        let source = CGEventSource(stateID: .hidSystemState)
        let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)
        event?.flags = flags
        event?.setIntegerValueField(.keyboardEventAutorepeat, value: repeats ? 1 : 0)
        event?.post(tap: .cghidEventTap)
    }
}
