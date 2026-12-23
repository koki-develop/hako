import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Looks at the switcher from outside, over the windows of real apps. It fails so that
    /// it is read. Not for main.
    @Suite struct LookAtSwitcher {
        @Test(arguments: [true, false, true, false, true])
        func given(_ told: Bool) async throws {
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
                try Permission.control.give()
                try await pause(.seconds(3))
                try Permission.seeScreen.give()
                if told {
                    try run("/usr/bin/notifyutil", ["-p", "com.apple.tcc.access.changed"])
                }
                try await wait(for: "both switches turn on", in: hako) {
                    PermissionsWindow.switches(of: hako) == [true, true]
                }
                try PermissionsWindow.close(hako)
                try await app.activate(.red)
                try await app.activate(.green)
                for round in 0..<2 {
                    try await Keyboard.hold(.maskAlternate) {
                        try await Keyboard.press(.tab, .maskAlternate)
                        try await pause(.seconds(2))
                        let shares =
                            (try? Picture.window(Switcher.window(of: hako)!)).map {
                                "\($0.scale)"
                            } ?? "no picture"
                        say(
                            "given, macOS told \(told), look \(round): \(Switcher.titles(in: hako)) \(shares)"
                        )
                        if round == 0 { try show("given-\(told)-\(UUID().uuidString.prefix(4))") }
                        try await Keyboard.press(.escape, .maskAlternate)
                    }
                    try await pause(.seconds(4))
                }
                throw CheckFailure("looked at")
            }
        }
    }
}

/// Puts the picture of the screen in the log, as text.
private func show(_ name: String) throws {
    let folder = FileManager.default.temporaryDirectory
    let (png, jpeg) = (folder.appending(path: "a.png"), folder.appending(path: "a.jpg"))
    try Screen.shootAll(to: png)
    try run(
        "/usr/bin/sips",
        [
            "-s", "format", "jpeg", "-s", "formatOptions", "75", png.path, "--out", jpeg.path,
        ])
    let text = Array(try Data(contentsOf: jpeg).base64EncodedString())
    for (at, start) in stride(from: 0, to: text.count, by: 6000).enumerated() {
        let part = String(text[start..<min(start + 6000, text.count)])
        say("=== picture \(name) \(at) \(part)")
    }
}
