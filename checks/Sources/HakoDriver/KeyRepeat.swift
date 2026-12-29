import Foundation

/// How long a key is held down before macOS repeats it, as System Settings sets it
/// under Keyboard.
///
/// What it was is kept in a file before it is changed, and put back at the start and the
/// end of every check (see `withHako`), so a check that was stopped leaves the next one,
/// or the Mac the checks ran on, as it was.
public enum KeyRepeat {
    private static let setting = "InitialKeyRepeat"

    private static var savedFile: URL {
        FileManager.default.temporaryDirectory.appending(path: "hako-checks-key-repeat")
    }

    /// Has macOS wait for minutes before it repeats a key, for a check of an app that goes by
    /// this. A busy Mac can have the check let go of a key more than a second late, and a
    /// short press is a long one then.
    public static func holdOff() async throws {
        if !FileManager.default.fileExists(atPath: savedFile.path) {
            // Nothing when it was never set.
            let saved = (try? run("/usr/bin/defaults", ["read", "-g", setting])) ?? ""
            try Data(saved.utf8).write(to: savedFile)
        }
        // In sixtieths of a second. macOS keeps no more than 32767 of them.
        try write("30000")
        try await wait(
            for: "macOS waits for minutes before it repeats a key",
            seen: "it waits \((try? delay()) ?? -1) seconds"
        ) {
            try delay() > 60
        }
    }

    /// Puts back what it was before a check changed it, if one did.
    public static func restore() async throws {
        guard let saved = try? String(contentsOf: savedFile, encoding: .utf8) else { return }
        try write(saved.isEmpty ? nil : saved)
        try await wait(
            for: "macOS repeats a key as before the check",
            seen: "it waits \((try? delay()) ?? -1) seconds"
        ) {
            try delay() < 60
        }
        try FileManager.default.removeItem(at: savedFile)
    }

    /// The seconds macOS waits, as an app that starts now is told: one that runs already,
    /// such as the checks, goes on with what it was told first.
    private static func delay() throws -> Double {
        let script = "ObjC.import('AppKit'); $.NSEvent.keyRepeatDelay"
        let told = try run("/usr/bin/osascript", ["-l", "JavaScript", "-e", script])
        guard let seconds = Double(told) else {
            throw CheckFailure("macOS does not say how long it waits to repeat a key: \(told)")
        }
        return seconds
    }

    private static func write(_ value: String?) throws {
        if let value {
            try run("/usr/bin/defaults", ["write", "-g", setting, "-int", value])
        } else {
            // 1 is that it is not there.
            try run("/usr/bin/defaults", ["delete", "-g", setting], passing: [0, 1])
        }
        try SystemSettings.apply()
    }
}
