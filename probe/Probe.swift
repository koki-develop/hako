import CoreGraphics
import Foundation
import HakoDriver
import Testing

// PROBE, not for merge.
private func mark(_ what: String) {
    let front = (try? Desktop.frontmostApp()) ?? "-"
    say("\(Date().timeIntervalSince1970) >>> \(what) [front: \(front)]")
}

extension Checks {
    @Suite struct Probe {
        @Test(
            "pictures",
            arguments: [
                MacLook(.light, .white), MacLook(.light, .black), MacLook(.dark, .white),
                MacLook(.dark, .black),
                MacLook(.light, .white, reduceTransparency: true, increaseContrast: true),
                MacLook(.dark, .black, reduceTransparency: true, increaseContrast: true),
            ])
        func pictures(_ look: MacLook) async throws {
            try await withHako(japanese + ["--login"], look: look) { hako in
                try await Record.wait(
                    for: "Hako listens", in: hako, lines: "registered the global hotkeys")
                try await calculate(hako)
                try await Keyboard.press(.enter)
                let frame = try await Notice.waitShown(hako, "the notice shows")
                let clock = ContinuousClock()
                let shown = clock.now
                let wide = CGDisplayBounds(CGMainDisplayID()).width
                var last: URL?
                // How bright it is right of the text as it shows, and the last picture.
                while Notice.isShown(of: hako) {
                    let file = FileManager.default.temporaryDirectory
                        .appending(path: "notice-\(UUID().uuidString).png")
                    let at = (clock.now - shown) / .milliseconds(1)
                    try Screen.shootAll(to: file)
                    guard Notice.isShown(of: hako) else { break }
                    let picture = try Picture(contentsOf: file, pointsWide: wide)
                    let behind = median(
                        picture.luminances(
                            in: CGRect(x: frame.maxX - 15, y: frame.midY - 5, width: 6, height: 10)))
                    let ink = look.mode == .light ? 0.0 : 1.0
                    say(
                        "GLASS \(look): \(Int(at)) ms, \(format(behind)),"
                            + " contrast \(format(contrast(ink, behind)))")
                    last = file
                }
                guard let file = last else { throw CheckFailure("no picture") }
                // 300 by 160 points around it.
                let scale = try Picture(contentsOf: file, pointsWide: wide).scale
                let part = file.deletingPathExtension().appendingPathExtension("part.png")
                try run(
                    "/usr/bin/sips",
                    [
                        "-c", "\(Int(160 * scale))", "\(Int(300 * scale))", "--cropOffset",
                        "\(Int((frame.minY - 50) * scale))", "\(Int((frame.midX - 150) * scale))",
                        file.path, "--out", part.path,
                    ])
                let text = try Data(contentsOf: part).base64EncodedString()
                say("PICTURE \(look): \(text)")
            }
        }

        @Test("what VoiceOver says", arguments: [9, 10, 11, 1], [false, true])
        func says(way: Int, opened: Bool) async throws {
            let before: () async throws -> Void = { if opened { try await TextEdit.typeInEmptyDocument("1") } }
            try await withHako(
                ["--probe-way=\(way)"] + (opened ? [] : ["--login"]),
                start: opened ? .opened : .executable, before: before
            ) { hako in
                if !opened {
                    try await Record.wait(
                        for: "Hako listens", in: hako, lines: "registered the global hotkeys")
                    try await TextEdit.typeInEmptyDocument("1")
                }
                for round in 1...4 {
                    let name = "way \(way) \(opened ? "opened" : "hotkey") \(round)"
                    if opened {
                        if round > 1 { try hako.openAgain() }
                        try await Launcher.waitShownOnceOpened(hako, "the launcher shows")
                        try await typeCalculation(hako)
                    } else {
                        try await calculate(hako)
                    }
                    try await pause(.seconds(2))
                    mark("\(name): Enter")
                    try await Keyboard.press(.enter)
                    try await pause(.seconds(4))
                    mark("\(name): end")
                }
            }
        }
    }
}
