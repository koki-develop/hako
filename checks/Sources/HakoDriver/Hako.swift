import AppKit
import Foundation

/// Where Hako's record goes: the file it keeps, or standard error alone when it
/// cannot keep the file.
public enum RecordSource {
    case file
    case standardError
}

/// How Hako is started.
public enum Start: Equatable, Sendable {
    /// From its executable, which leaves the app in front where it is, as a start
    /// at login does.
    case executable
    /// Opened, as from the Finder, which brings Hako to the front.
    case opened
    /// By opening a file of Hako's, as from the Finder.
    case file(URL)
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
    /// What the check has Hako fail at, as words of the errors that say so in
    /// the record. Any other error in it fails the check.
    public var expectedErrors: [String] = []

    private var running: () -> Bool
    /// The process, where it was started by its executable.
    private let process: Process?

    private init(
        pid: pid_t, standardError: URL, process: Process? = nil,
        running: @escaping () -> Bool
    ) {
        self.pid = pid
        self.standardError = standardError
        self.process = process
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
            return Hako(
                pid: process.processIdentifier, standardError: standardError, process: process
            ) { process.isRunning }
        case .opened:
            try run(
                "/usr/bin/open",
                ["--stderr", standardError.path, try HakoApp.bundle().bundlePath, "--args"]
                    + arguments)
            return try await opened(standardError)
        case .file(let file):
            try run(
                "/usr/bin/open",
                [
                    "--stderr", standardError.path, "-a", try HakoApp.bundle().bundlePath,
                    file.path,
                    "--args",
                ] + arguments)
            return try await opened(standardError)
        case .atLogin:
            try StartAtLogin.open(arguments)
            return try await opened(standardError)
        case .launchd:
            try OldLoginItem.start(arguments)
            var started: pid_t?
            try await wait(for: "launchd starts Hako") {
                started = try apps().first
                return started != nil
            }
            guard let pid = started else { throw CheckFailure("Hako has no process") }
            return Hako(pid: pid, standardError: standardError) { kill(pid, 0) == 0 }
        }
    }

    /// The Hako macOS was asked to open, once it runs.
    private static func opened(_ standardError: URL) async throws -> Hako {
        let identifier = try HakoApp.identifier()
        var opened: NSRunningApplication?
        try await wait(for: "Hako runs once it is opened") {
            opened =
                NSRunningApplication.runningApplications(withBundleIdentifier: identifier)
                .first { !$0.isTerminated }
            return opened != nil
        }
        guard let pid = opened?.processIdentifier else {
            throw CheckFailure("Hako was opened and has no process")
        }
        return Hako(pid: pid, standardError: standardError) { kill(pid, 0) == 0 }
    }

    /// Waits until another process of Hako runs from the same place and the one
    /// followed so far is gone, as when Hako updates itself, and follows that.
    public func waitReplaced(_ what: String, timeout: Duration = patience) async throws {
        let before = pid
        try await wait(
            for: what, timeout: timeout,
            seen: "the processes of Hako: \((try? Self.apps()) ?? [])"
        ) {
            let now = try Self.apps()
            guard now.count == 1, let pid = now.first, pid != before else { return false }
            self.pid = pid
            running = { kill(pid, 0) == 0 }
            return true
        }
    }

    /// What Hako starts itself with for a moment, to have a process that reads
    /// the clipboard, converts an image, looks for files or asks for a permission.
    private static let helping = [
        "--read-clipboard", "--convert-image", "--find-copied-files", "--tell-control",
        "--ask-for-control", "--tell-finder",
    ]

    /// The processes that are the app under check, and not one that helps it.
    private static func apps() throws -> [pid_t] {
        try processes().filter { process in
            !helping.contains { process.command.contains(" \($0)") }
        }.map(\.pid)
    }

    /// The processes that run the app under check, each with its arguments.
    private static func processes() throws -> [(pid: pid_t, command: Substring)] {
        let path = NSRegularExpression.escapedPattern(for: try HakoApp.executable().path)
        // pgrep fails when it finds none.
        let found = (try? run("/usr/bin/pgrep", ["-lf", "^\(path)"])) ?? ""
        return found.split(separator: "\n").compactMap { line in
            let parts = line.split(separator: " ", maxSplits: 1)
            return pid_t(parts[0]).map { ($0, parts.last ?? "") }
        }
    }

    /// Kills whatever runs the app under check, so that the app can be put there
    /// anew.
    public static func killAll() throws {
        for (pid, _) in try processes() {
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

    /// Opens files with Hako while it runs, as from the Finder.
    public func open(_ files: URL...) throws {
        try run("/usr/bin/open", ["-a", try HakoApp.bundle().bundlePath] + files.map(\.path))
    }

    func remember(pasted text: String) {
        pasted.append(text)
    }

    /// Has Hako quit as macOS does when the user logs out, and checks that it did so
    /// without a crash. Only a Hako started by its executable tells how it ended.
    public func quit() async throws {
        guard let process else { throw CheckFailure("Hako was not started by its executable") }
        try check(
            NSRunningApplication(processIdentifier: pid)?.terminate() == true,
            "Hako could not be asked to quit")
        try await wait(for: "Hako quits") { !process.isRunning }
        try check(
            process.terminationReason == .exit && process.terminationStatus == 0,
            "Hako did not quit but ended with"
                + " \(process.terminationReason == .exit ? "status" : "signal")"
                + " \(process.terminationStatus)")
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

    /// The errors any check may find in the record, which come from the Mac it
    /// runs on. Every Hako looks for updates at its start, and cannot without a
    /// network, or before there is a release to read. A busy Mac draws the launcher
    /// and the notice of a copy late.
    private static let errorsOfTheMac = [
        "failed to check for updates",
        "failed to look for a newer Hako",
        "update endpoint did not respond with a successful status code",
        "the launcher's page did not draw within",
        "the page of the notice did not draw within",
    ]

    /// What every check expects of the record: no error but those the check
    /// brings about, and nothing pasted into the launcher. What the content
    /// security policy blocks and what fails on the page are errors there too.
    public func checkRecord(from source: RecordSource) throws {
        guard let text = try record(from: source) else {
            throw CheckFailure("there is no record at \(try Record.file().path)")
        }
        let known = Self.errorsOfTheMac + expectedErrors
        var problems = Record.errors(in: text)
            .filter { line in !known.contains { line.contains($0) } }
            .map { "the record has an error (\($0))" }
        if !text.contains(Self.material) {
            problems.append("the record does not say \"\(Self.material)\"")
        }
        for words in pasted where text.contains(words) {
            problems.append("the record has the text pasted into the launcher (\(words))")
        }
        try check(problems.isEmpty, problems.joined(separator: "; "))
        say(
            "ok: the record has no error the check does not bring about, the launcher has its"
                + " material, and nothing pasted was kept")
    }

    /// The launcher shows Liquid Glass on macOS 26 and later and the HUD before.
    /// The glass is tinted 85% on macOS 26 and 30% later, where macOS draws it
    /// darker.
    private static var material: String {
        switch ProcessInfo.processInfo.operatingSystemVersion.majorVersion {
        case ..<26: "the launcher shows the HUD"
        case 26: "the launcher shows Liquid Glass, tinted 85%"
        default: "the launcher shows Liquid Glass, tinted 30%"
        }
    }

    /// Prints the record, so that the log of the check shows it.
    public func printRecord(from source: RecordSource) {
        let text = (try? record(from: source)) ?? nil
        say("--- the record Hako kept (\(source)):")
        say(text ?? "(none)")
        say("---")
    }
}
