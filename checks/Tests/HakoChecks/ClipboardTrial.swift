import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let escape: CGKeyCode = 53
private let space: CGKeyCode = 49
private let v: CGKeyCode = 9
private let down: CGKeyCode = 125
private let shiftCommand: CGEventFlags = [.maskShift, .maskCommand]

private func items() { Trial.tap(space, .maskAlternate) }
private func clips() { Trial.tap(v, shiftCommand) }

private struct Trialed: Error, CustomStringConvertible {
    let description: String
}

/// N: no launcher. H: the history with its dark text. B: a bright right half, as
/// the items have.
private func letter(_ shot: TrialRecording.Shot) -> String {
    if shot.input < 128 { return "N" }
    return shot.right < 150 ? "H" : "B"
}

private func runs(_ shots: [TrialRecording.Shot]) -> [(String, Int, Double, Int, Int)] {
    var runs: [(String, Int, Double, Int, Int)] = []
    for shot in shots {
        let now = letter(shot)
        if let last = runs.last, last.0 == now {
            runs[runs.count - 1].1 += 1
        } else {
            runs.append((now, 1, shot.time, shot.input, shot.right))
        }
    }
    return runs
}

private func way(_ one: String) throws {
    try Data(one.utf8).write(to: URL(filePath: "/tmp/hako-trial-mode"))
}

/// Puts the launcher away, whichever way it is.
private func putAway(_ hako: Hako) async throws {
    for _ in 0..<4 where !Launcher.windows(of: hako).isEmpty {
        Trial.tap(escape)
        try await pause(.milliseconds(400))
    }
    try await pause(.milliseconds(300))
}

private func film(
    _ hako: Hako, _ what: String, at place: CGRect, allowed: String, _ act: () async throws -> Void
) async throws -> Bool {
    let recording = try await TrialRecording.start(left: Int(place.minX), top: Int(place.minY))
    try await pause(.milliseconds(150))
    let started = TrialRecording.now()
    try await act()
    try await pause(.milliseconds(500))
    let shots = try await recording.stop()
    let seen = runs(shots)
    let word = seen.map(\.0).joined()
    let ok = word.wholeMatch(of: try Regex(allowed)) != nil
    let text = seen.map {
        "\($0.0)x\($0.1)@\(Int(($0.2 - started) * 1000))ms(\($0.3),\($0.4))"
    }.joined(separator: " ")
    say("TRIAL \(ok ? "ok" : "BAD") \(what): \(text)")
    return ok
}

extension Checks {
    @Suite struct ClipboardTrial {
        @Test("frames", .timeLimit(.minutes(3)))
        func frames() async throws {
            setenv("HAKO_TRIAL", "black", 1)
            try way("after")
            try await withHako(japanese + ["--login"]) { hako in
                try await Record.wait(for: "ready", in: hako, lines: "page has drawn")
                try await pause(.seconds(3))
                items()
                try await Launcher.waitShown(hako, "the items show")
                try await pause(.seconds(1))
                guard let place = Launcher.window(of: hako)?.frame else {
                    throw Trialed(description: "no launcher")
                }
                try await putAway(hako)
                let ends = ContinuousClock.now + .seconds(40)
                while ContinuousClock.now < ends {
                    _ = try await film(hako, "images", at: place, allowed: "N?H") { clips() }
                    try await putAway(hako)
                }
            }
        }

        @Test("shown", .timeLimit(.minutes(4)), arguments: ["light"])
        func shown(_ look: String) async throws {
            setenv("HAKO_TRIAL", look == "unmade" ? look : "shown", 1)
            let wasDark = try SystemSettings.isDark()
            try SystemSettings.setDark(look == "dark")
            defer { try? SystemSettings.setDark(wasDark) }
            try await withHako(japanese + ["--login"]) { hako in
                try await Record.wait(for: "ready", in: hako, lines: "page has drawn")
                clips()
                try await Launcher.waitShown(hako, "the history shows")
                await attach([try picture(hako, "\(look)-first")])
                try await pause(.seconds(6))
                for row in 0..<(look == "unmade" ? 1 : 11) {
                    await attach([try picture(hako, "\(look)-\(row)")])
                    if look == "light" {
                        let view = Accessibility.view(of: hako).map(String.init(describing:))
                        if row == 0 || row == 8 { say("TRIAL view \(row): \(view ?? "nothing")") }
                    }
                    if row == 2 || row == 3 {
                        Trial.tap(121)
                        try await pause(.milliseconds(700))
                        await attach([try picture(hako, "\(look)-\(row)-page")])
                    }
                    Trial.tap(down)
                    try await pause(.milliseconds(1200))
                }
            }
        }

        @Test("times", .timeLimit(.minutes(6)), arguments: ["many", "pictures"])
        func times(_ what: String) async throws {
            setenv("HAKO_TRIAL", what, 1)
            try await withHako(japanese + ["--login"]) { hako in
                try await HakoDriver.wait(for: "ready", in: hako, timeout: .seconds(200)) {
                    try Record.count("TRIAL history") >= 1
                }
                try await Record.wait(for: "ready", in: hako, lines: "page has drawn")
                try await pause(.seconds(2))
                for _ in 0..<4 {
                    clips()
                    try await pause(.seconds(2))
                    clips()
                    try await pause(.seconds(1))
                }
                clips()
                try await pause(.seconds(1))
                for _ in 0..<4 {
                    Trial.tap(down)
                    try await pause(.seconds(1))
                }
                // As fast as a key held down repeats at its fastest.
                for _ in 0..<150 {
                    Trial.tap(down)
                    try await pause(.milliseconds(30))
                }
                try await pause(.seconds(2))
                await attach([try picture(hako, "times-\(what)")])
            }
        }
    }
}

private func picture(_ hako: Hako, _ name: String) throws -> URL {
    guard let window = Launcher.window(of: hako) else {
        throw Trialed(description: "no launcher for \(name)")
    }
    let file = FileManager.default.temporaryDirectory.appending(path: "trial-\(name).png")
    try Screen.shoot(window: window.id, to: file)
    let data = Array(try Data(contentsOf: file).base64EncodedString().utf8)
    for start in stride(from: 0, to: data.count, by: 30_000) {
        let part = String(decoding: data[start..<min(start + 30_000, data.count)], as: UTF8.self)
        say("SHOT \(name) \(part)")
    }
    return file
}
