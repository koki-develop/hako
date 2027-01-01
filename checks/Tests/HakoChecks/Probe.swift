import AppKit
import Foundation
import HakoDriver
import Testing

/// PROBE, not for merge: how long until the windows made out of sight are on the screen, on a
/// Mac whose processors are all taken by what has the priority of an app in use.
extension Checks {
    @Suite struct Probe {
        @Test(
            "windows made out of sight on a busy Mac",
            arguments: [
                "1 idle", "1 late", "2 idle", "2 late", "3 idle", "3 late", "4 idle", "4 late",
            ])
        func onScreen(_ round: String) async throws {
            func path(_ command: String) -> String { "/tmp/hako-probe-\(command)" }
            func ask(_ command: String) {
                _ = FileManager.default.createFile(atPath: path(command), contents: nil)
            }
            for command in [
                "launcher", "over", "hide", "toast", "steps", "close", "made", "beside", "keep",
            ] {
                try? FileManager.default.removeItem(atPath: path(command))
            }
            let first = round.hasPrefix("0")
            var hogs: [Process] = []
            defer { for hog in hogs { hog.terminate() } }
            func fill() throws {
                for turn in 1...(3 * ProcessInfo.processInfo.activeProcessorCount) {
                    let hog = Process()
                    hog.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                    hog.arguments = [
                        "-c",
                        "import ctypes; c = ctypes.CDLL(None);"
                            + " r = c.pthread_set_qos_class_self_np(0x21, 0);"
                            + " open('/tmp/hako-hog-\(turn)', 'w').write(f'{r} {c.qos_class_self():#x}');"
                            + " any(0 for _ in iter(int, 1))",
                    ]
                    hog.standardOutput = FileHandle.nullDevice
                    try hog.run()
                    hogs.append(hog)
                }
            }
            let before = {
                if first || round.contains("early") || round.contains("soon") { try fill() }
            }
            try await withHako(
                first ? japanese : ["--login"] + japanese, first: first, before: before
            ) { hako in
                hako.expectedErrors = ["did not draw within", "PROBE", "of the notice", "WebKit"]
                let clock = ContinuousClock()
                let began = clock.now
                func look(_ what: String) throws {
                    let ps = try run("/bin/ps", ["-axo", "pid=,pri=,stat=,pcpu=,command="])
                    let pages = ps.split(separator: "\n")
                        .filter { $0.contains("WebKit.WebContent") }
                        .map { $0.split(separator: " ").prefix(3).joined(separator: ":") }
                    let taken = ps.split(separator: "\n").filter { $0.contains("pthread_set_qos") }
                        .compactMap { $0.split(separator: " ").dropFirst(3).first }.joined(
                            separator: ",")
                    let at = began.duration(to: clock.now).components.seconds
                    say(
                        "PROBE \(round): \(what) \(at)s pages \(pages.joined(separator: " ")) cpu \(taken)"
                    )
                }
                /// Asks for the window and waits until it is on the screen.
                func time(_ command: String, _ shows: () -> Bool) async throws {
                    let from = clock.now
                    ask(command)
                    var looks = 0
                    var longest = Duration.zero
                    var seen = false
                    while !seen, from.duration(to: clock.now) < .seconds(20) {
                        let look = clock.now
                        seen = shows()
                        longest = max(longest, look.duration(to: clock.now))
                        looks += 1
                        if !seen { try await Task.sleep(for: .milliseconds(15)) }
                    }
                    let took = from.duration(to: clock.now).components
                    let ms = took.seconds * 1000 + took.attoseconds / 1_000_000_000_000_000
                    say(
                        "PROBE \(round): TIME \(command) \(seen ? "\(ms)" : "NEVER") looks \(looks) longest \(longest)"
                    )
                }
                let drawn = clock.now
                while drawn.duration(to: clock.now) < .seconds(40),
                    try Record.count("launcher's page has drawn") == 0
                {
                    try await Task.sleep(for: .milliseconds(50))
                }
                if round.contains("soon") {
                    ask("launcher")
                    try await time("over") { Over.window(of: hako) != nil }
                    return
                }
                try look("drawn")
                for turn in 1...4 {
                    let shot = "/tmp/hako-shot-\(turn).png"
                    _ = try run("/usr/sbin/screencapture", ["-x", shot])
                    let data = try Data(contentsOf: URL(fileURLWithPath: shot))
                    try await copy { [NSPasteboardItem.of(.png, data)] }
                    try await copy("text-copied \(turn)")
                }
                try look("copied")
                if round.contains("late") {
                    try fill()
                    try await Task.sleep(for: .seconds(4))
                }
                if round.contains("killed") {
                    _ = try? run("/usr/bin/pkill", ["-9", "-f", "WebKit.WebContent"])
                    try await Task.sleep(for: .seconds(5))
                }
                try look("before")
                ask("launcher")
                try await Task.sleep(for: .seconds(2))
                try await time("over") { Over.window(of: hako) != nil }
                try await Task.sleep(for: .seconds(1))
                ask("hide")
                try await Task.sleep(for: .seconds(1))
                try await time("toast") { Notice.isShown(of: hako) }
                try await time("steps") { StepsWindow.isShown(hako) }
                ask("close")
                try await Task.sleep(for: .seconds(1))
                ask("made")
                try await Task.sleep(for: .seconds(10))
                try look("made 10 s ago, shows \(StepsWindow.isShown(hako))")
                try await time("beside") { StepsWindow.isShown(hako) }
                let qos = hogs.indices.compactMap {
                    try? String(contentsOfFile: "/tmp/hako-hog-\($0 + 1)", encoding: .utf8)
                }
                say("PROBE \(round): hogs \(qos.joined(separator: ", "))")
                for line in (try Record.text() ?? "").split(separator: "\n")
                where ["PROBE", "has drawn", "is ready", "clips of"].contains(where: line.contains)
                {
                    say("PROBE \(round): \(line)")
                }
            }
        }
    }
}
