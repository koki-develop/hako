import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Showing and hiding the launcher, and starting Hako.
    @Suite struct ShowAndHide {
        @Test("starting Hako shows the launcher, and the record says from which commit")
        func start() async throws {
            try await withHako { hako in
                try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                try await Record.wait(
                    for: "the record says Hako started, and from which commit", in: hako,
                    lines: "started \\(commit \(HakoApp.commit), at login: false\\)")
                try await Record.wait(
                    for: "the record says the hotkeys were registered", in: hako,
                    lines: "registered the global hotkeys")
                try await Record.wait(
                    for: "the record says the list of apps was rebuilt", in: hako,
                    lines: "rebuilt the list of apps: [0-9]+ apps")
            }
        }

        @Test("Option+Space hides and shows the launcher")
        func optionSpace() async throws {
            try await withHako { hako in
                try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                let marker = "/tmp/hako-has-failed-once"
                if !FileManager.default.fileExists(atPath: marker) {
                    FileManager.default.createFile(atPath: marker, contents: nil)
                    throw CheckFailure("this fails on purpose")
                }
                try await Task.sleep(for: .seconds(3000))
                try await Keyboard.optionSpace()
                try await Launcher.waitHidden(hako, "Option+Space hides the launcher")
                try await waitStaysHidden(hako)
                try await Record.wait(
                    for: "the record says Option+Space was pressed", in: hako,
                    lines: "the hotkey of the launcher was pressed")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await holds("the launcher stays", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).count == 1
                }
            }
        }

        @Test("Escape hides the launcher")
        func escape() async throws {
            try await withHako { hako in
                _ = try await showAgain(hako)
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher")
                try await waitStaysHidden(hako)
            }
        }

        @Test("switching to another app hides the launcher")
        func anotherApp() async throws {
            try await withHako { hako in
                _ = try await showAgain(hako)
                try TextEdit.openEmptyDocument()
                try await Launcher.waitHidden(hako, "switching to another app hides the launcher")
                try await waitStaysHidden(hako)
            }
        }

        @Test(
            "a start at login does not show the launcher until Option+Space",
            arguments: [Start.atLogin, .launchd])
        func login(_ start: Start) async throws {
            defer { OldLoginItem.stop() }
            let arguments = start == .launchd ? ["--login"] : []
            try await withHako(arguments, start: start) { hako in
                try await holds(
                    "a start at login does not show the launcher", in: hako, for: .seconds(5)
                ) {
                    Launcher.windows(of: hako).isEmpty
                }
                try await Record.wait(
                    for: "the record says Hako started at login", in: hako,
                    lines: "started \\(commit \(HakoApp.commit), at login: true\\)")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(
                    hako, "Option+Space shows the launcher after a start at login")
            }
        }
    }
}
