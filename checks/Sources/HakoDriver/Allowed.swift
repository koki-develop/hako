import Foundation

/// How many times in a row macOS may fail at something before the check does.
private let allowedFailures = 2

/// Gives what `attempt` does, and tries again a second later when it fails, for
/// what macOS fails at now and then while Hako is fine. The third failure in a
/// row is the one of the check. What was allowed is said once it has worked.
public func allowing<Result>(_ what: String, _ attempt: () throws -> Result) throws -> Result {
    var failures: [any Error] = []
    while true {
        do {
            let result = try attempt()
            for failure in failures {
                sayAllowed("\(what): \(failure)")
            }
            return result
        } catch {
            failures.append(error)
            guard failures.count <= allowedFailures else {
                throw CheckFailure("\(what), \(failures.count) times in a row: \(error)")
            }
            Thread.sleep(forTimeInterval: 1)
        }
    }
}

/// The same for what tells only from the record or the like, asked with `excused`
/// after a failure, whether macOS was the cause. A failure it was not the cause
/// of is that of the check at once.
public func allowing(
    _ what: String, when excused: () throws -> Bool, _ attempt: () async throws -> Void
) async throws {
    var failures: [any Error] = []
    while true {
        do {
            try await attempt()
            for failure in failures {
                sayAllowed("\(what): \(failure)")
            }
            return
        } catch {
            guard try excused() else { throw error }
            failures.append(error)
            guard failures.count <= allowedFailures else {
                throw CheckFailure("\(what), \(failures.count) times in a row: \(error)")
            }
            try await pause(.seconds(1), while: what)
        }
    }
}

/// Says one failure of macOS that a check let pass, in a line that can be counted
/// in the logs of CI.
func sayAllowed(_ failure: String) {
    say("allowed: \(failure)")
}
