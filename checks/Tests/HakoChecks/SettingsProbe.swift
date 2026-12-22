import AppKit
import Foundation
import HakoDriver
import Testing

/// A probe, not for merge (DEV-344).
@Suite(.serialized, .timeLimit(.minutes(6))) struct SettingsProbe {
    @Test func light() async throws { try await scenario("light", MacLook(.light, .white)) }
    @Test func dark() async throws { try await scenario("dark", MacLook(.dark, .black)) }
}

private let page = "/tmp/hako-settings-page.png"

private func shot(_ name: String, _ file: String, width: Int? = nil) {
    let out = "/tmp/\(name).jpg"
    var arguments = ["-s", "format", "jpeg", "-s", "formatOptions", "85"]
    if let width { arguments += ["--resampleWidth", "\(width)"] }
    _ = try? run("/usr/bin/sips", arguments + [file, "--out", out])
    guard let data = FileManager.default.contents(atPath: out) else {
        say("no picture \(name)")
        return
    }
    say("SHOT \(name) \(data.base64EncodedString())")
}

private func settings(_ hako: Hako) -> ScreenWindow? {
    ScreenWindow.onScreen().first { $0.pid == hako.pid && $0.layer == 0 }
}

private func screen(_ name: String) {
    try? Screen.shootAll(to: URL(fileURLWithPath: "/tmp/all.png"))
    shot(name, "/tmp/all.png", width: 1200)
}

private func window(_ hako: Hako, _ name: String) async throws {
    guard let window = settings(hako) else {
        say("frame \(name): no settings window")
        return
    }
    say("frame \(name): \(window.frame)")
    try? FileManager.default.removeItem(atPath: page)
    try? Screen.shoot(window: window.id, to: URL(fileURLWithPath: "/tmp/window.png"))
    shot("\(name)-window", "/tmp/window.png")
    try await pause(.seconds(5))
    if let data = FileManager.default.contents(atPath: page) {
        say("PNG \(name)-page \(data.base64EncodedString())")
    }
}

private func look(_ hako: Hako, _ what: String) async throws {
    try await pause(.seconds(1))
    let info = (try? run("/usr/bin/lsappinfo", ["info", "\(hako.pid)"])) ?? "?"
    let agents =
        (try? FileManager.default.contentsOfDirectory(
            atPath: NSHomeDirectory() + "/Library/LaunchAgents")) ?? []
    say(
        "frame [\(what)] running=\(hako.isRunning) front=\((try? Desktop.frontmostApp()) ?? "?")"
            + " active=\(info.contains("(in front)")) dock=\(info.contains("type=\"Foreground\""))"
            + " settings=\(settings(hako) != nil) launcher=\(!Launcher.windows(of: hako).isEmpty)"
            + " agents=\(agents)")
}

private func scenario(_ name: String, _ mac: MacLook) async throws {
    try await withHako(["--login"], look: mac) { hako in
        try await pause(.seconds(5))
        try Desktop.activateFinder()
        try await look(hako, "start")
        try await Keyboard.optionSpace()
        try await Launcher.waitShown(hako, "shown")
        try await Keyboard.type("hako")
        try await look(hako, "typed hako")
        screen("\(name)-search")
        try await Keyboard.press(.enter)
        for i in 0..<6 {
            if let window = settings(hako) {
                say("frame first seen at \(i): \(window.frame)")
                try? Screen.shoot(window: window.id, to: URL(fileURLWithPath: "/tmp/f.png"))
                shot("\(name)-first\(i)", "/tmp/f.png", width: 500)
            }
            try await pause(.milliseconds(60))
        }
        try await look(hako, "enter")
        screen("\(name)-open")
        try await window(hako, "\(name)-off")
        if let frame = settings(hako)?.frame {
            try await Pointer.click(at: CGPoint(x: frame.maxX - 50, y: frame.minY + 72))
            try await Pointer.park()
            try await look(hako, "switched on")
            try await window(hako, "\(name)-on")
            try await Pointer.click(at: CGPoint(x: frame.maxX - 50, y: frame.minY + 72))
            try await Pointer.park()
            try await look(hako, "switched off")
        }
        try await Keyboard.optionSpace()
        try await look(hako, "launcher over the settings")
        screen("\(name)-launcher-over")
        try await Keyboard.press(.q, .maskCommand)
        try await look(hako, "cmd+Q in the launcher")
        try await Keyboard.press(.comma, .maskCommand)
        try await look(hako, "cmd+, in the launcher")
        try await Keyboard.press(.m, .maskCommand)
        try await look(hako, "cmd+M in the settings")
        try Desktop.activateFinder()
        try await look(hako, "Finder in front")
        screen("\(name)-behind")
        try await window(hako, "\(name)-inactive")
        try await Keyboard.optionSpace()
        try await Keyboard.press(.comma, .maskCommand)
        try await look(hako, "cmd+, brings the settings forward")
        try await Keyboard.press(.w, .maskCommand)
        try await look(hako, "cmd+W in the settings")
        try await Keyboard.optionSpace()
        try await Keyboard.press(.comma, .maskCommand)
        try await look(hako, "opened again")
        try await Keyboard.press(.q, .maskCommand)
        try await look(hako, "cmd+Q in the settings")
    }
}
