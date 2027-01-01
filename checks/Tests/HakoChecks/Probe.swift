import Foundation
import HakoDriver
import Testing

/// PROBE, not for merge: the menu opened again and again on a busy Mac.
extension Checks {
    @Suite struct Probe {
        @Test("the menu on a busy Mac", arguments: 1...6)
        func menu(_ round: Int) async throws {
            try await withHako(["--login"] + japanese) { hako in
                let clock = ContinuousClock()
                let began = clock.now
                for turn in 1...6 {
                    _ = try await MenuBar.look(hako)
                    say("PROBE menu \(round).\(turn) after \(began.duration(to: clock.now))")
                }
            }
        }
    }
}
