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

/// Runs `attempt` again a second later when it gives what macOS did that left
/// nothing to check, two times at most like `allowing`. A failure of `attempt` is
/// that of the check at once.
public func startingOver(
    when what: String, _ attempt: () async throws -> String?
) async throws {
    var excuses: [String] = []
    while let excuse = try await attempt() {
        excuses.append(excuse)
        try check(
            excuses.count <= allowedFailures, "\(what), \(excuses.count) times in a row: \(excuse)")
        try await pause(.seconds(1), while: what)
    }
    for excuse in excuses {
        sayAllowed("\(what): \(excuse)")
    }
}

/// Says one failure of macOS that a check let pass, in a line that can be counted
/// in the logs of CI.
func sayAllowed(_ failure: String) {
    say("allowed: \(failure)")
}
