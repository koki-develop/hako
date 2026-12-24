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

/// A picture of a part of the screen, in the log.
private func picture(_ name: String, _ part: CGRect) throws {
    let numbers = [part.minX, part.minY, part.width, part.height].map { String(Int($0)) }
    try shell("probe/picture.sh \(name) \(numbers.joined(separator: ","))")
}

private func pictureOfLauncher(_ name: String, _ hako: Hako) throws {
    guard let window = Launcher.window(of: hako) else { return say("no launcher for \(name)") }
    try picture(name, window.frame)
}

/// Every modifier with Space, which is too long for one line.
private let long: CGEventFlags = [.maskControl, .maskAlternate, .maskShift, .maskCommand]

private func listening(_ body: () async throws -> Void) async throws {
    try shell("pgrep -x VoiceOver || probe/voiceover.sh")
    let heard = "/tmp/probe-heard-\(UUID().uuidString)"
    let listener = try shell("exec probe/listen.sh \(heard)", waits: false)
    defer {
        listener.terminate()
        _ = try? shell("echo '=== heard'; cat \(heard); echo '=== end'")
    }
    try await body()
    mark("the end")
}

extension Checks {
    @Suite struct ZProbe {
        /// What says that keys are in use, in one line and in two.
        @Test func inUse() async throws {
            try shell("probe/kyoko.sh")
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await listening {
                try await withTestApps(TestApps.init) { apps in
                    try apps.make("HakoKey1")
                    try await withHako(japanese + ["--login"], start: .opened) { hako in
                        try await Record.wait(
                            for: "it listens", in: hako, lines: "registered the global hotkeys")
                        try await MenuBar.choose("設定…", in: hako)
                        try await SettingsWindow.waitInFront(hako, "the settings are in front")
                        try await SettingsWindow.show(.windows, in: hako)
                        try await SettingsWindow.pressHotkey(.switcher, in: hako)
                        try await pause(.seconds(1))
                        try await Keyboard.chord(.space, long)
                        try await pause(.seconds(1))
                        let now = SettingsWindow.hotkey(.switcher, in: hako)
                        mark("the hotkey of the switcher is \(now ?? "none")")
                        try await SettingsWindow.show(.general, in: hako)
                        try await SettingsWindow.pressHotkey(.launcher, in: hako)
                        try await pause(.seconds(1))
                        let field = try SettingsWindow.hotkeyFrame(.launcher, in: hako)
                        let part = CGRect(
                            x: field.maxX - 400, y: field.minY - 60, width: 420, height: 180)
                        mark("settings: Shift+Command+V, in use")
                        try await Pressed.shiftCommandV.press()
                        try await pause(.seconds(3))
                        try picture("settings-one", part)
                        mark("settings: every modifier and Space, in use")
                        try await Keyboard.chord(.space, long)
                        try await pause(.seconds(3))
                        try picture("settings-two", part)
                        try await Keyboard.press(.escape)
                        try await Keyboard.press(.w, .maskCommand)

                        try await openActions(hako, of: "HakoKey1") { !$0.isEmpty }
                        let bottom = Accessibility.keys(in: hako).map(\.name)
                        say("AX bottom: \(bottom)")
                        say("AX actions: \(Accessibility.actions(in: hako) ?? [])")
                        try await pause(.seconds(1))
                        try pictureOfLauncher("actions", hako)
                        try await Keyboard.press(.down)
                        try await Keyboard.press(.enter)
                        try await waitChoice("HakoKey1 のホットキー\(waiting)", hako)
                        mark("launcher: Shift+Command+V, in use")
                        try await Pressed.shiftCommandV.press()
                        try await pause(.seconds(3))
                        try pictureOfLauncher("launcher-one", hako)
                        mark("launcher: every modifier and Space, in use")
                        try await Keyboard.chord(.space, long)
                        try await pause(.seconds(3))
                        try pictureOfLauncher("launcher-two", hako)
                        say("AX of the choice: \(Accessibility.words(in: hako))")
                        for _ in 0..<4 {
                            try await Keyboard.chord(.right, [.maskControl, .maskAlternate])
                            try await pause(.seconds(1))
                            mark("Control+Option+Right")
                        }
                    }
                }
            }
        }

        /// The keys beside the actions of the history.
        @Test func inHistory() async throws {
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await listening {
                try await withHako(japanese + ["--login"], start: .opened) { hako in
                    try await Record.wait(
                        for: "it listens", in: hako, lines: "registered the global hotkeys")
                    try await copy("one-copied")
                    try await openHistory(hako, listing: ["one-copied"])
                    try await pause(.seconds(1))
                    mark("Command+K")
                    try await Keyboard.press(.k, .maskCommand)
                    try await pause(.seconds(2))
                    say("AX actions: \(Accessibility.actions(in: hako) ?? [])")
                    try pictureOfLauncher("history", hako)
                    for _ in 0..<3 {
                        mark("Down")
                        try await Keyboard.press(.down)
                        try await pause(.seconds(2))
                    }
                }
            }
        }

        /// The buttons that uninstall an app or not.
        @Test func inUninstall() async throws {
            try FinderPermission.give()
            try await listening {
                try await withTestApps(TestApps.init) { apps in
                    try apps.make("HakoKey1")
                    try await withHako(japanese, start: .opened) { hako in
                        _ = try await showAgain(hako)
                        try await openActions(hako, of: "HakoKey1", [setHotkey, uninstall])
                        try await Keyboard.press(.down, times: 2)
                        try await Keyboard.press(.enter)
                        try await pause(.seconds(3))
                        say("AX buttons: \(Accessibility.keys(in: hako).map(\.name))")
                        try pictureOfLauncher("uninstall", hako)
                        for _ in 0..<8 {
                            try await Keyboard.chord(.right, [.maskControl, .maskAlternate])
                            try await pause(.seconds(1))
                            mark("Control+Option+Right")
                        }
                        try await Keyboard.press(.escape)
                        try await pause(.seconds(1))
                    }
                }
            }
        }
    }
}
