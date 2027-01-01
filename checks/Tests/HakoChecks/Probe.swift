import Foundation
import HakoDriver
import Testing

/// PROBE, not for merge: what closes the menu of Hako while it is open.
extension Checks {
    @Suite struct Probe {
        @Test("what closes the menu")
        func menu() async throws {
            try await withHako(["--login"] + japanese) { hako in
                let clock = ContinuousClock()
                for round in 1...3 {
                    for what in ["nothing", "activate", "quit", "kill", "open"] {
                        if what != "open" {
                            try await TextEdit.typeInEmptyDocument("1")
                        } else {
                            try Desktop.activateFinder()
                            try await pause(.seconds(1))
                        }
                        _ = try await MenuBar.open(hako)
                        let began = clock.now
                        switch what {
                        case "activate": try Desktop.activateFinder()
                        case "quit": try run("/usr/bin/pkill", ["-TERM", "-x", "TextEdit"])
                        case "kill": try run("/usr/bin/pkill", ["-KILL", "-x", "TextEdit"])
                        case "open": try TextEdit.openEmptyDocument()
                        default: break
                        }
                        var closed = "it stays"
                        while began.duration(to: clock.now) < .seconds(4) {
                            if !MenuBar.isOpen(hako) {
                                closed = "closed after \(began.duration(to: clock.now))"
                                break
                            }
                            try await Task.sleep(for: .milliseconds(50))
                        }
                        say("PROBE menu \(round) \(what): \(closed)")
                        if MenuBar.isOpen(hako) { try await Keyboard.press(.escape) }
                        try await pause(.seconds(1))
                        _ = try? run("/usr/bin/pkill", ["-KILL", "-x", "TextEdit"])
                        try await pause(.seconds(1))
                    }
                }
            }
        }
    }
}
