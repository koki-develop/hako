import AppKit
import HakoDriver
import Testing

/// Compares two ways to quit TextEdit, in turns on one Mac.
@Suite(.serialized, .timeLimit(.minutes(8)))
struct Probe {
    /// The processes of TextEdit seen while `body` runs and a second after.
    private func seen(_ body: () throws -> Void) async throws -> Set<pid_t> {
        let watch = Task.detached { () -> Set<pid_t> in
            var found: Set<pid_t> = []
            while !Task.isCancelled {
                let list = try? run("/usr/bin/pgrep", ["-x", "TextEdit"])
                for pid in (list ?? "").split(separator: "\n").compactMap({ pid_t($0) }) {
                    found.insert(pid)
                }
            }
            return found
        }
        try body()
        try await Task.sleep(for: .seconds(1))
        watch.cancel()
        return await watch.value
    }

    private func old() throws {
        try run(
            "/usr/bin/osascript",
            [
                "-e",
                "if application \"TextEdit\" is running then tell application \"TextEdit\" to quit",
            ])
    }

    private func terminate() throws {
        for app in NSRunningApplication.runningApplications(
            withBundleIdentifier: "com.apple.TextEdit")
        {
            let pid = app.processIdentifier
            let sent = app.terminate()
            let start = Date()
            while kill(pid, 0) == 0, Date().timeIntervalSince(start) < 5 {
                Thread.sleep(forTimeInterval: 0.05)
            }
            say(
                "PROBE terminate: sent \(sent), gone \(kill(pid, 0) != 0)"
                    + " after \(Date().timeIntervalSince(start))")
        }
    }

    private func killTextEdit() async throws {
        _ = try? run("/usr/bin/pkill", ["-9", "-x", "TextEdit"])
        try await Task.sleep(for: .seconds(1))
    }

    /// Whether a document opened right after `quit` is there to type in, and
    /// still is 2 seconds later.
    private func opens(after quit: () throws -> Void) async throws -> String {
        try quit()
        try TextEdit.openEmptyDocument()
        for _ in 0..<40 where TextEdit.text() == nil {
            try await Task.sleep(for: .milliseconds(250))
        }
        let first = TextEdit.text() != nil
        try await Task.sleep(for: .seconds(2))
        return "opened \(first), still there \(TextEdit.text() != nil)"
    }

    @Test func quitting() async throws {
        let ways: [(String, () throws -> Void)] = [
            ("old", old), ("new", TextEdit.quit), ("terminate", terminate),
        ]
        for round in 1...4 {
            for (name, quit) in ways {
                try await killTextEdit()
                let started = try await seen(quit)
                try await killTextEdit()
                let idle = try await opens(after: quit)
                let busy = try await opens(after: quit)
                try quit()
                let twice = try await seen(quit)
                say(
                    "PROBE \(round) \(name): started \(started.count) when not running;"
                        + " after not running: \(idle); after running: \(busy);"
                        + " quit twice started \(twice.count)")
            }
        }
        try await killTextEdit()
    }

    /// Fails on purpose: its evidence is to be kept though Hako never started.
    @Test func failsBeforeHakoStarts() async throws {
        let before = { throw CheckFailure("before Hako starts") }
        try await withHako(before: before) { _ in }
    }
}
