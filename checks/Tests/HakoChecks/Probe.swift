import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// A probe, not for merge. Keeps the Mac busy while the body runs.
func busy(_ on: Bool, _ body: () async throws -> Void) async throws {
    var all: [Process] = []
    if on {
        for _ in 0..<6 {
            let process = Process()
            process.executableURL = URL(filePath: "/usr/bin/yes")
            process.standardOutput = FileHandle.nullDevice
            try process.run()
            all.append(process)
        }
    }
    defer { for process in all { process.terminate() } }
    try await body()
}

extension Checks {
    @Suite struct Probe {
        /// DEV-498: even times look often, so they press as soon as it is there.
        @Test("background", arguments: 1...14)
        func background(_ time: Int) async throws {
            try await withTidyDesktop {
                try await busy(time % 4 >= 2) {
                    try await OldLoginItem.writeFile()
                    let wanted = !OldLoginItem.isOn
                    let often = time % 2 == 0
                    say("probe-bg: --- \(time) to \(wanted), often \(often), busy \(time % 4 >= 2)")
                    _ = try await Probing.background(
                        "Koki Sato", wanted, every: .milliseconds(often ? 10 : 500))
                }
                try SystemSettings.quit()
                try OldLoginItem.remove()
            }
        }

        /// DEV-505
        @Test("reading", arguments: 1...8)
        func reading(_ time: Int) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await busy(time % 2 == 0) {
                    say("probe-ax: --- \(time) busy \(time % 2 == 0)")
                    try await SettingsWindow.pressRepository(in: hako)
                    let began = Recording.now()
                    var (last, front, reads, bad) = ("", false, 0, 0)
                    while Recording.now() - began < 7 {
                        let before = Recording.now()
                        let now = Probing.switchReading(hako)
                        let took = Recording.now() - before
                        reads += 1
                        if !now.contains("Optional(0)") { bad += 1 }
                        let inFront = Browser.isInFront()
                        if now != last || inFront != front || took > 0.5 {
                            say(
                                String(format: "probe-ax: %.3f took %.3f ", before - began, took)
                                    + "browser \(inFront) \(now)")
                            (last, front) = (now, inFront)
                        }
                        try await pause(.milliseconds(10))
                    }
                    say("probe-ax: \(bad) of \(reads) not off")
                }
            }
        }

        /// DEV-505
        @Test("shots", arguments: 1...6)
        func shots(_ time: Int) async throws {
            try await withTidyDesktop {
                do {
                    try await Appearance.set(
                        MacLook(time % 2 == 0 ? .dark : .light, time % 2 == 0 ? .white : .black))
                } catch { say("probe-shot: set failed: \(error)") }
                try await busy(time % 4 >= 2) {
                    try SystemSettings.setDark(time % 2 != 0)
                    Probing.shots("after the mode, busy \(time % 4 >= 2)", for: 4)
                }
                let filming = try await Filming.start()
                try await pause(.seconds(1))
                await filming.cancel()
                Probing.shots("after a film", for: 2)
                try await Appearance.restore()
                Probing.shots("after restoring", for: 2)
            }
        }
    }
}
