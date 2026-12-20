import Foundation
import HakoDriver
import Testing

// A probe for DEV-391, not for merge: the frames of the launcher shown again,
// which the verdict on the first show is measured against.
extension Checks {
    @Suite struct FirstShowProbe {
        @Test("probe: frames of the launcher shown again", arguments: ["start", "login"])
        func again(_ how: String) async throws {
            try await withHako(how == "login" ? ["--login"] : [], look: MacLook(.dark, .white)) {
                hako in
                try await Record.wait(
                    for: "drawn", in: hako, lines: "the launcher's page has drawn")
                try await pause(.seconds(3))
                if how == "start" {
                    try await Keyboard.optionSpace()
                    try await Launcher.waitHidden(hako, "hidden")
                    try await pause(.seconds(1))
                }
                for round in 1...2 {
                    let filming = try await Filming.start()
                    try await pause(.seconds(1))
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "shown")
                    try await pause(.seconds(2))
                    let frame = Launcher.window(of: hako)!.frame
                    let looks = try await filming.stop(measuring: frame)
                    let shown = FirstShowVerdict(looks).shown
                    say("PROBE stripes \(how) \(round)\n" + filming.stripes(looks, in: frame, count: 3))
                    try filming.dump(looks, to: URL(fileURLWithPath: "/tmp/frames/\(how)-\(round)-\(Int(Date().timeIntervalSince1970))"), count: 4)
                    say("PROBE \(how) round \(round): " + shown.prefix(14).map { "\($0.edges)\($0.bottom ? "" : "b")" }.joined(separator: " "))
                    try await Keyboard.optionSpace()
                    try await Launcher.waitHidden(hako, "hidden")
                    try await pause(.seconds(1))
                }
            }
        }
    }
}
