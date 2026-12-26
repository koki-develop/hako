import Foundation
import HakoDriver
import Testing

/// Not to be merged: films the marks of the Bots, and measures what they cost.
extension Checks {
    @Suite struct MarksTrial {
        @Test func film() async throws {
            try await withBots(12, first: "レビュー", after: 8) { hako in
                // Claude Code is downloaded first, and started for each.
                let some = ["Hako", "調べもの", "夜の作業", "メモ"]
                for name in some {
                    try await tell("hello", name, hako)
                    try await waitText("Fine.", hako, "it answers", timeout: .seconds(150))
                }
                try await pressBot("レビュー", hako)
                let window = try frame(hako)
                let area = CGRect(x: window.minX, y: window.minY, width: 330, height: window.height)
                try await filmed("ordinary", area, 24) { try await pause(.seconds(22)) }
                try await filmed("typing", area, 14) {
                    try await pause(.seconds(3))
                    for _ in 0..<10 {
                        try await Keyboard.type("a")
                        try await pause(.milliseconds(500))
                    }
                    try await pause(.seconds(4))
                }
                for name in some { try await tell("again", name, hako) }
                try await pressBot("レビュー", hako)
                try await filmed("answers", area, 26) { try await pause(.seconds(24)) }
                try await filmed("behind", area, 12) {
                    try await pause(.seconds(2))
                    try Desktop.activateFinder()
                    try await pause(.seconds(8))
                }
            }
        }

        @Test func filmOfAll() async throws {
            try await withBots(12, first: "Auto") { hako in
                let window = try frame(hako)
                let area = CGRect(x: window.minX, y: window.minY, width: 330, height: window.height)
                try await filmed("all", area, 44) { try await pause(.seconds(42)) }
            }
        }

        @Test func cost12() async throws {
            try await withBots(12, first: "レビュー") { hako in
                try await cost("ordinary 12", hako)
                try Desktop.activateFinder()
                try await pause(.seconds(2))
                try await cost("behind 12", hako)
            }
        }

        @Test func cost24() async throws {
            try await withBots(24, first: "レビュー") { try await cost("ordinary 24", $0) }
        }

        @Test func costStill12() async throws {
            try await withBots(12, first: "Still", after: 40) { hako in
                try await cost("still 12", hako)
                try await tell("hello", "Hako", hako)
                try await pressBot("Still", hako)
                try await pause(.seconds(8))
                try await cost("spinner 12", hako)
            }
        }

        @Test func cost3() async throws {
            try await withBots(3, first: "レビュー") { try await cost("ordinary 3", $0) }
        }

        @Test func costStill3() async throws {
            try await withBots(3, first: "Still") { try await cost("still 3", $0) }
        }

        @Test func costStill24() async throws {
            try await withBots(24, first: "Still") { try await cost("still 24", $0) }
        }

        @Test func costAuto12() async throws {
            try await withBots(12, first: "Auto") { try await cost("moving 12", $0) }
        }
    }
}

private func withBots(
    _ count: Int, first: String, after delay: Double = 0,
    _ body: (Hako) async throws -> Void
) async throws {
    let server = try ModelServer(saying: "Fine.", after: delay)
    try await server.start()
    defer { server.stop() }
    var talked: TalkedBefore?
    defer { try? talked?.restore() }
    let names =
        [first, "調べもの", "リリース", "夜の作業", "メモ", "翻訳", "買い物", "日報", "テスト", "献立", "読書"]
        + (12..<24).map { "Bot \($0)" }
    let start: () async throws -> Void = {
        try AiFeatures.write(on: true)
        talked = try TalkedBefore(["Before."], did: [], server: server)
        try TalkedBefore.addBots(Array(names.prefix(count - 1)))
    }
    let look = MacLook(.light, .white, reduceMotion: false)
    try await withHako(japanese + ["--login"], look: look, before: start) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        say("PROCESSES before \(try times().map { "\($0.key):\($0.value.name)" })")
        try await openBots(hako)
        try await waitText("Before.", hako, "it shows what was said before")
        try await pause(.seconds(6))
        try await body(hako)
    }
}

private func frame(_ hako: Hako) throws -> CGRect {
    guard let window = BotsWindow.windows(of: hako).first else {
        throw CheckFailure("the window of the Bots is not there")
    }
    return window.frame
}

private func pressBot(_ name: String, _ hako: Hako) async throws {
    let at = try BotsWindow.buttonFrame(starting: name, in: hako)
    try await Pointer.click(at: CGPoint(x: at.minX + 20, y: at.midY))
    try await Pointer.park()
    try await pause(.milliseconds(600))
}

private func tell(_ text: String, _ name: String, _ hako: Hako) async throws {
    try await pressBot(name, hako)
    let box = try BotsWindow.boxFrame(in: hako)
    try await Pointer.click(at: CGPoint(x: box.midX, y: box.midY))
    try await Keyboard.type(text)
    try await Keyboard.press(.enter)
}

/// Films a part of the screen for some seconds, and prints it to the log.
private func filmed(
    _ name: String, _ area: CGRect, _ seconds: Int, _ body: () async throws -> Void
) async throws {
    let file = FileManager.default.temporaryDirectory.appending(path: "film-\(UUID()).mov")
    defer { try? FileManager.default.removeItem(at: file) }
    let part = [area.minX, area.minY, area.width, area.height].map { "\(Int($0))" }
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    process.arguments = [
        "-x", "-v", "-V", "\(seconds)", "-R", part.joined(separator: ","), file.path,
    ]
    try process.run()
    try await body()
    // It does not end by itself now and then.
    for _ in 0..<40 where process.isRunning { try await pause(.milliseconds(500)) }
    if process.isRunning { process.interrupt() }
    process.waitUntilExit()
    let text = try Data(contentsOf: file).base64EncodedString()
    say("FILM \(name) \(text.count)")
    var start = text.startIndex
    while start < text.endIndex {
        let end = text.index(start, offsetBy: 8000, limitedBy: text.endIndex) ?? text.endIndex
        say("FILM-PART \(name) \(text[start..<end])")
        start = end
    }
}

/// The time on the processor that each process took so far, in seconds.
private func times() throws -> [Int: (name: String, time: Double)] {
    let lines = try run("/bin/ps", ["-axo", "pid=,time=,comm="]).split(separator: "\n")
    return lines.reduce(into: [:]) { all, line in
        let parts = line.split(separator: " ", maxSplits: 2, omittingEmptySubsequences: true)
        guard parts.count == 3, let pid = Int(parts[0]) else { return }
        let time = parts[1].split(separator: ":").compactMap { Double($0) }
            .reduce(0) { $0 * 60 + $1 }
        all[pid] = (parts[2].split(separator: "/").last.map(String.init) ?? "", time)
    }
}

private func cost(_ scene: String, _ hako: Hako) async throws {
    let before = try times()
    let from = Date()
    try await Task.sleep(for: .seconds(20))
    let after = try times()
    let seconds = Date().timeIntervalSince(from)
    let used = after.compactMap { pid, now -> String? in
        let share = (now.time - (before[pid]?.time ?? 0)) / seconds * 100
        guard share >= 0.05 || now.name.contains("WebKit") else { return nil }
        return "\(pid):\(now.name)=\(String(format: "%.2f", share))"
    }
    say("COST \(scene) | \(used.sorted().joined(separator: " | "))")
}
