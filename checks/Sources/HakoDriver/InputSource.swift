import Carbon
import Foundation

/// What the keyboard types with: a layout, or an input method that composes text.
///
/// What it was is kept in a file before it is changed, and put back at the end of
/// `withJapanese` and at the start of every check (see `withHako`), so a check that
/// was stopped leaves the next one typing as before.
public enum InputSource {
    /// The Japanese of macOS, typed as romaji: the input method, which is turned on
    /// before its mode can be chosen, and the mode that composes Japanese.
    private static let method = "com.apple.inputmethod.Kotoeri.RomajiTyping"
    private static let japanese = "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese"

    private static var savedFile: URL {
        FileManager.default.temporaryDirectory.appending(path: "hako-checks-input-source")
    }

    /// Runs the body with Japanese as what the keyboard types with. What is in front
    /// then has to get the keyboard anew to type with it, as a window does when it
    /// shows.
    public static func withJapanese(_ body: () async throws -> Void) async throws {
        if !FileManager.default.fileExists(atPath: savedFile.path) {
            // What it types with now, then what this turns on.
            var saved = [try await current()]
            for name in [method, japanese] {
                if !(await isOn(name)) { saved.append(name) }
            }
            try Data(saved.joined(separator: "\n").utf8).write(to: savedFile)
        }
        let result: Result<Void, any Error>
        do {
            try await choose(japanese, turningOn: [method])
            result = .success(try await body())
        } catch {
            result = .failure(error)
        }
        try await restore()
        try result.get()
    }

    /// Puts back what the keyboard typed with before a check changed it, and turns off
    /// what the check turned on.
    public static func restore() async throws {
        guard let saved = try? String(contentsOf: savedFile, encoding: .utf8) else { return }
        let names = saved.split(separator: "\n").map(String.init)
        guard let before = names.first else { return }
        try await choose(before, turningOn: [])
        let turnedOn = Array(names.dropFirst())
        await MainActor.run {
            for name in turnedOn.reversed() {
                if let source = source(name) { TISDisableInputSource(source) }
            }
        }
        try FileManager.default.removeItem(at: savedFile)
    }

    /// Whether macOS has it among what the user can choose.
    private static func isOn(_ name: String) async -> Bool {
        await MainActor.run {
            let filter = [kTISPropertyInputSourceID as String: name] as CFDictionary
            // macOS gives no list when nothing is on by that name.
            let on = TISCreateInputSourceList(filter, false)?.takeRetainedValue() as NSArray?
            return (on?.count ?? 0) > 0
        }
    }

    /// What macOS has by that name, turned on or not.
    @MainActor private static func source(_ name: String) -> TISInputSource? {
        let filter = [kTISPropertyInputSourceID as String: name] as CFDictionary
        let all = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as NSArray?
        return (all as? [TISInputSource])?.first
    }

    /// The name of what the keyboard types with now.
    public static func current() async throws -> String {
        try await MainActor.run {
            guard let source = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue(),
                let name = TISGetInputSourceProperty(source, kTISPropertyInputSourceID)
            else {
                throw CheckFailure("what the keyboard types with has no name")
            }
            return Unmanaged<CFString>.fromOpaque(name).takeUnretainedValue() as String
        }
    }

    /// Turns those on and chooses the one, then waits until the keys go through it:
    /// macOS says that it is chosen before they do.
    private static func choose(_ name: String, turningOn others: [String]) async throws {
        let status: OSStatus? = await MainActor.run {
            for other in others + [name] {
                guard let source = source(other) else { return nil }
                let turnedOn = TISEnableInputSource(source)
                guard turnedOn == noErr else { return turnedOn }
                if other == name { return TISSelectInputSource(source) }
            }
            return nil
        }
        try check(status == noErr, "the Mac does not type with \(name) (\(status as Any))")
        try await pause(.milliseconds(700), while: "the keys go through \(name)")
        let now = try await current()
        try check(now == name, "the keyboard types with \(name) (it types with \(now))")
    }
}
