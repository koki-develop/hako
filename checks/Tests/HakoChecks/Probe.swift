import AppKit
import Foundation
import HakoDriver
import Testing

// PROBE, not for merge.
private let long = "HakoKey とても長い名前のアプリで名前がランチャーの幅に収まらないものを確かめるためのとても長い名前の試し"

private func mark(_ what: String) { say("\(Date().timeIntervalSince1970) >>> \(what)") }

private func shoot(_ name: String, _ hako: Hako) async throws {
    try await pause(.milliseconds(700))
    say("row \(name): \(Accessibility.view(of: hako)?.selected ?? "?")")
    guard let window = Launcher.windows(of: hako).first else { return say("no window: \(name)") }
    let file = FileManager.default.temporaryDirectory.appending(path: "probe.png")
    try Screen.shoot(window: window.id, to: file)
    say("=== picture \(name) \(try Data(contentsOf: file).base64EncodedString())")
}

/// Shows the launcher with only this typed.
private func find(_ text: String, _ hako: Hako) async throws {
    if !Launcher.windows(of: hako).isEmpty {
        try await Keyboard.press(.escape)
        try await Launcher.waitHidden(hako, "hidden")
    }
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "shown")
    try await Keyboard.paste(text, into: hako)
    try await pause(.milliseconds(500))
}

private func choose(_ app: String, _ keys: Key, _ held: CGEventFlags, _ hako: Hako) async throws {
    try await find(app, hako)
    try await Keyboard.press(.k, .maskCommand)
    try await pause(.milliseconds(500))
    // Opening it, its hotkey, uninstalling it.
    try await Keyboard.press(.down)
    try await Keyboard.press(.enter)
    try await pause(.milliseconds(500))
    mark("the keys of \(app) are pressed")
    try await Keyboard.press(keys, held)
    try await pause(.milliseconds(1500))
}

extension Checks {
    @Suite struct Probe {
        private func apps(_ names: [String]) throws -> TestApps {
            let apps = try TestApps()
            for name in names { try apps.make(name) }
            return apps
        }

        @Test func pictures() async throws {
            defer { try? Permission.control.forget() }
            let made = { try apps(["HakoKey1", "HakoKey2", long]) }
            try await withTestApps(made) { _ in
                let looks = [
                    ("light", MacLook(.light, .white)), ("dark", MacLook(.dark, .black)),
                    (
                        "contrast-light",
                        MacLook(.light, .white, reduceTransparency: true, increaseContrast: true)
                    ),
                    (
                        "contrast-dark",
                        MacLook(.dark, .black, reduceTransparency: true, increaseContrast: true)
                    ),
                ]
                for (index, (name, look)) in looks.enumerated() {
                    try Permission.control.give()
                    try await withHako(
                        japanese + ["--login"], remembering: index > 0, look: look, start: .opened
                    ) { hako in
                        try await Record.wait(
                            for: "it listens", in: hako, lines: "registered the global hotkeys")
                        if index == 0 {
                            try await choose("HakoKey1", .n, .maskAlternate, hako)
                            try await choose(
                                String(long.prefix(12)), .f5,
                                [.maskControl, .maskAlternate, .maskShift, .maskCommand], hako)
                        }
                        try await find("hakokey", hako)
                        try await shoot("\(name)-app", hako)
                        try await find("clipboard", hako)
                        try await shoot("\(name)-history", hako)
                        if index > 1 { return }
                        try await find("半分", hako)
                        try await shoot("\(name)-window", hako)
                        try await find("とても長い", hako)
                        try await shoot("\(name)-long", hako)
                        try await find("ログイン項目", hako)
                        try await shoot("\(name)-setting", hako)
                        try await find("HakoKey1", hako)
                        try await Keyboard.press(.k, .maskCommand)
                        try await shoot("\(name)-actions", hako)
                        try await Keyboard.press(.escape)
                        try await Keyboard.press(.escape)
                        try Permission.control.forget()
                        try await Keyboard.optionSpace()
                        try await pause(.seconds(1))
                        try await find("clipboard", hako)
                        try await shoot("\(name)-lacks", hako)
                    }
                }
            }
        }

        @Test(arguments: [1, 2, 3]) func says(way: Int) async throws {
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            let made = { try apps(["HakoKey1", "HakoKey2"]) }
            try await withTestApps(made) { _ in
                try await withHako(japanese + ["--login", "--probe-way=\(way)"], start: .opened) {
                    hako in
                    try await Record.wait(
                        for: "it listens", in: hako, lines: "registered the global hotkeys")
                    try await choose("HakoKey1", .n, .maskAlternate, hako)
                    mark("way \(way): the row after ⌥N was chosen")
                    try await pause(.seconds(4))
                    for text in ["clipboard", "左半分", "最大化", "switch windows", "hakokey"] {
                        mark("way \(way): \(text) is typed")
                        try await find(text, hako)
                        say("row: \(Accessibility.view(of: hako)?.selected ?? "?")")
                        try await pause(.seconds(5))
                    }
                    mark("way \(way): down")
                    try await Keyboard.press(.down)
                    try await pause(.seconds(3))
                    mark("way \(way): up")
                    try await Keyboard.press(.up)
                    try await pause(.seconds(5))
                    mark("way \(way): end")
                }
            }
        }
    }
}
