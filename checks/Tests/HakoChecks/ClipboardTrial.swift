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
        /// How the window waits for the page: not at all, for WebKit to say it has
        /// drawn, or for two frames of the page in the window out of sight.
        static let ways = ["now", "after", "unseen"]

        @Test(
            "frames", .timeLimit(.minutes(3)),
            arguments: ["open", "open again", "items", "items again", "history", "history again"])
        func frames(_ what: String) async throws {
            setenv("HAKO_TRIAL", "dark", 1)
            try way("now")
            try await withTestApps(TestApps.thirty) { _ in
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
                    let ends = ContinuousClock.now + .seconds(75)
                    var round = 0
                    while ContinuousClock.now < ends {
                        for one in Self.ways {
                            try way(one)
                            try await take(what, one, round, hako, place)
                            try await putAway(hako)
                        }
                        round += 1
                    }
                }
            }
        }

        func take(_ what: String, _ one: String, _ round: Int, _ hako: Hako, _ place: CGRect)
            async throws
        {
            let delay = [0, 8, 30, 60][round % 4]
            if what.hasPrefix("open") {
                _ = try await film(hako, "\(one): history", at: place, allowed: "N?H") { clips() }
                try await putAway(hako)
                _ = try await film(hako, "\(one): items", at: place, allowed: "N?B") { items() }
                return
            }
            clips()
            try await pause(.milliseconds(500))
            if what.hasPrefix("items") {
                _ = try await film(
                    hako, "\(one): close, \(delay) ms, items", at: place, allowed: "H?N?B"
                ) {
                    clips()
                    if delay > 0 { try await pause(.milliseconds(delay)) }
                    items()
                }
                return
            }
            Trial.tap(down)
            try await pause(.milliseconds(200))
            _ = try await film(
                hako, "\(one): close, \(delay) ms, history", at: place, allowed: "B?N?H"
            ) {
                clips()
                if delay > 0 { try await pause(.milliseconds(delay)) }
                clips()
            }
        }

        @Test(
            "looks", .timeLimit(.minutes(4)),
            arguments: [
                MacLook(.light, .white), MacLook(.light, .black), MacLook(.dark, .black),
                MacLook(.dark, .white),
                MacLook(.light, .white, reduceTransparency: true, increaseContrast: true),
                MacLook(.dark, .black, reduceTransparency: true, increaseContrast: true),
            ])
        func looks(_ look: MacLook) async throws {
            setenv("HAKO_TRIAL", "photo", 1)
            try way("after")
            let name = look.description.replacing(" ", with: "-")
            try await withHako(japanese + ["--login"], look: look) { hako in
                try await Record.wait(for: "ready", in: hako, lines: "page has drawn")
                try await pause(.seconds(2))
                var pictures: [URL] = []
                clips()
                try await Launcher.waitShown(hako, "the history shows")
                try await pause(.seconds(1))
                pictures.append(try picture(hako, "\(name)-1-open"))
                try await Keyboard.type("24")
                try await pause(.seconds(1))
                pictures.append(try picture(hako, "\(name)-2-found"))
                Trial.tap(40, .maskCommand)
                try await pause(.seconds(1))
                pictures.append(try picture(hako, "\(name)-3-actions"))
                Trial.tap(down)
                Trial.tap(36)
                try await pause(.milliseconds(500))
                Trial.tap(down)
                try await pause(.seconds(1))
                pictures.append(try picture(hako, "\(name)-4-all"))
                Trial.tap(36)
                try await pause(.seconds(1))
                pictures.append(try picture(hako, "\(name)-5-none"))
                await attach(pictures)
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
