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
    try await pause(.milliseconds(300))
    let started = TrialRecording.now()
    try await act()
    try await pause(.milliseconds(900))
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
        @Test("frames", .timeLimit(.minutes(6)))
        func frames() async throws {
            setenv("HAKO_TRIAL", "dark", 1)
            var bad = 0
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
                    func judge(_ ok: Bool) { if !ok { bad += 1 } }
                    for _ in 0..<3 {
                        judge(
                            try await film(hako, "hidden, history", at: place, allowed: "N?H") {
                                clips()
                            })
                        try await putAway(hako)
                        judge(
                            try await film(hako, "hidden, items", at: place, allowed: "N?B") {
                                items()
                            })
                        judge(
                            try await film(hako, "items to history", at: place, allowed: "B?H") {
                                clips()
                            })
                        judge(
                            try await film(hako, "history to items", at: place, allowed: "H?B") {
                                items()
                            })
                        try await putAway(hako)
                    }
                    for delay in [0, 3, 8, 15, 30, 60, 120, 400] {
                        for round in 0..<3 {
                            clips()
                            try await pause(.milliseconds(700))
                            judge(
                                try await film(
                                    hako, "close, \(delay) ms, items (\(round))", at: place,
                                    allowed: "H?N?B"
                                ) {
                                    clips()
                                    if delay > 0 { try await pause(.milliseconds(delay)) }
                                    items()
                                })
                            try await putAway(hako)
                            // On the second row the right half is bright, and on
                            // the first, where it opens, dark.
                            clips()
                            try await pause(.milliseconds(600))
                            Trial.tap(down)
                            try await pause(.milliseconds(300))
                            judge(
                                try await film(
                                    hako, "close, \(delay) ms, history (\(round))", at: place,
                                    allowed: "B?N?H"
                                ) {
                                    clips()
                                    if delay > 0 { try await pause(.milliseconds(delay)) }
                                    clips()
                                })
                            try await putAway(hako)
                        }
                    }
                }
            }
            say("TRIAL frames: \(bad) bad")
            try check(bad == 0, "\(bad) recordings show what they should not")
        }

        @Test("keys", .timeLimit(.minutes(5)))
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
                Trial.tap(40, .maskCommand)
                try await pause(.seconds(1))
                read("Command+K")
                Trial.tap(7)
                Trial.tap(down)
                try await pause(.seconds(1))
                read("x and down in the actions")
                Trial.tap(36)
                try await pause(.seconds(1))
                read("Enter on delete all")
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

        @Test("times", .timeLimit(.minutes(4)), arguments: ["many", "large"])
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
                for key: CGKeyCode in [31, 13, 45] {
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
    return file
}
