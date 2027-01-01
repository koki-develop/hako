import AppKit
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Thrown away: how long the emoji take to show beside the history, what they take of the
    /// memory, and how they look.
    @Suite struct MeasureEmoji {
        /// What macOS does with the keys of the emoji while nobody has them.
        @Test func keysAlone() async throws {
            try await TextEdit.typeInEmptyDocument("1")
            for round in 1...3 {
                let before = Set(ScreenWindow.onScreen().map(\.id))
                try await pressEmoji()
                try await pause(.seconds(3))
                let new = ScreenWindow.onScreen().filter { !before.contains($0.id) }
                print(
                    "MEASURED alone \(round) viewer=\(Emoji.viewerShows()) new=\(new.map(\.owner))")
                try await pressEmoji()
                try await Keyboard.press(.escape)
                try await pause(.seconds(2))
            }
        }

        @Test func keysTaken() async throws {
            try await withHistory { hako in
                try await TextEdit.typeInEmptyDocument("1")
                for round in 1...5 {
                    let before = Set(ScreenWindow.onScreen().map(\.id))
                    try await pressEmoji()
                    try await Emoji.wait(hako, "Hako has the keys")
                    try await pause(.seconds(3))
                    let new = ScreenWindow.onScreen().filter { !before.contains($0.id) }
                    print(
                        "MEASURED hako \(round) viewer=\(Emoji.viewerShows()) new=\(new.map(\.owner))"
                    )
                    try await pressEmoji()
                    try await Launcher.waitHidden(hako, "hidden")
                }
            }
        }

        @Test func memory() async throws {
            try await withHistory { hako in
                for at in 1...20 { try await copy("text \(at) -copied") }
                try await TextEdit.typeInEmptyDocument("1")
                try await pause(.seconds(10))
                try await HakoDriver.Load.measure("start", hako, for: .seconds(5))
                for (name, key, flags) in [
                    ("history", CGKeyCode(9), CGEventFlags([.maskShift, .maskCommand])),
                    ("emoji", 49, [.maskControl, .maskCommand]),
                    ("emojiagain", 49, [.maskControl, .maskCommand]),
                    ("historyagain", 9, [.maskShift, .maskCommand]),
                ] {
                    for _ in 1...20 { _ = try await open(key, flags, hako) }
                    try await pause(.seconds(8))
                    try await HakoDriver.Load.measure(name, hako, for: .seconds(5))
                }
                try await pause(.seconds(60))
                try await HakoDriver.Load.measure("later", hako, for: .seconds(5))
            }
        }

        @Test func ways() async throws {
            for round in 1...4 {
                for way in ["none", "read", "all"] {
                    try way.write(toFile: "/tmp/hako-preload", atomically: true, encoding: .utf8)
                    try await withHistory { hako in
                        for at in 1...5 { try await copy("text \(at) -copied") }
                        try await TextEdit.typeInEmptyDocument("1")
                        try await pause(.seconds(6))
                        try await HakoDriver.Load.measure("\(way)", hako, for: .seconds(3))
                        let history = try await open(9, [.maskShift, .maskCommand], hako)
                        let first = try await open(49, [.maskControl, .maskCommand], hako)
                        let second = try await open(49, [.maskControl, .maskCommand], hako)
                        print(
                            "MEASURED \(round) \(way) history=\(history) first=\(first) second=\(second)"
                        )
                        for line in try (Record.text() ?? "").split(separator: "\n")
                        where line.contains("STEP") || line.contains(" emoji in ") {
                            print("MEASURED \(line.split(separator: "]").last ?? "")")
                        }
                    }
                }
            }
        }

        @Test func opening() async throws {
            try await withHistory { hako in
                for at in 1...20 { try await copy("text \(at) -copied") }
                try await TextEdit.typeInEmptyDocument("1")
                try await pressHistory()
                try await waitListed(hako) { $0.names.first == "text 20 -copied" }
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "hidden")
                try await pause(.seconds(5))
                try await HakoDriver.Load.measure("before", hako, for: .seconds(8))
                var first = 0.0
                var emoji: [Double] = []
                var history: [Double] = []
                for at in 0...20 {
                    let took = try await open(49, [.maskControl, .maskCommand], hako)
                    if at == 0 { first = took } else { emoji.append(took) }
                    history.append(try await open(9, [.maskShift, .maskCommand], hako))
                }
                print("MEASURED first emoji \(first) ms")
                print("MEASURED emoji \(emoji.sorted())")
                print("MEASURED history \(history.sorted())")
                try await pause(.seconds(8))
                try await HakoDriver.Load.measure("after", hako, for: .seconds(8))
                for line in try (Record.text() ?? "").split(separator: "\n")
                where line.contains(" emoji in ") { print("MEASURED \(line)") }
            }
        }

        @Test(arguments: [false, true]) func looks(dark: Bool) async throws {
            try await withHako(
                japanese + ["--login"], look: MacLook(dark ? .dark : .light, .white)
            ) { hako in
                try await Record.wait(
                    for: "hotkeys", in: hako, lines: "registered the global hotkeys")
                _ = try await open(49, [.maskControl, .maskCommand], hako, closes: false)
                try await shoot("open-\(dark)", hako)
                try await Keyboard.press(.down, times: 9)
                try await shoot("down-\(dark)", hako)
                for text in ["heart", "star", "command", "salut"] {
                    try await Keyboard.type(text)
                    try await shoot("\(text)-\(dark)", hako)
                    try await Keyboard.press(.a, .maskCommand)
                }
                try await Keyboard.press(.delete)
                try await Keyboard.press(.up, times: 1)
                try await Keyboard.press(.down, times: 260)
                try await shoot("end-\(dark)", hako)
                try await Keyboard.press(.escape)
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await SettingsWindow.show(.emoji, in: hako)
                try await pause(.seconds(1))
                if let window = ScreenWindow.onScreen().first(where: {
                    $0.pid == hako.pid && $0.layer == 0
                }) {
                    try shoot("settings-\(dark)", window)
                }
            }
        }
    }
}

private func shoot(_ name: String, _ hako: Hako) async throws {
    try await pause(.seconds(1))
    guard let window = Launcher.window(of: hako) else { throw CheckFailure("no launcher") }
    try shoot(name, window)
}

private func shoot(_ name: String, _ window: ScreenWindow) throws {
    let png = URL(filePath: "/tmp/\(name).png")
    try Screen.shoot(window: window.id, to: png)
    try printed(name)
}

private func printed(_ name: String) throws {
    let png = URL(filePath: "/tmp/\(name).png")
    let jpeg = URL(filePath: "/tmp/\(name).jpg")
    try run(
        "/usr/bin/sips",
        ["-s", "format", "jpeg", "-s", "formatOptions", "60", png.path, "--out", jpeg.path])
    let text = try Data(contentsOf: jpeg).base64EncodedString()
    var rest = Substring(text)
    print("PICTURE \(name) start")
    while !rest.isEmpty {
        print("PICTURE \(name) \(rest.prefix(3000))")
        rest = rest.dropFirst(3000)
    }
}

/// How many milliseconds from the key until the window shows.
private func open(
    _ key: CGKeyCode, _ flags: CGEventFlags, _ hako: Hako, closes: Bool = true
) async throws -> Double {
    try await pause(.milliseconds(700))
    let started = ContinuousClock.now
    for down in [true, false] {
        let event = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down)
        event?.flags = flags
        event?.post(tap: .cghidEventTap)
    }
    while Launcher.windows(of: hako).isEmpty {
        if ContinuousClock.now - started > .seconds(10) { throw CheckFailure("nothing showed") }
        usleep(500)
    }
    let took = (ContinuousClock.now - started) / .milliseconds(1)
    if closes {
        try await pause(.milliseconds(400))
        try await Keyboard.press(.escape)
        try await Launcher.waitHidden(hako, "Escape hides it")
    }
    return took
}
