import Foundation
import HakoDriver
import Testing

extension Checks {
    /// For a trial alone: whether the cursor in the box is what wakes the processor up.
    @Suite struct Caret {
        @Test func withoutKeyboard() async throws {
            let server = try ModelServer(saying: "After.", pace: 0.15)
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Before."], did: [], server: server)
            }
            try await withHako(japanese + ["--login"], look: Load.look, before: start) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await pause(.seconds(10))
                try await openBots(hako)
                try await waitText("Before.", hako, "it shows what was said before")
                try await pause(.seconds(8))
                for round in 1...2 {
                    try await take("focused", hako)
                    let text = try BotsWindow.textFrame("Before.", in: hako)
                    try await Pointer.click(at: CGPoint(x: text.midX, y: text.maxY + 60))
                    try await pause(.seconds(2))
                    try await take("unfocused", hako)
                    let box = try BotsWindow.boxFrame(in: hako)
                    try await Pointer.click(at: CGPoint(x: box.midX, y: box.midY))
                    try await pause(.seconds(2))
                    say("caret round \(round) is over")
                }
            }
        }
    }
}

private func take(_ scene: String, _ hako: Hako) async throws {
    say(
        "caret \(scene): the keyboard is on \(BotsWindow.focused(in: hako)), Hako in front: \(BotsWindow.isInFront(hako))"
    )
    try await HakoDriver.Load.measure(scene, hako, for: .seconds(10))
    let stacks = try run("/usr/bin/sample", ["\(hako.pid)", "3"])
    for line in stacks.split(separator: "\n")
    where line.contains("Thread_") || line.lowercased().contains("displaylink") {
        say("caret stack \(line)")
    }
}
