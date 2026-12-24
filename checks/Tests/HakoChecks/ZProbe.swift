import CoreGraphics
import Foundation
import HakoDriver
import Testing

// PROBE, not for merge: what VoiceOver says of the hotkeys.
private func mark(_ what: String) { say("\(Date().timeIntervalSince1970) >>> \(what)") }

private let root = URL(filePath: #filePath).deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

@discardableResult
private func shell(_ command: String, waits: Bool = true) throws -> Process {
    let process = Process()
    process.executableURL = URL(filePath: "/bin/bash")
    process.arguments = ["-c", command]
    process.currentDirectoryURL = root
    try process.run()
    if waits { process.waitUntilExit() }
    return process
}

private func find(_ text: String, _ hako: Hako) async throws {
    if !Launcher.windows(of: hako).isEmpty {
        try await Keyboard.press(.escape)
        try await Launcher.waitHidden(hako, "hidden")
    }
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "shown")
    try await Keyboard.paste(text, into: hako)
    try await pause(.milliseconds(700))
}

private func choose(_ app: String, _ keys: Key, _ what: String, _ hako: Hako) async throws {
    try await find(app, hako)
    try await Keyboard.press(.k, .maskCommand)
    try await pause(.milliseconds(700))
    try await Keyboard.press(.down)
    try await Keyboard.press(.enter)
    try await pause(.milliseconds(1500))
    mark("Option and \(what) is pressed for \(app)")
    try await Keyboard.press(keys, .maskAlternate)
    try await pause(.seconds(4))
}

extension Checks {
    @Suite struct ZProbe {
        @Test func inLauncher() async throws { try await listening { try await launcher() } }

        @Test func inSettings() async throws { try await listening { try await settings() } }

        @Test func inWelcome() async throws { try await listening { try await welcome() } }

        private func listening(_ body: () async throws -> Void) async throws {
            try shell("pgrep -x VoiceOver || probe/voiceover.sh")
            let heard = "/tmp/probe-heard-\(UUID().uuidString)"
            let listener = try shell("exec probe/listen.sh \(heard)", waits: false)
            defer {
                listener.terminate()
                _ = try? shell("echo '=== heard'; cat \(heard); echo '=== end'")
            }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await body()
            mark("the end")
        }

        private func launcher() async throws {
            let made = {
                let apps = try TestApps()
                for name in ["HakoKey1", "HakoKey2"] { try apps.make(name) }
                return apps
            }
            try await withTestApps(made) { _ in
                try await withHako(japanese + ["--login"], start: .opened) { hako in
                    try await Record.wait(
                        for: "it listens", in: hako, lines: "registered the global hotkeys")
                    try await choose("HakoKey1", .n, "N", hako)
                    try await choose("HakoKey2", .n, "N, in use,", hako)
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.escape)
                    try await choose("HakoKey2", .space, "Space, in use,", hako)
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.escape)
                    for (key, name) in [
                        (Key.comma, "comma"), (.minus, "minus"), (.backtick, "backtick"),
                    ] {
                        try await choose("HakoKey1", key, name, hako)
                        mark("the row with \(name)")
                        try await find("HakoKey1", hako)
                        try await pause(.seconds(3))
                    }
                }
            }
        }

        private func settings() async throws {
            try await withHako(japanese + ["--login"], start: .opened) { hako in
                try await Record.wait(
                    for: "it listens", in: hako, lines: "registered the global hotkeys")
                mark("the settings open")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings are in front")
                try await pause(.seconds(3))
                for _ in 0..<7 {
                    try await Keyboard.press(.tab)
                    try await pause(.milliseconds(1200))
                    mark("Tab, on \(SettingsWindow.focused(in: hako))")
                }
                try await pause(.seconds(3))
                mark("Space on it")
                try await Keyboard.press(.space)
                try await pause(.seconds(3))
                mark("Shift+Command+V, in use, is pressed")
                try await Keyboard.press(.v, [.maskShift, .maskCommand])
                try await pause(.seconds(6))
                try await Keyboard.press(.escape)
                try await pause(.seconds(1))
                mark("the page of the windows")
                try await SettingsWindow.show(.windows, in: hako)
                for _ in 0..<5 {
                    try await Keyboard.press(.tab)
                    try await pause(.seconds(2))
                    mark("Tab, on \(SettingsWindow.focused(in: hako))")
                }
            }
        }

        private func welcome() async throws {
            try await withHako(japanese, first: true, start: .opened) { hako in
                try await pause(.seconds(3))
                try await Keyboard.press(.enter)
                try await pause(.seconds(1))
                try await Keyboard.press(.enter)
                try await pause(.seconds(1))
                if (try? WelcomeWindow.buttonFrame("あとで", in: hako)) != nil {
                    try await WelcomeWindow.press("あとで", in: hako)
                }
                try await pause(.seconds(4))
                mark("on \(WelcomeWindow.line(in: hako))")
                for _ in 0..<3 {
                    try await Keyboard.chord(.right, [.maskControl, .maskAlternate])
                    try await pause(.seconds(3))
                    mark("Control+Option+Right")
                }
                try await WelcomeWindow.press("ホットキーを変更", in: hako)
                try await pause(.seconds(3))
                mark("Shift+Command+V, in use, is pressed")
                try await Pressed.shiftCommandV.press()
                try await pause(.seconds(6))
            }
        }
    }
}
