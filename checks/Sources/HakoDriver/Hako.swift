import Foundation

/// Where Hako's record goes: the file it keeps, or standard error alone when it
/// cannot keep the file.
public enum RecordSource {
    case file
    case standardError
}

nonisolated(unsafe) public var probeEnvironment: [String: String] = [:]

/// A running Hako, started from the app under check.
public final class Hako {
    public let pid: pid_t
    private let process: Process
    /// The file Hako's standard error goes to.
    public let standardError: URL
    /// What the checks pasted into the launcher, which the record must not keep.
    public private(set) var pasted: [String] = []
    /// Whether the check opens an app that cannot be opened. Otherwise every app
    /// Hako opened must be recorded as opened.
    public var opensAnAppThatFails = false

    private init(process: Process, standardError: URL) {
        self.process = process
        self.pid = process.processIdentifier
        self.standardError = standardError
    }

    /// Starts Hako with the arguments, the way a person or a start at login does.
    public static func start(_ arguments: [String]) throws -> Hako {
        let process = Process()
        process.executableURL = try HakoApp.executable()
        process.arguments = arguments
        process.environment = ProcessInfo.processInfo.environment.merging(
            probeEnvironment, uniquingKeysWith: { $1 })
        let standardError = FileManager.default.temporaryDirectory
            .appending(path: "hako-stderr-\(UUID().uuidString).txt")
        FileManager.default.createFile(atPath: standardError.path, contents: nil)
        process.standardError = try FileHandle(forWritingTo: standardError)
        try process.run()
        return Hako(process: process, standardError: standardError)
    }

    public var isRunning: Bool {
        process.isRunning
    }

    /// What Hako wrote to standard error so far.
    public var standardErrorText: String {
        (try? String(contentsOf: standardError, encoding: .utf8)) ?? ""
    }

    func remember(pasted text: String) {
        pasted.append(text)
    }

    /// Stops Hako and waits until it is gone, so that the next Hako can register
    /// the same hotkeys. A Hako that does not stop in a few seconds is killed.
    public func stop() {
        guard process.isRunning else { return }
        process.terminate()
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
        while process.isRunning && Date() < end {
            Thread.sleep(forTimeInterval: 0.1)
        }
        return !process.isRunning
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
            "the launcher has no material", "failed to finish the launcher",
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
