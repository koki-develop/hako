import Foundation

/// A check that did not hold: what was expected, and what was seen.
public struct CheckFailure: Error, CustomStringConvertible {
    public let description: String

    public init(_ description: String) {
        self.description = description
    }
}

/// Fails with the message unless the condition holds.
public func check(_ condition: Bool, _ message: @autoclosure () -> String) throws {
    if !condition {
        throw CheckFailure(message())
    }
}

/// How long a check waits for what it expects. The script these checks replace
/// waited 30 times for half a second, and each look took a moment more.
public let patience: Duration = .seconds(30)

/// Waits until `done` holds, looking every half second. Fails when it does not
/// hold in time, or at once when Hako is no longer running. `seen` says what
/// was there instead.
public func wait(
    for what: String,
    in hako: Hako? = nil,
    timeout: Duration = patience,
    every: Duration = .milliseconds(500), steady: Bool = false,
    seen: @autoclosure () -> String = "",
    until done: () throws -> Bool
) async throws {
    let clock = ContinuousClock()
    let end = clock.now + timeout
    var interval: Duration = steady ? every : .milliseconds(50)
    while true {
        if let hako, !hako.isRunning {
            throw CheckFailure("\(what): Hako is no longer running")
        }
        if try done() {
            say("ok: \(what)")
            return
        }
        if clock.now >= end {
            let instead = seen()
            throw CheckFailure(
                "\(what) (not within \(timeout)\(instead.isEmpty ? "" : "; \(instead)"))")
        }
        let step = fast ? min(every, interval) : every
        interval = interval * 1.5
        Ledger.add("wait", step)
        do { try await Task.sleep(for: step) } catch {
            throw CheckFailure("stopped while waiting for: \(what)")
        }
    }
}

/// Checks that `condition` holds every `interval` for as long as `duration`.
public func holds(
    _ what: String,
    in hako: Hako,
    for duration: Duration,
    every interval: Duration = .milliseconds(500),
    _ condition: () throws -> Bool
) async throws {
    let clock = ContinuousClock()
    let end = clock.now + duration
    while clock.now < end {
        try check(hako.isRunning, "\(what): Hako is no longer running")
        try check(try condition(), what)
        Ledger.add("holds", interval)
        do { try await Task.sleep(for: interval) } catch {
            throw CheckFailure("stopped while waiting for: \(what)")
        }
    }
    say("ok: \(what)")
}

/// Sleeps, and says what it was waiting for when the test is stopped meanwhile.
public func pause(_ duration: Duration, while what: String = "a pause") async throws {
    Ledger.add(what == "a press" ? "press" : "pause", duration)
    do {
        try await Task.sleep(for: duration)
    } catch {
        throw CheckFailure("stopped while waiting for: \(what)")
    }
}

/// Probe: whether to wait as short as it goes.
public let fast = ProcessInfo.processInfo.environment["HAKO_PROBE_FAST"] == "1"

/// Probe: where the time goes.
public enum Ledger {
    nonisolated(unsafe) static var seconds: [String: Double] = [:]
    nonisolated(unsafe) static var counts: [String: Int] = [:]
    static let lock = NSLock()
    static let start = Date()
    static func add(_ name: String, _ duration: Duration) {
        add(
            name,
            Double(duration.components.seconds) + Double(duration.components.attoseconds) / 1e18)
    }
    static func add(_ name: String, _ value: Double) {
        lock.withLock {
            seconds[name, default: 0] += value
            counts[name, default: 0] += 1
        }
    }
    public static func line() -> String {
        lock.withLock {
            "LEDGER " + String(format: "%.1f", Date().timeIntervalSince(start)) + " "
                + seconds.keys.sorted().map {
                    "\($0)=" + String(format: "%.1f", seconds[$0]!) + "/\(counts[$0]!)"
                }.joined(separator: " ")
        }
    }
}

/// Writes a line to standard error, and to the file `HAKO_CHECKS_PROGRESS` names
/// when it names one: `swift test` shows what the tests write only once they
/// end, and nothing when they are stopped.
public func say(_ line: String) {
    let data = Data(
        (String(format: "[%.2f] ", Date().timeIntervalSince(Ledger.start)) + line + "\n").utf8)
    FileHandle.standardError.write(data)
    if let path = ProcessInfo.processInfo.environment["HAKO_CHECKS_PROGRESS"] {
        if !FileManager.default.fileExists(atPath: path) {
            FileManager.default.createFile(atPath: path, contents: nil)
        }
        guard let file = FileHandle(forWritingAtPath: path) else { return }
        file.seekToEndOfFile()
        file.write(data)
        try? file.close()
    }
}
