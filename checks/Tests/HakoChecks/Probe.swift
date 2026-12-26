import AppKit
import Foundation
import HakoDriver
import Testing

/// Not for merge: where a copy gets lost on a busy Mac.
extension Checks {
    @Suite struct Probe {
        static let bold = #"{\rtf1\ansi {\b styled}}"#

        /// What another process sees of a copy while it is made.
        @Test(arguments: ["item", "steps", "declare"], [0, 12])
        func forms(_ way: String, _ load: Int) async throws {
            let tool = try tool()
            let load = try Load(load)
            defer { load.stop() }
            let watch = Process()
            watch.executableURL = tool
            watch.arguments = ["watch", "12"]
            let pipe = Pipe()
            watch.standardOutput = pipe
            try watch.run()
            try await pause(.milliseconds(500))
            _ = try run(tool.path, [way, "10"])
            let seen = String(
                decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            say("PROBE forms \(way) load \(load.count):\n\(seen)")
        }

        /// How the process of Hako that reads ends, however soon it starts after a copy.
        @Test(arguments: [0, 12])
        func reads(_ load: Int) async throws {
            try HakoApp.requireCI()
            let load = try Load(load)
            defer { load.stop() }
            var ends: [String: Int] = [:]
            var worst = 0.0
            let until = Date.now.addingTimeInterval(45)
            var copies = 0
            while Date.now < until {
                copies += 1
                let count = NSPasteboard.general.clearContents()
                let readers = try (0..<3).map { _ in try Reader(count) }
                let item = NSPasteboardItem()
                item.setData(Data(Self.bold.utf8), forType: .rtf)
                item.setString("styled", forType: .string)
                NSPasteboard.general.writeObjects([item])
                for reader in readers {
                    let (end, time) = reader.end()
                    ends[end, default: 0] += 1
                    worst = max(worst, time)
                }
            }
            say("PROBE reads load \(load.count): \(copies) copies, slowest \(worst) s, \(ends)")
        }

        /// Whether macOS always gives the permission to a process that just started, also
        /// while the permissions of another app change.
        @Test(arguments: [0, 12], [false, true])
        func asks(_ load: Int, _ changing: Bool) async throws {
            try HakoApp.requireCI()
            let load = try Load(load)
            defer { load.stop() }
            let done = Flag()
            let changes = Task.detached {
                var times = 0
                while changing && !done.isSet {
                    try? Permission.control.give()
                    try? Permission.control.forget()
                    times += 1
                }
                return times
            }
            var codes: [Int32: Int] = [:]
            let until = Date.now.addingTimeInterval(30)
            while Date.now < until {
                let asking = try (0..<4).map { _ in
                    let process = Process()
                    process.executableURL = try HakoApp.executable()
                    process.arguments = ["--tell-control"]
                    try process.run()
                    return process
                }
                for process in asking {
                    process.waitUntilExit()
                    codes[process.terminationStatus, default: 0] += 1
                }
            }
            done.set()
            let times = await changes.value
            say("PROBE asks load \(load.count) changes \(times): \(codes)")
        }

        /// The whole way, in a Hako that runs: every copy is kept.
        @Test(arguments: [0, 8])
        func app(_ load: Int) async throws {
            try await withHistory { hako in
                let load = try Load(load)
                defer { load.stop() }
                let until = Date.now.addingTimeInterval(70)
                var copies = 0
                while Date.now < until {
                    copies += 1
                    copyNow("\(copies)-copied", rtf: Self.bold)
                    try await pause(.milliseconds(900))
                }
                load.stop()
                try await pause(.seconds(3))
                try report("app load \(load.count)", copies)
            }
        }

        /// As the check that failed: a copy right after the start, right after the
        /// permission was given.
        @Test(arguments: 1...3, [0, 8])
        func starts(_ round: Int, _ load: Int) async throws {
            let load = try Load(load)
            defer { load.stop() }
            for _ in 0..<5 {
                try await withHistory { hako in
                    copyNow("styled", rtf: Self.bold)
                    try await pause(.seconds(1.5))
                    try TextEdit.quit()
                    try await pause(.seconds(2))
                    try report("starts load \(load.count)", 1)
                }
            }
        }
    }
}

private func report(_ what: String, _ copies: Int) throws {
    let lines = (try Record.text() ?? "").split(separator: "\n").filter { $0.contains("probe: ") }
    let kept = lines.filter { $0.contains("probe: kept") }.count
    say("PROBE \(what): \(copies) copies, \(kept) kept")
    if kept < copies {
        for line in lines where !line.contains("probe: kept") {
            if line.contains("found") || !line.contains("Some(Whole)") { say("PROBE   \(line)") }
        }
    }
}

private func copyNow(_ text: String, rtf: String) {
    NSPasteboard.general.clearContents()
    let item = NSPasteboardItem()
    item.setData(Data(rtf.utf8), forType: .rtf)
    item.setString(text, forType: .string)
    NSPasteboard.general.writeObjects([item])
}

private final class Flag: @unchecked Sendable {
    private let lock = NSLock()
    private var value = false
    var isSet: Bool { lock.withLock { value } }
    func set() { lock.withLock { value = true } }
}

/// Keeps the processors of the Mac busy.
private final class Load {
    let count: Int
    private var processes: [Process] = []

    init(_ count: Int) throws {
        self.count = count
        for _ in 0..<count {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
            process.standardOutput = FileHandle.nullDevice
            try process.run()
            processes.append(process)
        }
    }

    func stop() {
        for process in processes { process.terminate() }
        processes = []
    }
}

private struct Reader {
    let process = Process()
    let pipe = Pipe()
    let started = Date.now

    init(_ count: Int) throws {
        process.executableURL = try HakoApp.executable()
        process.arguments = ["--read-clipboard", String(count)]
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        try process.run()
    }

    func end() -> (String, Double) {
        let sent = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        process.waitUntilExit()
        let whole = sent.contains(#"{"ended":"whole"}"#)
        let time = Date.now.timeIntervalSince(started)
        return (whole ? "whole" : "status \(process.terminationStatus): \(sent)", time)
    }
}

private func tool() throws -> URL {
    let folder = FileManager.default.temporaryDirectory
    let tool = folder.appending(path: "hako-probe-tool")
    if FileManager.default.fileExists(atPath: tool.path) { return tool }
    let source = folder.appending(path: "hako-probe-tool.swift")
    try Data(toolSource.utf8).write(to: source)
    try run(
        "/usr/bin/xcrun", ["swiftc", "-swift-version", "5", "-O", source.path, "-o", tool.path])
    return tool
}

private let toolSource = #"""
    import AppKit
    let board = NSPasteboard.general
    let rtf = Data("{\\rtf1\\ansi {\\b styled}}".utf8)
    let seconds = Double(CommandLine.arguments[2])!
    let end = Date().addingTimeInterval(seconds)
    if CommandLine.arguments[1] == "watch" {
        var count = board.changeCount
        var states: [(String, Date)] = []
        var paths: [String: Int] = [:]
        var longest: [String: Double] = [:]
        func close(_ now: Date) {
            guard !states.isEmpty else { return }
            paths[states.map { $0.0 }.joined(separator: " > "), default: 0] += 1
            for (state, next) in zip(states, states.dropFirst()) {
                longest[state.0] = max(longest[state.0] ?? 0, next.1.timeIntervalSince(state.1))
            }
            states = []
        }
        var looks = 0
        while Date() < end {
            autoreleasepool {
                looks += 1
                let before = board.changeCount
                let forms = (board.pasteboardItems ?? []).map { $0.types.map { $0.rawValue }.joined(separator: "+") }
                let after = board.changeCount
                let now = Date()
                if before != after { return }
                if after != count { close(now); count = after }
                let state = "[" + forms.joined(separator: "|") + "]"
                if states.last?.0 != state { states.append((state, now)) }
            }
        }
        close(Date())
        print("  \(looks) looks")
        for (path, times) in paths.sorted(by: { $0.value > $1.value }) { print("  \(times) x \(path)") }
        for (state, time) in longest { print("  \(state) for up to \(Int(time * 1000)) ms before the next") }
    } else {
        var times = 0
        while Date() < end {
            autoreleasepool {
                times += 1
                switch CommandLine.arguments[1] {
                case "item":
                    board.clearContents()
                    let item = NSPasteboardItem()
                    item.setData(rtf, forType: .rtf)
                    item.setString("styled", forType: .string)
                    board.writeObjects([item])
                case "steps":
                    board.clearContents()
                    board.setData(rtf, forType: .rtf)
                    board.setString("styled", forType: .string)
                default:
                    board.declareTypes([.rtf, .string], owner: nil)
                    board.setData(rtf, forType: .rtf)
                    board.setString("styled", forType: .string)
                }
            }
            Thread.sleep(forTimeInterval: 0.05)
        }
        print("  \(times) copies")
    }
    """#
