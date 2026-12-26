import Foundation

/// Runs a command-line tool and returns what it printed. Fails when it exits
/// with a status that is not one of `passing`.
@discardableResult
public func run(
    _ tool: String, _ arguments: [String], input: String? = nil, passing: Set<Int32> = [0]
) throws -> String {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: tool)
    process.arguments = arguments
    let output = Pipe()
    process.standardOutput = output
    process.standardError = output
    let feed = Pipe()
    if input != nil {
        process.standardInput = feed
    }
    try process.run()
    if let input {
        feed.fileHandleForWriting.write(Data(input.utf8))
        try feed.fileHandleForWriting.close()
    }
    let printed = String(decoding: output.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        .trimmingCharacters(in: .whitespacesAndNewlines)
    process.waitUntilExit()
    try check(
        passing.contains(process.terminationStatus),
        "\(tool) \(arguments.joined(separator: " ")) failed"
            + " (\(process.terminationStatus)): \(printed)"
    )
    return printed
}

/// The processes whose command matches the pattern, each with its arguments. AppKit
/// tells this process only what it knew when its run loop last turned, and may leave
/// out an app that has run for long, so a new process looks.
func processes(matching pattern: String) throws -> [(pid: pid_t, command: Substring)] {
    // pgrep exits with 1 when it finds none, and with more when it fails.
    let found = try run("/usr/bin/pgrep", ["-lf", pattern], passing: [0, 1])
    return found.split(separator: "\n").compactMap { line in
        let parts = line.split(separator: " ", maxSplits: 1)
        return pid_t(parts[0]).map { ($0, parts.last ?? "") }
    }
}

/// Runs AppleScript, as the macOS tools that ask apps to do things do.
@discardableResult
public func osascript(_ script: String) throws -> String {
    try run("/usr/bin/osascript", ["-e", script])
}
