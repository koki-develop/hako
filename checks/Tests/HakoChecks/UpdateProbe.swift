import CoreGraphics
import Foundation
import HakoDriver
import Synchronization
import Testing

// Not for merge: what the plan of DEV-409 asks of a Mac.
extension Checks {
    @Suite struct Probe {
        @Test("how long no Hako listens", arguments: 1...6)
        func gap(_ time: Int) async throws {
            try await withOldHako(start: .launchd) { hako, server in
                try await waitFound(hako, server.version)
                let old = hako.pid
                try await Record.wait(
                    for: "drawn", in: hako, lines: "the launcher's page has drawn")
                let watch = Watch(old)
                watch.start()
                try await MenuBar.choose("アップデート（v\(server.version)）", in: hako)
                try await hako.waitReplaced("replaced")
                try await Record.wait(
                    for: "drawn", in: hako, lines: "the launcher's page has drawn", count: 2)
                try await pause(.seconds(1))
                watch.stop()
                say("PROBE gap \(time): \(watch.report())")
                LoginItem.remove()
            }
        }

        @Test("started while the display sleeps", arguments: 1...3)
        func asleep(_ time: Int) async throws {
            let look = MacLook(.dark, .white)
            let sleepDisplay: () async throws -> Void = {
                _ = try? run("/usr/bin/pmset", ["displaysleepnow"])
                try await pause(.seconds(6))
                say("PROBE display asleep before: \(CGDisplayIsAsleep(CGMainDisplayID()))")
            }
            try await withHako(["--updated"], look: look, before: sleepDisplay) { hako in
                try await pause(.seconds(12))
                say("PROBE display asleep after: \(CGDisplayIsAsleep(CGMainDisplayID()))")
                for line in [
                    "page is ready", "page has drawn", "did not draw within", "registered the",
                ] {
                    say("PROBE asleep \(time) \(line): \(try Record.count(line))")
                }
                _ = try? run("/usr/bin/caffeinate", ["-u", "-t", "2"])
                try await pause(.seconds(3))
                say("PROBE display asleep woken: \(CGDisplayIsAsleep(CGMainDisplayID()))")
                let filming = try await Filming.start()
                try await pause(.seconds(1))
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await pause(.seconds(3))
                guard let frame = Launcher.window(of: hako)?.frame else {
                    throw CheckFailure("no window")
                }
                let looks = try await filming.stop(measuring: frame)
                let verdict = FirstShowVerdict(looks)
                say(
                    "PROBE asleep \(time) verdict: \(verdict.problems()) \(FirstShowVerdict.summary(verdict.shown.prefix(12).map { $0 }))"
                )
            }
        }
    }
}

/// Looks every 2 ms at what is there of the old Hako and of the new.
private final class Watch: Sendable {
    private struct State {
        var seen: [(String, Double)] = []
        var done = false
    }
    private let state = Mutex(State())
    private let old: pid_t
    init(_ old: pid_t) { self.old = old }

    func start() {
        let thread = Thread { [self] in
            let marks = [
                ("updating", "updating to Hako", 1), ("in place", "put Hako", 1),
                ("open returned", "quitting for the newer Hako", 1),
                ("new started", "\\] Hako [0-9.]+ started", 2),
                ("new hotkeys", "registered the global hotkeys", 2),
                ("new ready", "the launcher's page is ready", 2),
                ("new drawn", "the launcher's page has drawn", 2),
            ].map { ($0.0, try! NSRegularExpression(pattern: $0.1), $0.2) }
            while !state.withLock({ $0.done }) {
                let now = Date().timeIntervalSince1970
                let text = (try? Record.text()) ?? ""
                let range = NSRange(text.startIndex..., in: text)
                var found: [String] = marks.compactMap {
                    $0.1.numberOfMatches(in: text, range: range) >= $0.2 ? $0.0 : nil
                }
                if kill(old, 0) != 0 { found.append("old gone") }
                state.withLock { state in
                    for name in found where !state.seen.contains(where: { $0.0 == name }) {
                        state.seen.append((name, now))
                    }
                }
                usleep(2000)
            }
        }
        thread.start()
    }
    func stop() { state.withLock { $0.done = true } }
    func report() -> String {
        let seen = state.withLock { $0.seen }
        guard let first = seen.first?.1 else { return "nothing" }
        return seen.sorted { $0.1 < $1.1 }
            .map { "\($0.0) \(Int((($0.1 - first) * 1000).rounded()))ms" }.joined(separator: ", ")
    }
}
