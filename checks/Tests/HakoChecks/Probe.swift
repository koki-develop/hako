import Foundation
import HakoDriver
import Testing

/// PROBE, not for merge: the settings opened on a Mac whose processors are all taken, with
/// their page kept running and without.
extension Checks {
    @Suite struct Probe {
        @Test(
            "settings on a busy Mac",
            arguments: [
                "1 slow now", "1 slow kept", "1 slow busy now", "1 slow busy kept",
                "1 early busy now", "1 early busy kept", "2 slow kept", "2 slow now",
                "2 slow busy kept", "2 slow busy now", "2 early busy kept", "2 early busy now",
                "3 slow now", "3 slow kept", "3 slow busy now", "3 slow busy kept",
                "3 early busy now", "3 early busy kept",
            ])
        func settings(_ round: String) async throws {
            let flag = "/tmp/hako-no-keep"
            try? FileManager.default.removeItem(atPath: flag)
            if round.hasSuffix("now") {
                _ = FileManager.default.createFile(atPath: flag, contents: nil)
            }
            let slow = "/tmp/hako-slow"
            try? FileManager.default.removeItem(atPath: slow)
            if round.contains("slow") {
                _ = FileManager.default.createFile(atPath: slow, contents: nil)
            }
            var hogs: [Process] = []
            defer { for hog in hogs { hog.terminate() } }
            let fill = {
                for _ in 0..<(3 * ProcessInfo.processInfo.activeProcessorCount) {
                    let hog = Process()
                    hog.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
                    hog.standardOutput = FileHandle.nullDevice
                    try hog.run()
                    hogs.append(hog)
                }
            }
            let before = { if round.contains("early") { try fill() } }
            try await withHako(["--login"] + japanese, before: before) { hako in
                hako.expectedErrors = ["did not draw within"]
                try await Record.wait(
                    for: "the launcher has drawn", in: hako, lines: "launcher's page has drawn")
                try await pause(.seconds(1))
                try await MenuBar.choose("設定…", in: hako)
                if round.contains("slow busy") { try fill() }
                let clock = ContinuousClock()
                let began = clock.now
                var seen: [String] = []
                while began.duration(to: clock.now) < .seconds(13) {
                    let ps = try run("/bin/ps", ["-axo", "pri=,command="])
                    let pages = ps.split(separator: "\n")
                        .filter { $0.contains("WebKit.WebContent") }
                        .compactMap { $0.split(separator: " ").first.map(String.init) }
                    let at = began.duration(to: clock.now).components
                    seen.append("\(at.seconds)s \(pages.joined(separator: ","))")
                    if try Record.count("the page of settings is ready") > 0,
                        try Record.count("showed the window of settings") > 0
                    {
                        break
                    }
                    try await Task.sleep(for: .milliseconds(700))
                }
                let text = try Record.text() ?? ""
                let lines = text.split(separator: "\n").filter {
                    $0.contains(" settings ") || $0.contains("of settings")
                }
                .map { $0.replacing("[INFO][hako_lib::base::windows]", with: "") }
                say("PROBE \(round): \(seen.joined(separator: " | "))")
                say("PROBE \(round): \(lines.joined(separator: " // "))")
            }
        }

        @Test("where the icon is as the clock goes over midnight")
        func clock() async throws {
            try await withHako(["--login"] + japanese) { hako in
                hako.expectedErrors = ["a"]
                _ = try await MenuBar.settledIconFrame(of: hako)
                let began = Date()
                let ticks = ContinuousClock().now
                for analog in [false, true] {
                    try run(
                        "/usr/bin/defaults",
                        [
                            "write", "com.apple.menuextra.clock", "IsAnalog", "-bool", "\(analog)",
                        ])
                    _ = try? run("/usr/bin/killall", ["ControlCenter"])
                    try await pause(.seconds(5))
                    for start in ["12252359.55", "12260959.55", "12261259.55"] {
                        _ = try run("/usr/bin/sudo", ["/bin/date", start])
                        var seen: [String] = []
                        for _ in 0..<12 {
                            let clock = (try? run("/bin/date", ["+%H:%M:%S"])) ?? "?"
                            let at = MenuBar.iconFrame(of: hako).map { "\($0.minX)" } ?? "none"
                            seen.append("\(clock.trimmingCharacters(in: .newlines)) \(at)")
                            try await Task.sleep(for: .milliseconds(900))
                        }
                        say("PROBE clock analog \(analog): \(seen.joined(separator: " | "))")
                    }
                }
                let now = began.addingTimeInterval(
                    Double(ticks.duration(to: ContinuousClock().now).components.seconds))
                let format = DateFormatter()
                format.dateFormat = "MMddHHmm.ss"
                _ = try run("/usr/bin/sudo", ["/bin/date", format.string(from: now)])
            }
        }
    }
}
