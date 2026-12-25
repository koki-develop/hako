import AppKit
import Foundation
import HakoDriver
import Testing

/// Not for merge: how often the process that reads a copy is told that Hako has no
/// permission, though it has.
extension Checks {
    @Suite struct Probe {
        enum Meanwhile: String, CaseIterable {
            case nothing, resets, notifies
        }

        @Test(arguments: Meanwhile.allCases)
        func storm(_ meanwhile: Meanwhile) async throws {
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            let stream = FileManager.default.temporaryDirectory
                .appending(path: "tccd-\(meanwhile.rawValue).log")
            try Data().write(to: stream)
            let log = Process()
            log.executableURL = URL(fileURLWithPath: "/usr/bin/log")
            log.arguments = [
                "stream", "--level", "info", "--style", "compact", "--predicate",
                #"process == "tccd""#,
            ]
            log.standardOutput = try FileHandle(forWritingTo: stream)
            try log.run()
            defer { log.terminate() }
            try await withHako(["--login", "--probe-storm"], start: .opened) { hako in
                try await Record.wait(
                    for: "the history is open", in: hako, lines: "opened the clipboard history")
                let until = Date.now.addingTimeInterval(meanwhile == .nothing ? 140 : 70)
                var turns = 0
                while Date.now < until {
                    turns += 1
                    NSPasteboard.general.clearContents()
                    let item = NSPasteboardItem()
                    item.setData(Data(#"{\rtf1 a}"#.utf8), forType: .rtf)
                    item.setString("a", forType: .string)
                    NSPasteboard.general.writeObjects([item])
                    switch meanwhile {
                    case .nothing: break
                    case .resets:
                        _ = try? run(
                            "/usr/bin/sudo",
                            ["/usr/bin/tccutil", "reset", "Accessibility", "com.apple.TextEdit"])
                    case .notifies:
                        try run("/usr/bin/notifyutil", ["-p", "com.apple.tcc.access.changed"])
                    }
                    try await pause(.milliseconds(500))
                }
            }
            let lines = (try Record.text() ?? "").split(separator: "\n")
            let bad = lines.filter { $0.contains("storm bad") }
            let times = lines.filter { $0.contains("storm 50 more") }.count * 50
            say("PROBE storm \(meanwhile.rawValue): \(bad.count) bad of \(times) or more")
            for line in bad.prefix(12) { say("PROBE   \(line)") }
            let told = try String(contentsOf: stream, encoding: .utf8).split(separator: "\n")
            say("PROBE   tccd said \(told.count) lines")
            guard let first = bad.first?.firstMatch(of: /bad at ([0-9]+)/),
                let time = Double(first.1)
            else { return }
            let formatter = DateFormatter()
            formatter.dateFormat = "yyyy-MM-dd HH:mm:ss.SSS"
            let from = formatter.string(from: Date(timeIntervalSince1970: time / 1000 - 1.2))
            let to = formatter.string(from: Date(timeIntervalSince1970: time / 1000 + 0.1))
            for line in told where String(line.prefix(23)) >= from && String(line.prefix(23)) <= to
            {
                say("TCCD \(line.prefix(420))")
            }
        }
    }
}
