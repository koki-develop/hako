import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Looks at when macOS gives the titles. It fails so that it is read. Not for main.
    @Suite struct LookAtSwitcher {
        @Test(arguments: ["as it is", "told", "as it is", "told", "as it is"])
        func given(_ way: String) async throws {
            for permission in Permission.allCases { try permission.forget() }
            defer { for permission in Permission.allCases { try? permission.forget() } }
            try await withHako(japanese + ["--login"], start: .opened) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                let app = try WindowsApp([.red, .green])
                defer { app.quit() }
                for colour in [WindowsApp.Colour.red, .green] { try await app.activate(colour) }
                try await Keyboard.chord(.tab, .maskAlternate)
                try await PermissionsWindow.waitInFront(hako, "Option+Tab shows the permissions")
                try await wait(for: "neither is given", in: hako) {
                    PermissionsWindow.switches(of: hako) == [false, false]
                }
                note("give control")
                try Permission.control.give()
                note("give the screen")
                try Permission.seeScreen.give()
                note("given")
                try await wait(for: "both switches turn on", in: hako) {
                    PermissionsWindow.switches(of: hako) == [true, true]
                }
                if way == "told" {
                    try await pause(.seconds(1))
                    try run("/usr/bin/notifyutil", ["-p", "com.apple.tcc.access.changed"])
                    note("told")
                    try await pause(.milliseconds(200))
                }
                try PermissionsWindow.close(hako)
                try await app.activate(.red)
                try await app.activate(.green)
                note("look")
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try? await wait(for: "the list has titles", in: hako, timeout: .seconds(6)) {
                        !Switcher.titles(in: hako).isEmpty
                    }
                    say("saw, \(way): \(Switcher.titles(in: hako))")
                    try await Keyboard.press(.escape, .maskAlternate)
                }
                let told = try run(
                    "/usr/bin/log",
                    [
                        "show", "--last", "25s", "--info", "--debug", "--style", "compact",
                        "--predicate", "subsystem == \"com.apple.TCC\"",
                    ])
                let kept = told.split(separator: "\n").filter {
                    $0.contains("pid:\(hako.pid),") || $0.contains("me.koki.hako")
                        || $0.contains("WindowServer") || $0.contains("auth_value")
                        || $0.contains("Publish") || $0.contains("REPLY")
                }
                for line in kept.prefix(700) { say("tcc: \(line.prefix(260))") }
                throw CheckFailure("looked at")
            }
        }
    }
}

private func note(_ what: String) {
    say("time of \(what): \(Date().formatted(.iso8601.time(includingFractionalSeconds: true)))")
}
