import AppKit
import Foundation
import HakoDriver
import Testing

/// Throwaway, never merged: copies on a busy Mac until one is not in the history.
private let seconds: TimeInterval = 95

private let bold = #"{\rtf1\ansi {\b styled}}"#

enum Work: String, CaseIterable, Sendable {
    case none, disk, memory, permissions, restarts, all, some

    static let each = allCases.filter { $0 != .some }
}

extension Checks {
    @Suite struct Probe {
        /// As the check that failed: a copy right after the start, and the history over a
        /// document that was opened since.
        @Test(arguments: Work.each)
        func cold(_ work: Work) async throws {
            let tally = Tally("cold \(work.rawValue)")
            defer { tally.report() }
            let end = Date.now.addingTimeInterval(seconds)
            while Date.now < end {
                try await withHistory { hako in
                    hako.expectedErrors = ["][ERROR]["]
                    let busy = try Busy(work)
                    defer { busy.stop() }
                    let text = "\(tally.tries)-copied"
                    put(text)
                    try await pause(.seconds(1.5))
                    try TextEdit.quit()
                    try await TextEdit.openDocument(rtf: #"{\rtf1\ansi }"#, holding: "")
                    try await pause(.seconds(1))
                    try await tally.look(for: text, in: hako)
                }
            }
        }

        /// The first time the history is opened, before the copy is kept.
        @Test(arguments: Work.each)
        func first(_ work: Work) async throws {
            let tally = Tally("first \(work.rawValue)")
            defer { tally.report() }
            let end = Date.now.addingTimeInterval(seconds)
            while Date.now < end {
                try await withHistory { hako in
                    hako.expectedErrors = ["][ERROR]["]
                    try await Record.waitStarted(hako)
                    try await pause(.seconds(1))
                    let busy = try Busy(work)
                    defer { busy.stop() }
                    let text = "\(tally.tries)-copied"
                    put(text)
                    try await tally.look(for: text, in: hako)
                }
            }
        }

        /// What macOS says of the permission to a process that has just started.
        @Test(arguments: Work.each)
        func asks(_ work: Work) async throws {
            try HakoApp.requireCI()
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            let busy = try Busy(work)
            defer { busy.stop() }
            var ends: [Int32: Int] = [:]
            let end = Date.now.addingTimeInterval(30)
            while Date.now < end {
                let asking = try (0..<3).map { _ in
                    let process = Process()
                    process.executableURL = try HakoApp.executable()
                    process.arguments = ["--tell-control"]
                    try process.run()
                    return process
                }
                for process in asking {
                    process.waitUntilExit()
                    ends[process.terminationStatus, default: 0] += 1
                }
            }
            say("PROBE asks \(work.rawValue): \(ends) (12 and 22 are all apps, 10 and 20 none)")
        }

        /// Copies of an app that is slow itself, in each way an app can make them: what is
        /// there meanwhile, and what Hako does with it.
        @Test(arguments: [
            "steps 1", "steps 2", "steps 3", "steps 4", "steps 5", "steps 6", "steps 7", "steps 8",
            "item 1", "item 2",
        ])
        func slow(_ round: String) async throws {
            let way = String(round.split(separator: " ")[0])
            let policy = "background"
            let tool = try copyingTool()
            try await withHistory { hako in
                hako.expectedErrors = ["][ERROR]["]
                try await Record.waitStarted(hako)
                let busy = try Busy(.some)
                defer { busy.stop() }
                let watch = Process()
                watch.executableURL = tool
                watch.arguments = ["watch", "62"]
                let pipe = Pipe()
                watch.standardOutput = pipe
                try watch.run()
                let arguments = [tool.path, way, "55"]
                let copies =
                    policy == "-"
                    ? try run(tool.path, Array(arguments.dropFirst()), passing: [0, 14])
                    : try run("/usr/sbin/taskpolicy", ["-b"] + arguments, passing: [0, 14])
                let seen = String(
                    decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
                try await pause(.seconds(6))
                let found = try Record.count("found copy")
                let kept = try Record.count("kept copy [0-9]+ as")
                let last = copies.split(separator: "\n").last ?? "no copies"
                say("PROBE slow \(way) \(policy): \(last); found \(found), kept \(kept)")
                for line in seen.split(separator: "\n") { say("PROBE   \(line)") }
                let lines = (try Record.text() ?? "").split(separator: "\n")
                for line in lines where line.contains("did not") { say("PROBE   \(line)") }
                let late = seen.split(separator: "\n").filter { $0.hasPrefix("late ") }
                for line in late {
                    let count = line.split(separator: " ")[1]
                    let kept = lines.last { $0.contains("copy \(count)") } ?? "nothing"
                    say("PROBE   \(line) -> \(kept)")
                }
            }
        }

        /// Copy after copy in a Hako that runs, with the history opened at once or a moment
        /// later.
        @Test(arguments: Work.each)
        func warm(_ work: Work) async throws {
            let tally = Tally("warm \(work.rawValue)")
            defer { tally.report() }
            try await withHistory { hako in
                hako.expectedErrors = ["][ERROR]["]
                try await TextEdit.typeInEmptyDocument("1")
                let busy = try Busy(work)
                defer { busy.stop() }
                let end = Date.now.addingTimeInterval(seconds)
                let waits: [Duration] = [
                    .zero, .milliseconds(200), .milliseconds(600), .milliseconds(1500),
                ]
                while Date.now < end {
                    let text = "\(tally.tries)-copied"
                    put(text)
                    try await pause(waits[tally.tries % waits.count])
                    try await tally.look(for: text, in: hako)
                    try await pressHistory()
                    try await Launcher.waitHidden(hako, "the same keys hide it")
                }
            }
        }
    }
}

private func put(_ text: String) {
    NSPasteboard.general.clearContents()
    let item = NSPasteboardItem()
    item.setData(Data(bold.utf8), forType: .rtf)
    item.setString(text, forType: .string)
    if !NSPasteboard.general.writeObjects([item]) { say("PROBE nothing was copied") }
}

private final class Tally {
    let what: String
    private(set) var tries = 0
    private var missed = 0
    private var unopened = 0
    private var shown: [Double] = []
    private var kept: [Int] = []

    init(_ what: String) { self.what = what }

    /// Opens the history, and says what the record has when the text is not listed first.
    func look(for text: String, in hako: Hako) async throws {
        tries += 1
        let count = NSPasteboard.general.changeCount
        try await pressHistory()
        let start = Date.now
        var view: LauncherView?
        while Date.now.timeIntervalSince(start) < 30 {
            view = Accessibility.view(of: hako)
            if !Launcher.windows(of: hako).isEmpty, view?.names.first == text {
                shown.append(Date.now.timeIntervalSince(start))
                noteKept(count)
                return
            }
            try await pause(.milliseconds(100))
        }
        guard !Launcher.windows(of: hako).isEmpty else {
            unopened += 1
            say("PROBE \(what) try \(tries): the history did not open")
            return
        }
        missed += 1
        say(
            "PROBE \(what) try \(tries): MISSED copy \(count), now \(NSPasteboard.general.changeCount)"
        )
        say("PROBE   \(view as Any) with \(Accessibility.texts(in: hako))")
        for line in (try Record.text() ?? "").split(separator: "\n").suffix(40) {
            say("PROBE   \(line)")
        }
        let name = try HakoApp.executable().lastPathComponent
        say(tool("/bin/ps", ["-axo", "pid,ppid,stat,etime,command"], with: name))
        let from = [
            "show", "--last", "45s", "--style", "compact", "--info", "--predicate",
            "process IN {\"tccd\", \"pboard\", \"syspolicyd\", \"amfid\", \"\(name)\"}",
        ]
        say(tool("/usr/bin/log", from, with: ""))
    }

    private func noteKept(_ count: Int) {
        let regex = /kept copy ([0-9]+) as text, ([0-9]+) ms/
        for line in ((try? Record.text()) ?? "").split(separator: "\n").reversed() {
            guard let match = line.firstMatch(of: regex), Int(match.1) == count else { continue }
            kept.append(Int(match.2) ?? -1)
            return
        }
    }

    func report() {
        say(
            "PROBE \(what): \(tries) tries, \(missed) missed, \(unopened) not opened;"
                + " listed after \(spread(shown.map { Int($0 * 1000) })) ms,"
                + " kept after \(spread(kept)) ms")
    }

    private func spread(_ values: [Int]) -> String {
        guard !values.isEmpty else { return "-" }
        let sorted = values.sorted()
        return "\(sorted[sorted.count / 2]) (\(sorted[0]) to \(sorted[sorted.count - 1]))"
    }

    private func tool(_ path: String, _ arguments: [String], with word: String) -> String {
        let said = (try? run(path, arguments)) ?? "(could not run \(path))"
        return said.split(separator: "\n").filter { word.isEmpty || $0.contains(word) }.suffix(200)
            .map { "PROBE   | \($0.prefix(300))" }.joined(separator: "\n")
    }
}

/// Keeps the Mac busy with something.
private final class Busy {
    private var processes: [Process] = []

    init(_ work: Work) throws {
        let folder = FileManager.default.temporaryDirectory.path
        let writes = """
            while :; do dd if=/dev/zero of="\(folder)/busy-$0" bs=1m count=300 2>/dev/null; sync; done
            """
        let starts = "while :; do /usr/bin/true; /usr/bin/sw_vers >/dev/null; done"
        // Most of what the Mac has, touched again and again.
        let memory = """
            exec /usr/bin/python3 -c '
            import os, random
            size = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE") * 9 // 10
            held = bytearray(size)
            while True:
                held[random.randrange(size)] = 1
                for at in range(random.randrange(16384), size, 16384 * 64): held[at] = 1
            '
            """
        // Of an app that is not there, as someone changes them in System Settings.
        let changes = "while :; do /usr/bin/tccutil reset All me.koki.none >/dev/null; done"
        // What keeps the permissions ends, and macOS starts it again.
        let restarts = "while :; do sudo pkill -9 -x tccd; sleep 1; done"
        switch work {
        case .none: break
        case .disk: try start(8, writes)
        case .memory: try start(1, memory)
        case .permissions: try start(2, changes)
        case .restarts: try start(1, restarts)
        case .some:
            try start(4, "exec /usr/bin/yes >/dev/null")
            try start(2, writes)
        case .all:
            try start(8, "exec /usr/bin/yes >/dev/null")
            try start(4, writes)
            try start(1, memory)
            try start(2, starts)
        }
    }

    private func start(_ count: Int, _ script: String) throws {
        for index in 0..<count {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: "/bin/sh")
            process.arguments = ["-c", script, "\(index)"]
            process.standardError = FileHandle.nullDevice
            try process.run()
            processes.append(process)
        }
    }

    func stop() {
        for process in processes { process.terminate() }
        processes = []
    }
}

private func copyingTool() throws -> URL {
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
    alarm(75)
    let board = NSPasteboard.general
    let rtf = Data("{\\rtf1\\ansi {\\b styled}}".utf8)
    let end = Date().addingTimeInterval(Double(CommandLine.arguments[2])!)
    if CommandLine.arguments[1] == "watch" {
        var count = board.changeCount
        var states: [(String, Date)] = []
        var paths: [String: Int] = [:]
        var longest: [String: Double] = [:]
        func close() {
            guard !states.isEmpty else { return }
            paths[states.map { $0.0 }.joined(separator: " > "), default: 0] += 1
            for (state, next) in zip(states, states.dropFirst()) {
                let lasted = next.1.timeIntervalSince(state.1)
                longest[state.0] = max(longest[state.0] ?? 0, lasted)
                if state.0.contains("rtf"), !state.0.contains("utf8"), lasted > 0.1 {
                    print("late \(count) \(Int(lasted * 1000)) ms")
                }
            }
            states = []
        }
        var looks = 0
        while Date() < end {
            autoreleasepool {
                looks += 1
                let before = board.changeCount
                let forms = (board.pasteboardItems ?? []).map {
                    $0.types.map { $0.rawValue }.joined(separator: "+")
                }
                let now = Date()
                if before != board.changeCount { return }
                if before != count { close(); count = before }
                let state = "[" + forms.joined(separator: "|") + "]"
                if states.last?.0 != state { states.append((state, now)) }
            }
        }
        close()
        print("\(looks) looks")
        for (path, times) in paths { print("\(times) x \(path)") }
        for (state, time) in longest { print("\(state) for up to \(Int(time * 1000)) ms before the next") }
    } else {
        var times = 0
        var slowest = 0.0
        while Date() < end {
            autoreleasepool {
                times += 1
                let text = "\(times)-copied"
                let start = Date()
                switch CommandLine.arguments[1] {
                case "item":
                    board.clearContents()
                    let item = NSPasteboardItem()
                    item.setData(rtf, forType: .rtf)
                    item.setString(text, forType: .string)
                    board.writeObjects([item])
                case "steps":
                    board.clearContents()
                    board.setData(rtf, forType: .rtf)
                    board.setString(text, forType: .string)
                case "declare":
                    board.declareTypes([.rtf, .string], owner: nil)
                    board.setData(rtf, forType: .rtf)
                    board.setString(text, forType: .string)
                default:
                    board.clearContents()
                    board.setString(text, forType: .string)
                }
                slowest = max(slowest, Date().timeIntervalSince(start))
                print("\(times) copies, the slowest took \(Int(slowest * 1000)) ms")
                fflush(stdout)
            }
            Thread.sleep(forTimeInterval: 1.6)
        }
    }
    """#
