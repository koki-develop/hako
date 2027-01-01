import AppKit
import Foundation
import HakoDriver
import Testing

/// PROBE, not for merge: the windows made out of sight, on a Mac whose processors are all
/// taken: "late" some time after Hako started, "early" before.
extension Checks {
    @Suite struct Probe {
        /// The first start ever on this Mac, whose pages are the slowest to come.
        @Test("the first start ever, on a busy Mac")
        func aFresh() async throws { try await measure("0 early hard now") }

        /// With pictures as large as the screen and texts in the history.
        @Test(
            "the history holds something, on a busy Mac",
            arguments: ["1 late hard full now", "2 late hard full now", "3 late hard full now"])
        func bFull(_ round: String) async throws { try await measure(round) }

        @Test(
            "windows made out of sight on a busy Mac",
            arguments: [
                "1 late hard now", "1 early hard now", "1 late hard keep", "1 early hard keep",
                "2 early hard now", "2 late hard now", "2 early hard keep", "2 late hard keep",
                "3 late hard now",
            ])
        func hidden(_ round: String) async throws { try await measure(round) }

        private func measure(_ round: String) async throws {
            func path(_ command: String) -> String { "/tmp/hako-probe-\(command)" }
            func ask(_ command: String) {
                _ = FileManager.default.createFile(atPath: path(command), contents: nil)
            }
            for command in ["launcher", "over", "hide", "toast", "steps", "keep"] {
                try? FileManager.default.removeItem(atPath: path(command))
            }
            if round.hasSuffix("keep") { ask("keep") }
            var hogs: [Process] = []
            defer { for hog in hogs { hog.terminate() } }
            func fill() throws {
                for _ in 0..<(3 * ProcessInfo.processInfo.activeProcessorCount) {
                    let hog = Process()
                    hog.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                    // As an app in use: with the priority of what the user waits for.
                    hog.arguments = [
                        "-c",
                        "import ctypes; ctypes.CDLL(None).pthread_set_qos_class_self_np(0x21, 0);"
                            + " any(0 for _ in iter(int, 1))",
                    ]
                    hog.standardOutput = FileHandle.nullDevice
                    try hog.run()
                    hogs.append(hog)
                }
            }
            let before = { if round.contains("early") { try fill() } }
            try await withHako(
                round.hasPrefix("0") ? japanese : ["--login"] + japanese,
                first: round.hasPrefix("0"),
                before: before
            ) { hako in
                hako.expectedErrors = ["did not draw within", "PROBE", "of the notice"]
                let clock = ContinuousClock()
                let began = clock.now
                var seen: [String] = []
                func look() throws {
                    let ps = try run("/bin/ps", ["-axo", "pid=,pri=,command="])
                    let pages = ps.split(separator: "\n")
                        .filter { $0.contains("WebKit.WebContent") }
                        .map { $0.split(separator: " ").prefix(2).joined(separator: ":") }
                    let hogs = ps.split(separator: "\n").filter { $0.contains("pthread_set_qos") }
                        .compactMap { $0.split(separator: " ").dropFirst().first }.joined(
                            separator: ",")
                    let at = began.duration(to: clock.now).components.seconds
                    seen.append("\(at)s \(pages.joined(separator: ",")) hogs \(hogs)")
                }
                func until(_ pattern: String, _ limit: Duration) async throws {
                    let from = clock.now
                    while from.duration(to: clock.now) < limit, try Record.count(pattern) == 0 {
                        try await Task.sleep(for: .milliseconds(200))
                    }
                }
                try await until("launcher's page has drawn", .seconds(40))
                for _ in 1...(round.contains("early") ? 4 : 5) {
                    try look()
                    try await Task.sleep(for: .seconds(3))
                }
                if round.contains("full") {
                    for turn in 1...4 {
                        let shot = "/tmp/hako-shot-\(turn).png"
                        _ = try run("/usr/sbin/screencapture", ["-x", shot])
                        let data = try Data(contentsOf: URL(fileURLWithPath: shot))
                        try await copy { [NSPasteboardItem.of(.png, data)] }
                        try await copy("text-copied \(turn)")
                    }
                }
                if round.contains("late") {
                    try fill()
                    try await Task.sleep(for: .seconds(3))
                }
                try look()
                ask("launcher")
                try await Task.sleep(for: .seconds(2))
                ask("over")
                try await until("PROBE over SHOWN", .seconds(20))
                try look()
                try await Task.sleep(for: .seconds(1))
                let over = Over.window(of: hako) != nil
                ask("hide")
                try await Task.sleep(for: .seconds(1))
                ask("toast")
                try await until("PROBE toast (SHOWN|GAVE-UP|NOT-READY)", .seconds(5))
                let toast = Notice.onScreen(of: hako) != nil
                ask("steps")
                try await until("PROBE steps SHOWN", .seconds(20))
                try look()
                let shown = clock.now
                var steps = StepsWindow.isShown(hako)
                while !steps, shown.duration(to: clock.now) < .seconds(8) {
                    try await Task.sleep(for: .milliseconds(50))
                    steps = StepsWindow.isShown(hako)
                }
                let late = shown.duration(to: clock.now)
                say(
                    "PROBE \(round): on the screen over \(over), toast \(toast), steps \(steps) after \(late)"
                )
                say("PROBE \(round): \(seen.joined(separator: " | "))")
                let words = [
                    "PROBE", "page has drawn", "the page of the notice is ready",
                    "over the launcher is ready", "kept copy", "clips of the history",
                ]
                for line in (try Record.text() ?? "").split(separator: "\n")
                where words.contains(where: { line.contains($0) }) {
                    say("PROBE \(round): \(line)")
                }
            }
        }
    }
}
