import CoreGraphics
import Foundation
import HakoDriver
import Testing

// PROBE, not for merge: two lines of what is in use.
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

/// A picture of a part of the screen, in the log.
private func picture(_ name: String, _ part: CGRect) throws {
    let numbers = [part.minX, part.minY, part.width, part.height].map { String(Int($0)) }
    try shell("bash probe/picture.sh \(name) \(numbers.joined(separator: ","))")
}

private func pictureOfLauncher(_ name: String, _ hako: Hako) throws {
    guard let window = Launcher.window(of: hako) else { return say("no launcher for \(name)") }
    try picture(name, window.frame)
}

/// The keys that are in use in the pictures of Linux too: every modifier and 5 of the keypad.
private func pressLong() async throws {
    try await Keyboard.chordOfKeypad5()
}

extension Checks {
    @Suite struct ZProbe {
        @Test(arguments: [MacLook(.light, .white), MacLook(.dark, .black)])
        func inUse(_ look: MacLook) async throws {
            let mode = look.mode.rawValue
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withTestApps(TestApps.init) { apps in
                try apps.make("HakoKey1")
                try await withHako(japanese + ["--login"], look: look, start: .opened) { hako in
                    try await Record.wait(
                        for: "it listens", in: hako, lines: "registered the global hotkeys")
                    try await MenuBar.choose("設定…", in: hako)
                    try await SettingsWindow.waitInFront(hako, "the settings are in front")
                    try await SettingsWindow.show(.windows, in: hako)
                    try await SettingsWindow.pressHotkey(.switcher, in: hako)
                    try await pause(.seconds(1))
                    try await pressLong()
                    try await pause(.seconds(1))
                    let now = SettingsWindow.hotkey(.switcher, in: hako)
                    mark("the hotkey of the switcher is \(now ?? "none")")
                    try await SettingsWindow.show(.general, in: hako)
                    try await SettingsWindow.pressHotkey(.launcher, in: hako)
                    try await pause(.seconds(1))
                    let field = try SettingsWindow.hotkeyFrame(.launcher, in: hako)
                    let part = CGRect(
                        x: field.maxX - 400, y: field.minY - 60, width: 420, height: 180)
                    try await Pressed.shiftCommandV.press()
                    try await pause(.seconds(1))
                    try picture("\(mode)-settings-one", part)
                    try await pressLong()
                    try await pause(.seconds(1))
                    try picture("\(mode)-settings-two", part)
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.w, .maskCommand)

                    try await openActions(hako, of: "HakoKey1") { !$0.isEmpty }
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoKey1 のホットキー\(waiting)", hako)
                    try await Pressed.shiftCommandV.press()
                    try await pause(.seconds(1))
                    try pictureOfLauncher("\(mode)-launcher-one", hako)
                    say("AX one: \(Accessibility.words(in: hako))")
                    try await pressLong()
                    try await pause(.seconds(1))
                    try pictureOfLauncher("\(mode)-launcher-two", hako)
                    say("AX two: \(Accessibility.words(in: hako))")
                }
            }
        }
    }
}
