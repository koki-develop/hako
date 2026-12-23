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

/// How long a check waits for what it expects.
public let patience: Duration = .seconds(30)

/// Waits until `done` holds. Fails when it does not hold in time, or at once when
/// Hako is no longer running. `seen` says what was there instead.
///
/// It looks again soon at first and less and less often after that, up to every
/// half second: most of what the checks wait for is there at once, and looking
/// takes the time of the Mac that Hako runs on. Where `done` compares what it
/// sees with what it saw before, `interval` has it look that often instead.
public func wait(
    for what: String,
    in hako: Hako? = nil,
    timeout: Duration = patience,
    every interval: Duration? = nil,
    seen: @autoclosure () -> String = "",
    until done: () throws -> Bool
) async throws {
    let clock = ContinuousClock()
    let end = clock.now + timeout
    var next: Duration = .milliseconds(50)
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
        try await pause(interval ?? next, while: what)
        next = min(next * 1.5, .milliseconds(500))
    }
}

/// Checks that `condition` holds every `interval` for as long as `duration`, and
/// at the end of it.
public func holds(
    _ what: String,
    in hako: Hako,
    for duration: Duration,
    every interval: Duration = .milliseconds(500),
    _ condition: () throws -> Bool
) async throws {
    let clock = ContinuousClock()
    let end = clock.now + duration
    while true {
        try check(hako.isRunning, "\(what): Hako is no longer running")
        try check(try condition(), what)
        let left = end - clock.now
        if left <= .zero { break }
        try await pause(min(interval, left), while: what)
    }
    say("ok: \(what)")
}

/// Sleeps, and says what it was waiting for when the test is stopped meanwhile.
public func pause(_ duration: Duration, while what: String = "a pause") async throws {
    do {
        try await Task.sleep(for: duration)
    } catch {
        throw CheckFailure("stopped while waiting for: \(what)")
    }
}

/// Writes a line to standard error, and to the file `HAKO_CHECKS_PROGRESS` names
/// when it names one: `swift test` shows what the tests write only once they
/// end, and nothing when they are stopped.
public func say(_ line: String) {
    let data = Data((line + "\n").utf8)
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
