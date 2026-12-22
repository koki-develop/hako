import Foundation
import HakoDriver
import Testing

/// A probe, not for merge (DEV-411): what an app hidden with Command+H leaves
/// in front, by how it came there.
@Suite(.serialized) final class FrontProbe {
    private var inFront = ""
    private var when = ""

    enum Way: String, CaseIterable {
        /// As the check that fails.
        case check
        /// As the check that hides the settings of a Hako that ran already.
        case running
        /// Hako started without being opened, over TextEdit.
        case started
        /// An app that is not Hako, opened over TextEdit.
        case calculator
        /// The same, with the app opened before.
        case calculatorAgain
        /// The calculator, with no Hako running.
        case plain
    }

    @Test func front() async throws {
        await round(.plain, "first")
        if inFront != "Finder" { return }
        await round(.plain, "again")
        for app in ["Accessibility", "Dock", "Finder"] {
            let killed = try? run("/usr/bin/killall", [app])
            note("killed \(app): \(killed != nil)")
            try await pause(.seconds(5))
            await round(.plain, "without the old \(app)")
        }
        await round(.check, "last")
        await round(.running, "last")
        await round(.check, "last")
    }

    private func round(_ way: Way, _ when: String) async {
        note("=== round \(when) \(way.rawValue)")
        self.when = when
        do {
            try await go(way)
        } catch {
            note("VERDICT \(when) \(way.rawValue) error \(error)")
        }
        try? Desktop.quit("Calculator")
    }

    private func go(_ way: Way) async throws {
        let type = { try await TextEdit.typeInEmptyDocument("1") }
        switch way {
        case .check:
            try await withHako(japanese, start: .opened, before: type) { hako in
                try await Launcher.waitShown(hako, "opening Hako shows the launcher")
                try await settings(hako, way)
            }
        case .running:
            try await withHakoOverTextEdit(japanese) { hako in
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await settings(hako, way)
            }
        case .started:
            try await withHako(japanese, before: type) { hako in
                try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                try await settings(hako, way)
            }
        case .plain:
            tidyDesktop()
            try await pause(.seconds(2))
            try await type()
            try run("/usr/bin/open", ["-a", "Calculator"])
            try await wait(for: "Calculator is in front") {
                try Desktop.frontmostApp() == "Calculator"
            }
            try await pause(.seconds(1))
            try await hide(way)
        case .calculator, .calculatorAgain:
            try await withHako(["--login"] + japanese) { hako in
                if way == .calculatorAgain {
                    try run("/usr/bin/open", ["-a", "Calculator"])
                    try await pause(.seconds(2))
                }
                try await type()
                try run("/usr/bin/open", ["-a", "Calculator"])
                try await wait(for: "Calculator is in front", in: hako) {
                    try Desktop.frontmostApp() == "Calculator"
                }
                try await pause(.seconds(1))
                try await hide(way)
            }
        }
    }

    private func settings(_ hako: Hako, _ way: Way) async throws {
        note("Command+comma")
        try await Keyboard.press(.comma, .maskCommand)
        try await wait(for: "the settings show", in: hako) {
            try SettingsWindow.isInFront(hako) && Desktop.frontmostApp() == "hako"
        }
        try await hide(way)
    }

    private func hide(_ way: Way) async throws {
        note("windows before: \(windows())")
        note("spaces before: \(spaces())")
        note("Command+H")
        try await Keyboard.press(.h, .maskCommand)
        try await pause(.seconds(2))
        note("windows after: \(windows())")
        let app = try Desktop.frontmostApp()
        inFront = app
        note("VERDICT \(when) \(way.rawValue) in front: \(app)")
    }

    private func spaces() -> String {
        guard let tool = ProcessInfo.processInfo.environment["HAKO_PROBE_SPACES"] else { return "" }
        return (try? run(tool, [])) ?? "?"
    }

    private func windows() -> String {
        ScreenWindow.onScreen().map { "\($0.owner)/\($0.layer)" }.joined(separator: " ")
    }

    private func note(_ line: String) {
        guard let path = ProcessInfo.processInfo.environment["HAKO_PROBE_LOG"],
            let file = FileHandle(forWritingAtPath: path)
        else { return }
        file.seekToEndOfFile()
        let time = String(format: "%.3f", Date().timeIntervalSince1970)
        file.write(Data("\(time) \(line)\n".utf8))
        try? file.close()
    }
}
