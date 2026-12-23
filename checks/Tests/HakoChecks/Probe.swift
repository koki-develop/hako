import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// Opens the settings and the welcome again and again, and tells which showed
/// without all of it. It fails for none, as it runs with the old Hako too.
@Suite(.serialized, .timeLimit(.minutes(20)))
struct Probe {
    private var folder: URL {
        URL(fileURLWithPath: ProcessInfo.processInfo.environment["PROBE_FOLDER"] ?? "/tmp")
    }

    private func tell(_ looks: [ShowLook], _ name: String, still: Bool) throws {
        let verdict = FirstShowVerdict(looks, still: still)
        let problems = verdict.problems(of: name)
        say("PROBE \(name): \(problems.isEmpty ? "whole" : problems.joined())")
        for look in verdict.shown { say("PROBE   \(look)") }
        if let first = verdict.shown.first, let last = looks.last {
            try first.picture.write(to: folder.appending(path: "\(name)-first.png"))
            try last.picture.write(to: folder.appending(path: "\(name)-last.png"))
        }
    }

    private func settled(_ hako: Hako) async throws -> CGRect {
        try await wait(for: "the settings are on the screen", in: hako) {
            !SettingsWindow.windows(of: hako).isEmpty
        }
        try await Task.sleep(for: .seconds(2))
        return try SettingsWindow.frame(of: hako)
    }

    @Test func settings() async throws {
        for start in 0...20 {
            do {
                try await withHako(["--login"] + japanese, look: MacLook(.dark, .white)) { hako in
                    try await Record.wait(
                        for: "Hako has started", in: hako, lines: "the launcher's page has drawn")
                    let looks = try await ShowLook.film {
                        try await MenuBar.choose("設定…", in: hako)
                        return try await settled(hako)
                    }
                    try tell(looks, String(format: "settings-%02d", start), still: true)
                    // Closed and opened again in the same Hako, in a few of them.
                    guard start % 4 == 1 else { return }
                    try SettingsWindow.close(hako)
                    try await SettingsWindow.waitClosed(hako, "the settings close")
                    let again = try await ShowLook.film {
                        try await MenuBar.choose("設定…", in: hako)
                        return try await settled(hako)
                    }
                    try tell(again, String(format: "settingsagain-%02d", start), still: true)
                }
            } catch {
                say("PROBE settings \(start) FAILED")
            }
        }
    }

    /// From the launcher of a Hako opened as from the Finder.
    @Test func settingsFromTheLauncher() async throws {
        for start in 0..<5 {
            do {
                try await withHako(japanese, look: MacLook(.dark, .white), start: .opened) { hako in
                    _ = try await showAgain(hako)
                    let looks = try await ShowLook.film {
                        try await Keyboard.press(.comma, .maskCommand)
                        return try await settled(hako)
                    }
                    // The launcher was there before the settings, in some of these.
                    let name = String(format: "settingslauncher-%02d", start)
                    try tell(looks, name, still: true)
                    for (at, look) in looks.filter(\.shown).prefix(12).enumerated() {
                        try look.picture.write(to: folder.appending(path: "\(name)-\(at).png"))
                    }
                }
            } catch {
                say("PROBE settingsFromTheLauncher \(start) FAILED")
            }
        }
    }

    @Test func welcome() async throws {
        for start in 0..<20 {
            do {
                var (from, to) = (0.0, 0.0)
                let looks = try await ShowLook.film {
                    var frame = CGRect.zero
                    try await withHako(
                        japanese, first: true, look: MacLook(.dark, .white, reduceMotion: false),
                        start: .opened, before: { from = Frame.now() }
                    ) { hako in
                        try await wait(for: "the welcome is on the screen", in: hako) {
                            !WelcomeWindow.windows(of: hako).isEmpty
                        }
                        try await Task.sleep(for: .seconds(2))
                        frame = try WelcomeWindow.frame(of: hako)
                        to = Frame.now()
                    }
                    return frame
                }.filter { (from..<to).contains($0.time) }
                try tell(looks, String(format: "welcome-%02d", start), still: false)
            } catch {
                say("PROBE welcome \(start) FAILED")
            }
        }
    }
}
