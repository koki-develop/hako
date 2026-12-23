import Foundation

/// Runs a command-line tool and returns what it printed. Fails when it exits
/// with an error.
@discardableResult
public func run(_ tool: String, _ arguments: [String], input: String? = nil) throws -> String {
    let began = Date()
    defer {
        Ledger.add(
            tool.hasSuffix("osascript") ? "osascript" : "tool", Date().timeIntervalSince(began))
    }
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
        process.terminationStatus == 0,
        "\(tool) \(arguments.joined(separator: " ")) failed"
            + " (\(process.terminationStatus)): \(printed)"
    )
    return printed
}

/// Runs AppleScript, as the macOS tools that ask apps to do things do.
@discardableResult
public func osascript(_ script: String) throws -> String {
    try run("/usr/bin/osascript", ["-e", script])
}
