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
                MacLook(.light, .black, reduceTransparency: true, increaseContrast: true),
                MacLook(.dark, .white, reduceTransparency: true, increaseContrast: true),
            ])
        func pictures(_ look: MacLook) async throws {
            try await withHako(japanese + ["--login"], look: look) { hako in
                try await Record.wait(
                    for: "Hako listens", in: hako, lines: "registered the global hotkeys")
                for _ in 1...4 {
                    try await calculate(hako)
                    try await Keyboard.press(.enter)
                    let frame = try await Notice.waitShown(hako, "the notice shows")
                    let file = FileManager.default.temporaryDirectory
                        .appending(path: "notice-\(UUID().uuidString).png")
                    try Screen.shootAll(to: file)
                    guard Notice.isShown(of: hako) else { continue }
                    // 300 by 200 points around it.
                    let wide = CGDisplayBounds(CGMainDisplayID()).width
                    let picture = try Picture(contentsOf: file, pointsWide: wide)
                    let scale = picture.scale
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
                    return
                }
                throw CheckFailure("no picture")
            }
        }

        @Test("what VoiceOver says", arguments: [4, 1, 2, 5, 7, 8, 3, 6], [false, true])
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
                for round in 1...2 {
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
