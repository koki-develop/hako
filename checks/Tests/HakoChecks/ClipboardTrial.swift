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
        static let ways = ["after"]

        @Test(
            "frames", .timeLimit(.minutes(3)),
            arguments: ["open", "items", "history"])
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
                    let ends = ContinuousClock.now + .seconds(35)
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

        @Test("keys", .timeLimit(.minutes(3)))
        func keys() async throws {
            setenv("HAKO_TRIAL", "photo", 1)
            try await withHakoOverTextEdit(japanese) { hako in
                func read(_ what: String) {
                    let view = Accessibility.view(of: hako).map(String.init(describing:))
                    say("TRIAL \(what): \(view ?? "no view") focus: \(Trial.focused(in: hako))")
                    say("TRIAL \(what): TextEdit \(TextEdit.text() ?? "nothing")")
                }
                try await Record.wait(for: "ready", in: hako, lines: "page has drawn")
                try await pause(.seconds(2))
                clips()
                try await Launcher.waitShown(hako, "the history shows")
                _ = Accessibility.view(of: hako)
                try await Keyboard.type("git")
                try await pause(.seconds(1))
                read("typed git into the history")
                await attach([try picture(hako, "2-found")])
                items()
                Trial.tap(1)
                try await pause(.seconds(1))
                read("s typed right after the items were asked for in place")
                clips()
                Trial.tap(5)
                try await pause(.seconds(1))
                read("g typed right after the history was asked for in place")
                Trial.tap(escape)
                Trial.tap(12)
                try await pause(.seconds(1))
                read("q typed right after Escape")
                clips()
                try await pause(.milliseconds(300))
                Trial.tap(13)
                try await pause(.seconds(1))
                read("w typed 0.3 s after the history was asked for")
                clips()
                try await pause(.seconds(1))
                clips()
                try await pause(.seconds(1))
                read("opened again")
                await attach([try picture(hako, "1-open")])
                Trial.tap(40, .maskCommand)
                try await pause(.seconds(1))
                read("Command+K")
                await attach([try picture(hako, "3-actions")])
                Trial.tap(7)
                Trial.tap(down)
                try await pause(.seconds(1))
                read("x and down in the actions")
                Trial.tap(36)
                try await pause(.seconds(1))
                read("Enter on delete all")
                await attach([try picture(hako, "4-all")])
                Trial.tap(escape)
                try await pause(.milliseconds(500))
                read("Escape once")
                Trial.tap(escape)
                try await pause(.milliseconds(500))
                read("Escape twice")
                Trial.tap(7, .maskCommand)
                try await pause(.seconds(1))
                read("Command+X")
                Trial.tap(7, .maskCommand)
                Trial.tap(7, .maskCommand)
                try await pause(.seconds(1))
                read("Command+X twice at once")
                Trial.tap(escape)
                try await pause(.seconds(1))
                read("closed")
                try hako.openAgain()
                try await pause(.seconds(2))
                read("opened from the Finder")
                Trial.tap(escape)
                try await pause(.seconds(1))
                clips()
                try await pause(.seconds(1))
                try hako.openAgain()
                try await pause(.seconds(2))
                read("opened from the Finder over the history")
                Trial.tap(escape)
                try await pause(.seconds(1))

                say("TRIAL the input method: \(await Trial.useJapanese())")
                try await pause(.seconds(2))
                clips()
                try await pause(.seconds(1))
                for key: CGKeyCode in [40, 0, 45, 0] { Trial.tap(key) }
                try await pause(.seconds(1))
                read("kana composing in the history")
                await attach([try picture(hako, "compose")])
                Trial.tap(40, .maskCommand)
                try await pause(.seconds(1))
                read("Command+K while composing")
                items()
                try await pause(.seconds(1))
                read("the items asked for while composing")
                for key: CGKeyCode in [40, 0] { Trial.tap(key) }
                try await pause(.seconds(1))
                read("ka composing in the items")
                clips()
                try await pause(.seconds(1))
                read("the history asked for while composing in the items")
                for key: CGKeyCode in [40, 0] { Trial.tap(key) }
                try await pause(.milliseconds(500))
                clips()
                try await pause(.seconds(1))
                read("closed while composing")
                items()
                try await pause(.seconds(1))
                read("the items after closing while composing")
                Trial.tap(escape)
                Trial.tap(escape)
                try await pause(.milliseconds(500))
                clips()
                try await pause(.seconds(1))
                Trial.tap(40, .maskCommand)
                try await pause(.milliseconds(500))
                for key: CGKeyCode in [40, 0] { Trial.tap(key) }
                try await pause(.seconds(1))
                read("ka typed in the actions")
                await Trial.useRoman()
            }
        }

        @Test("times", .timeLimit(.minutes(3)), arguments: ["many", "large", "line"])
        func times(_ what: String) async throws {
            setenv("HAKO_TRIAL", what, 1)
            try await withHako(japanese + ["--login"]) { hako in
                try await Record.wait(for: "ready", in: hako, lines: "page has drawn")
                try await pause(.seconds(3))
                for _ in 0..<4 {
                    clips()
                    try await pause(.seconds(3))
                    clips()
                    try await pause(.seconds(1))
                }
                clips()
                try await pause(.milliseconds(300))
                for key: CGKeyCode in [0, 13, 45] {
                    Trial.tap(key)
                    try await pause(.seconds(2))
                }
                for _ in 0..<3 {
                    Trial.tap(51)
                    try await pause(.seconds(2))
                }
                for _ in 0..<4 {
                    Trial.tap(down)
                    try await pause(.seconds(2))
                }
                Trial.tap(121)
                try await pause(.seconds(1))
                await attach([try picture(hako, "times-\(what)")])
                for _ in 0..<9 {
                    Trial.tap(121)
                    try await pause(.milliseconds(150))
                }
                try await pause(.milliseconds(300))
                await attach([try picture(hako, "times-\(what)-down")])
            }
        }

        @Test("tidied", .timeLimit(.minutes(3)))
        func tidied() async throws {
            setenv("HAKO_TRIAL", "many", 1)
            try await withHako(japanese + ["--login"]) { hako in
                try await Record.wait(for: "ready", in: hako, lines: "page has drawn")
                try await pause(.seconds(2))
                clips()
                try await pause(.seconds(2))
                Trial.tap(7, .maskCommand)
                try await pause(.seconds(1))
                clips()
                try await pause(.seconds(65))
                try await Record.wait(for: "tidied", in: hako, lines: "TRIAL tidied")
                clips()
                try await pause(.seconds(2))
                let view = Accessibility.view(of: hako).map(String.init(describing:))
                say("TRIAL after tidying: \((view ?? "nothing").prefix(200))")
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
