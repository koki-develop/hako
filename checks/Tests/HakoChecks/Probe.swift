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

/// Says whether the body passed or failed, and fails when that is not `passes`.
func expecting(_ passes: Bool, _ what: String, _ body: () async throws -> Void) async throws {
    let clock = ContinuousClock()
    let began = clock.now
    var failure: (any Error)?
    do { try await body() } catch { failure = error }
    let took = String(format: "%.1f s", (clock.now - began) / .seconds(1))
    let end = failure.map { String("failed: \($0)".prefix(260)) } ?? "passed"
    let right = (failure == nil) == passes
    say("probe: \(right ? "RIGHT" : "WRONG") \(what) \(end) (\(took))")
    try check(right, "\(what) \(end)")
}

private let developer = "Koki Sato"

extension Checks {
    @Suite struct Probe {
        @Test("shots", arguments: 0...3)
        func shots(_ times: Int) async throws {
            try await expecting(times < 3, "a picture that fails \(times) times") {
                _ = try Probing.failing(times)
            }
        }

        @Test("unread", arguments: ["for 8 s", "for good", "on"])
        func unread(_ how: String) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                if how == "on" {
                    try await SettingsWindow.pressLaunchAtLogin(in: hako)
                    try await waitLaunchAtLogin(true, hako, "the switch is pressed")
                } else {
                    Probing.stopFor(hako, how == "for good" ? 45 : 8)
                }
                try await expecting(how == "for 8 s", "a switch that is unread or on: \(how)") {
                    try check(try !SettingsWindow.shownLaunchAtLogin(in: hako), "the switch is on")
                }
                if how == "for good" { try await pause(.seconds(30)) }
            }
        }

        /// How often a press is taken back, and which way the switch goes.
        @Test("taken", arguments: [(1, false), (1, true), (9, false)])
        func taken(_ times: Int, _ on: Bool) async throws {
            try await withTidyDesktop {
                defer { try? OldLoginItem.remove() }
                try await Probing.writeFile()
                if Probing.oldIsOn == on {
                    try await SystemSettings.setBackground(developer, !on) {
                        Probing.oldIsOn != on
                    }
                    try await Probing.writeFile()
                }
                say("probe: status before \(Probing.oldStatus)")
                Probing.takeBack(developer, on, times)
                try await expecting(times < 3, "a press to \(on) taken back \(times) times") {
                    try await OldLoginItem.write(on: on)
                }
                say("probe: status after \(Probing.oldStatus)")
            }
        }

        @Test("switch", arguments: 1...40)
        func turned(_ time: Int) async throws {
            let on = time % 2 == 0
            try await withTidyDesktop {
                defer { try? OldLoginItem.remove() }
                try await busy(time % 4 >= 2) {
                    try await expecting(true, "20x switch \(time) to \(on), busy \(time % 4 >= 2)")
                    {
                        try await OldLoginItem.write(on: on)
                    }
                }
            }
        }

        @Test("github", arguments: 1...20)
        func github(_ time: Int) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await busy(time % 2 == 0) {
                    try await expecting(true, "20x github \(time), busy \(time % 2 == 0)") {
                        try await WayIn.launcherShortcut.open(hako)
                        try await SettingsWindow.pressRepository(in: hako)
                        try await wait(for: "GitHub opens in the browser", in: hako) {
                            Browser.isInFront()
                        }
                        try check(
                            try !SettingsWindow.shownLaunchAtLogin(in: hako), "the switch is on")
                    }
                }
            }
        }

        @Test("desktop", arguments: 1...20)
        func desktop(_ time: Int) async throws {
            let dark = time % 2 == 0
            try await withTidyDesktop {
                try await busy(time % 4 >= 2) {
                    try await expecting(true, "20x desktop \(time), busy \(time % 4 >= 2)") {
                        try await Appearance.set(
                            MacLook(dark ? .dark : .light, time % 3 == 0 ? .black : .white))
                        try await Appearance.restore()
                    }
                }
            }
        }
    }
}
