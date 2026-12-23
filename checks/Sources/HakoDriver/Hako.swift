import AppKit
import Foundation

/// Where Hako's record goes: the file it keeps, or standard error alone when it
/// cannot keep the file.
public enum RecordSource {
    case file
    case standardError
}

/// How Hako is started.
public enum Start {
    /// From its executable, which leaves the app in front where it is, as a start
    /// at login does.
    case executable
    /// Opened, as from the Finder, which brings Hako to the front.
    case opened
    /// As macOS starts it at login.
    case atLogin
    /// By launchd, as at login with the file of Hako 0.3.0 and earlier.
    case launchd
}

/// A running Hako, started from the app under check.
public final class Hako {
    /// The process of Hako, which is another one once Hako has updated itself.
    public private(set) var pid: pid_t
    /// The file Hako's standard error goes to.
    public let standardError: URL
    /// What the checks pasted into the launcher, which the record must not keep.
    public private(set) var pasted: [String] = []
    /// Whether the check opens an app that cannot be opened. Otherwise every app
    /// Hako opened must be recorded as opened.
    public var opensAnAppThatFails = false

    private var running: () -> Bool

    private init(pid: pid_t, standardError: URL, running: @escaping () -> Bool) {
        self.pid = pid
        self.standardError = standardError
        self.running = running
    }

    /// Starts Hako with the arguments.
    public static func start(_ arguments: [String], _ start: Start = .executable) async throws
        -> Hako
    {
        let standardError = FileManager.default.temporaryDirectory
            .appending(path: "hako-stderr-\(UUID().uuidString).txt")
        FileManager.default.createFile(atPath: standardError.path, contents: nil)
        switch start {
        case .executable:
            let process = Process()
            process.executableURL = try HakoApp.executable()
            process.arguments = arguments
            process.standardError = try FileHandle(forWritingTo: standardError)
            try process.run()
            return Hako(pid: process.processIdentifier, standardError: standardError) {
                process.isRunning
            }
        case .opened:
            try run(
                "/usr/bin/open",
                ["--stderr", standardError.path, try HakoApp.bundle().bundlePath, "--args"]
                    + arguments)
            let identifier = try HakoApp.identifier()
            var opened: NSRunningApplication?
            try await wait(for: "Hako runs once it is opened") {
                opened =
                    NSRunningApplication.runningApplications(
                        withBundleIdentifier: identifier
                    ).first { !$0.isTerminated }
                return opened != nil
            }
            guard let pid = opened?.processIdentifier else {
                throw CheckFailure("Hako was opened and has no process")
            }
            return Hako(pid: pid, standardError: standardError) { kill(pid, 0) == 0 }
        case .atLogin:
            try StartAtLogin.open(arguments)
            return try await started(standardError)
        case .launchd:
            try OldLoginItem.start(arguments)
            return try await started(standardError)
        }
    }

    /// The Hako macOS was asked to start, once it runs. Its standard error goes
    /// nowhere the checks can read.
    private static func started(_ standardError: URL) async throws -> Hako {
        var started: pid_t?
        try await wait(for: "macOS starts Hako") {
            started = try processes().first
            return started != nil
        }
        guard let pid = started else { throw CheckFailure("Hako has no process") }
        return Hako(pid: pid, standardError: standardError) { kill(pid, 0) == 0 }
    }

    /// Waits until another process of Hako runs from the same place and the one
    /// followed so far is gone, as when Hako updates itself, and follows that.
    public func waitReplaced(_ what: String, timeout: Duration = patience) async throws {
        let before = pid
        try await wait(
            for: what, timeout: timeout,
            seen: "the processes of Hako: \((try? Self.processes()) ?? [])"
        ) {
            let now = try Self.processes()
            guard now.count == 1, let pid = now.first, pid != before else { return false }
            self.pid = pid
            running = { kill(pid, 0) == 0 }
            return true
        }
    }

    /// The processes that run the app under check.
    private static func processes() throws -> [pid_t] {
        let path = NSRegularExpression.escapedPattern(for: try HakoApp.executable().path)
        // pgrep fails when it finds none.
        let found = (try? run("/usr/bin/pgrep", ["-f", "^\(path)"])) ?? ""
        return found.split(separator: "\n").compactMap { pid_t($0) }
    }

    /// Kills whatever runs the app under check, so that the app can be put there
    /// anew.
    public static func killAll() throws {
        for pid in try processes() {
            kill(pid, SIGKILL)
        }
    }

    public var isRunning: Bool {
        running()
    }

    /// What Hako wrote to standard error so far.
    public var standardErrorText: String {
        (try? String(contentsOf: standardError, encoding: .utf8)) ?? ""
    }

    /// Opens Hako again while it runs, as from the Finder: macOS brings it to the
    /// front and tells it.
    public func openAgain() throws {
        try run("/usr/bin/open", [try HakoApp.bundle().bundlePath])
    }

    func remember(pasted text: String) {
        pasted.append(text)
    }

    /// Stops Hako and waits until it is gone, so that the next Hako can register
    /// the same hotkeys. A Hako that does not stop in a few seconds is killed.
    public func stop() {
        guard isRunning else { return }
        kill(pid, SIGTERM)
        if gone(within: 5) { return }
        say("Hako did not stop in 5 seconds, so it is killed")
        kill(pid, SIGKILL)
        if !gone(within: 5) {
            say("Hako is still running 5 seconds after it was killed")
        }
    }

    /// Whether Hako is gone within as many seconds.
    private func gone(within seconds: TimeInterval) -> Bool {
        let end = Date().addingTimeInterval(seconds)
        while isRunning && Date() < end {
            Thread.sleep(forTimeInterval: 0.1)
        }
        return !isRunning
    }

    /// The record from where it goes.
    public func record(from source: RecordSource) throws -> String? {
        switch source {
        case .file: return try Record.text()
        case .standardError: return standardErrorText
        }
    }

    /// What every check expects of the record: the content security policy
    /// blocked nothing the page needs, and nothing pasted into the launcher was
    /// kept.
    public func checkRecord(from source: RecordSource) throws {
        guard let text = try record(from: source) else {
            throw CheckFailure("there is no record at \(try Record.file().path)")
        }
        var problems: [String] = []
        let blocked = text.split(separator: "\n").filter {
            $0.contains("content security policy blocked")
        }
        if let first = blocked.first {
            problems.append(
                "the content security policy blocked what the page needs"
                    + " (\(blocked.count) lines, the first: \(first))")
        }
        let failed = text.split(separator: "\n").filter { $0.contains("failed to open an app") }
        if let first = failed.first, !opensAnAppThatFails {
            problems.append("an app that opened was recorded as failed (\(first))")
        }
        problems += materialProblems(text)
        for words in pasted where text.contains(words) {
            problems.append("the record has the text pasted into the launcher (\(words))")
        }
        try check(problems.isEmpty, problems.joined(separator: "; "))
        say(
            "ok: the content security policy blocked nothing, every app opened was recorded as"
                + " opened, the launcher has its material, and the record has nothing pasted")
    }

    /// The launcher shows Liquid Glass on macOS 26 and later and the HUD before,
    /// and finishing the window to it failed nowhere. The glass is tinted 85% on
    /// macOS 26 and 30% later, where macOS draws it darker.
    private func materialProblems(_ text: String) -> [String] {
        var problems: [String] = []
        let major = ProcessInfo.processInfo.operatingSystemVersion.majorVersion
        let material =
            switch major {
            case ..<26: "the launcher shows the HUD"
            case 26: "the launcher shows Liquid Glass, tinted 85%"
            default: "the launcher shows Liquid Glass, tinted 30%"
            }
        if !text.contains(material) {
            problems.append("the record does not say \"\(material)\"")
        }
        let failures = [
            "failed to make the launcher's panel", "the launcher has no material",
            "failed to finish the launcher",
            "failed to redraw the launcher's shadow",
        ]
        for failure in failures {
            if let line = text.split(separator: "\n").first(where: { $0.contains(failure) }) {
                problems.append("the record has a failure of the material (\(line))")
            }
        }
        return problems
    }

    /// Prints the record, so that the log of the check shows it.
    public func printRecord(from source: RecordSource) {
        let text = (try? record(from: source)) ?? nil
        say("--- the record Hako kept (\(source)):")
        say(text ?? "(none)")
        say("---")
    }
}
