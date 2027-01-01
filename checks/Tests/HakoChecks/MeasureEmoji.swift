import AppKit
import CoreText
import Foundation
import HakoDriver
import Testing
import WebKit

extension Checks {
    /// Thrown away: how long the emoji take to show beside the history, what they take of the
    /// memory, and how they look.
    @Suite struct MeasureEmoji {
        /// What is drawn of an emoji that is wider than its place.
        @MainActor @Test func wide() async throws {
            let font = CTFontCreateWithName("Apple Color Emoji" as CFString, 34, nil)
            let file = URL(filePath: #filePath).deletingLastPathComponent()
                .appending(path: "../../../src-tauri/emoji/emoji.json")
            let rows = try #require(
                JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [[String: Any]])
            for row in rows where row["group"] as? String != "symbols" {
                let text = row["text"] as? String ?? ""
                let line = CTLineCreateWithAttributedString(
                    NSAttributedString(
                        string: text,
                        attributes: [kCTFontAttributeName as NSAttributedString.Key: font]))
                let wide = CTLineGetTypographicBounds(line, nil, nil, nil)
                let ink = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
                if ink.maxX > wide + 1 || ink.minX < -1 || text == "😀" || text == "🫡" {
                    print("MEASURED \(text) advance \(wide) ink \(ink)")
                }
            }
            let html = """
                <body style="margin:0;font:34px 'Apple Color Emoji';line-height:1">
                <p style="margin:10px">🫡😀🫡</p>
                <p style="margin:10px">🫡</p>
                <p style="margin:10px;width:60px;text-align:center">🫡</p>
                <p style="margin:10px;display:flex;justify-content:center;width:60px">🫡</p>
                <p style="margin:10px;display:flex;justify-content:center;width:60px;font-family:-apple-system">🫡</p>
                <p style="margin:10px;width:60px;text-align:center"><span style="display:inline-block;padding:0 12px;margin:0 -12px">🫡</span></p>
                <p style="margin:10px;font-size:20px">🫡</p>
                <p style="margin:10px;font-size:40px">🫡 🫡</p>
                <p style="margin:10px;font-size:64px">🫡</p>
                </body>
                """
            let view = WKWebView(frame: CGRect(x: 0, y: 0, width: 300, height: 640))
            view.loadHTMLString(html, baseURL: nil)
            try await pause(.seconds(3))
            let image = try await view.takeSnapshot(configuration: nil)
            try image.tiffRepresentation?.write(to: URL(filePath: "/tmp/wide.png"))
            try printed("wide")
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
