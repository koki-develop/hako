import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// For a look alone, not to be merged: what macOS does when its question about
    /// pictures is not allowed.
    @Suite struct LookAtQuestion {
        @Test("after Open System Settings, with the permission left as it is")
        func settings() async throws { try await look(presses: "Open System Settings") }

        @Test("without an answer, and Hako started anew")
        func unanswered() async throws { try await look(presses: nil) }

        private func look(presses button: String?) async throws {
            for permission in Permission.allCases { try permission.give(asked: false) }
            defer { for permission in Permission.allCases { try? permission.forget() } }
            try await withHako(
                japanese + ["--login"], start: .opened, before: Remembered.forgetAskedAboutPictures
            ) { hako in
                try await Permission.waitAskingAboutPictures(hako, "macOS asks as Hako starts")
                say("=== asked: \((try? Desktop.alerts()) ?? "?")")
                guard let button else { return }
                try Desktop.press(button)
                try await Task.sleep(for: .seconds(3))
                say("=== after \(button): \(Evidence.onScreenWindows())")
                try SystemSettings.quit()
                try await list(in: hako)
            }
            guard button == nil else { return }
            // Tidying the desktop closed the question.
            try await withHako(japanese + ["--login"], remembering: true, start: .opened) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try await Task.sleep(for: .seconds(2))
                say("=== started anew: asks \(Permission.isAskingAboutPictures())")
                try await list(in: hako)
            }
        }

        private func list(in hako: Hako) async throws {
            let app = try WindowsApp([.red, .green])
            defer { app.quit() }
            for colour in [WindowsApp.Colour.red, .green] { try await app.activate(colour) }
            for round in 1...2 {
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await Task.sleep(for: .seconds(2))
                    let shares = try? Switcher.shares(of: [.red, .green], in: hako)
                    say(
                        "=== list \(round): shows \(Switcher.window(of: hako) != nil),"
                            + " asks \(Permission.isAskingAboutPictures()),"
                            + " pictures \(String(describing: shares))")
                    try await Keyboard.press(.escape, .maskAlternate)
                }
                Desktop.closeDialogs()
                try await app.activate(.green)
            }
        }
    }
}
