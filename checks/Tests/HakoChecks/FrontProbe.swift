import Foundation
import HakoDriver
import Testing

/// A probe, not for merge (DEV-411): what the settings leave in front.
@Suite(.serialized) struct FrontProbe {
    static let rounds = 26

    enum Way: String {
        /// As the check that fails.
        case check
        /// With the launcher left alone for three seconds before Command+comma.
        case rested
        /// The launcher is hidden with Escape, and the settings never opened.
        case escape
    }

    @Test func front() async throws {
        for round in 1...Self.rounds {
            let way: Way = [.check, .rested, .check, .escape][round % 4]
            note("=== round \(round) \(way.rawValue)")
            do {
                try await go(way)
            } catch {
                note("VERDICT \(way.rawValue) round \(round) error \(error)")
            }
        }
    }

    private func go(_ way: Way) async throws {
        let before = { try await TextEdit.typeInEmptyDocument("1") }
        try await withHako(japanese, start: .opened, before: before) { hako in
            try await Launcher.waitShown(hako, "opening Hako shows the launcher")
            note("the launcher shows")
            if way == .rested { try await pause(.seconds(3)) }
            if way == .escape {
                note("Escape")
                try await Keyboard.press(.escape)
            } else {
                note("Command+comma")
                try await Keyboard.press(.comma, .maskCommand)
                try await SettingsWindow.waitInFront(hako, "the settings show")
                note("the settings show")
                note("Command+H")
                try await Keyboard.press(.h, .maskCommand)
            }
            try await pause(.seconds(3))
            note("VERDICT \(way.rawValue) in front: \(try Desktop.frontmostApp())")
        }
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
