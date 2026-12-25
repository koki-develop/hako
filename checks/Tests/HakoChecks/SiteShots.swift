// For taking pictures on a branch of its own. Never merged.
import AppKit
import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension MacLook.Mode: CustomTestStringConvertible {
    public var testDescription: String { rawValue }
}

extension Checks {
    /// Takes pictures of Hako for a web page. Never merged.
    @Suite struct SiteShots {
        @Test(arguments: [MacLook.Mode.light, .dark]) func desk(_ mode: MacLook.Mode) async throws {
            try speakJapanese()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let trip = try Trip()
            try Permission.control.give()
            try Permission.seeScreen.give()
            defer {
                try? Permission.control.forget()
                try? Permission.seeScreen.forget()
            }
            func name(_ what: String) -> String { "\(what)-\(mode.rawValue)" }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try osascript(
                    "tell application \"System Events\" to tell every desktop"
                        + " to set picture to \"\(trip.wallpaper.path)\"")

                try run("/usr/bin/open", ["-b", "com.apple.TextEdit", trip.note.path])
                try await pause(.seconds(5))
                try await TextEdit.place(CGRect(x: 800, y: 150, width: 560, height: 720))
                try await pause(.seconds(1))
                try await Keyboard.press(.down, .maskCommand)
                try await pause(.seconds(1))
                try shot(name("note"))

                for text in ["軽食、水 2リットル、雨具", "https://www.nps.gov/yose/"] {
                    try await copy(text)
                }
                try await copy { [trip.map as NSURL] }
                try await copy("Happy Isles Loop Road")
                try await copy("5.4マイル")
                try await copy { [NSPasteboardItem.of(.png, try Data(contentsOf: trip.png))] }
                try await copy("滝の手前で雨具を着る")

                func type(_ what: String, _ text: String) async throws {
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                    if !text.isEmpty { try await Keyboard.paste(text, into: hako) }
                    try await pause(.seconds(1))
                    try shot(name("launcher-\(what)"))
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape hides it")
                }
                try await pressHistory()
                try await Launcher.waitShown(hako, "the history shows")
                try await Keyboard.press(.down)
                try await pause(.seconds(2))
                try shot(name("history"))
                try await Keyboard.press(.enter)
                try await pause(.seconds(2))
                try shot(name("pasted"))
                for (what, text) in [
                    ("left", "ひだり"), ("calendar", "かれんだー"), ("clip", "くりっぷ"),
                    ("miles", "5.4マイルは何km"),
                ] {
                    try await type(what, text)
                }

                try run("/usr/bin/open", ["-a", "Preview", trip.photo.path])
                try await pause(.seconds(4))
                try await Keyboard.press(.right, [.maskControl, .maskAlternate])
                try await pause(.seconds(1))
                try run("/usr/bin/open", ["-b", "com.apple.TextEdit", trip.note.path])
                try await pause(.seconds(2))
                try await Keyboard.press(.left, [.maskControl, .maskAlternate])
                try await pause(.seconds(1))
                try shot(name("halves"))
                try run("/usr/bin/open", [trip.folder.path])
                try await pause(.seconds(3))
                do {
                    try osascript(
                        """
                        tell application "Finder"
                            set sidebar width of front window to 0
                            set bounds of front window to {260, 200, 860, 560}
                        end tell
                        """)
                } catch { say("the Finder stays: \(error)") }
                try await pause(.seconds(1))
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await pause(.seconds(2))
                    try shot(name("switcher"))
                    try await Keyboard.press(.escape, .maskAlternate)
                }
            }
            _ = try? run("/usr/bin/pkill", ["-x", "Preview"])
        }

        @Test(arguments: [MacLook.Mode.light, .dark]) func calendar(_ mode: MacLook.Mode)
            async throws
        {
            try speakJapanese()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                _ = try? run("/usr/bin/open", ["-a", "Calendar"])
                try await pause(.seconds(8))
                for (place, key) in [
                    ("", nil), ("left", Key.left), ("right", .right), ("up", .up), ("down", .down),
                    ("full", .enter),
                ] {
                    if let key { try await Keyboard.press(key, [.maskControl, .maskAlternate]) }
                    try await pause(.seconds(2))
                    try alone(
                        "calendar\(place)-\(mode.rawValue)", of: ["カレンダー", "Calendar"],
                        shadow: false)
                }
            }
            _ = try? run("/usr/bin/pkill", ["-x", "Calendar"])
        }

        /// Each window alone, at the places that Hako moves windows to.
        @Test(arguments: [MacLook.Mode.light, .dark]) func parts(_ mode: MacLook.Mode) async throws
        {
            try speakJapanese()
            let trip = try Trip()
            defer { try? FileManager.default.removeItem(at: trip.folder) }
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try osascript(
                    "tell application \"System Events\" to tell every desktop"
                        + " to set picture to \"\(trip.wallpaper.path)\"")
                try await pause(.seconds(3))
                try shot("wall-\(mode.rawValue)")

                func each(_ what: String, _ owners: [String]) async throws {
                    for (place, key) in [("half", Key.left), ("wide", .up), ("full", .enter)] {
                        try await Keyboard.press(key, [.maskControl, .maskAlternate])
                        try await pause(.seconds(2))
                        try alone("\(what)-\(place)-\(mode.rawValue)", of: owners, shadow: false)
                    }
                }
                let editor = ["テキストエディット", "TextEdit"]
                let free = CGRect(x: 200, y: 200, width: 560, height: 440)
                try run("/usr/bin/open", ["-b", "com.apple.TextEdit", trip.note.path])
                try await pause(.seconds(5))
                // The choice stays for the dark one.
                if mode == .light { try await Keyboard.press(.r, .maskCommand) }
                try await Keyboard.press(.down, .maskCommand)
                try await TextEdit.place(free)
                try await pause(.seconds(2))
                try alone("note-free-\(mode.rawValue)", of: editor, shadow: false)
                try await each("note", editor)
                try await copy { [NSPasteboardItem.of(.png, try Data(contentsOf: trip.png))] }
                try await Keyboard.press(.v, .maskCommand)
                try await TextEdit.place(free)
                try await pause(.seconds(2))
                try alone("photo-free-\(mode.rawValue)", of: editor, shadow: false)
                try await each("photo", editor)

                try run("/usr/bin/open", ["-a", "Preview", trip.photo.path])
                try await pause(.seconds(5))
                let preview = ["プレビュー", "Preview"]
                try alone("preview-free-\(mode.rawValue)", of: preview, shadow: false)
                try await each("preview", preview)
            }
            _ = try? run("/usr/bin/pkill", ["-x", "Preview"])
        }

        @Test(arguments: [MacLook.Mode.light, .dark]) func bots(_ mode: MacLook.Mode) async throws {
            try speakJapanese()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let server = try ModelServer(saying: "はい")
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(
                    [
                        """
                        12件を3つのフォルダに分けました。

                        | フォルダ | 件数 | 合計 |
                        | --- | --- | --- |
                        | 2026-10 | 4件 | 96,800円 |
                        | 2026-11 | 5件 | 121,300円 |
                        | 2026-12 | 3件 | 84,700円 |

                        ファイル名に日付がない2件は、中の発行日を見て12月に入れました。
                        """,
                        "先月より 36,600円少ないです。11月は年払いのサーバー代 39,600円が入っていました。",
                    ],
                    did: [
                        TalkedBefore.Did(
                            "Bash", ["command": "ls ~/Downloads/*.pdf"], told: "12",
                            kept: ["stdout": "12", "stderr": ""]),
                        TalkedBefore.Did(
                            "Bash", ["command": "mv 請求書_*.pdf 2026-12/"], told: "",
                            kept: ["stdout": "", "stderr": ""]),
                    ], server: server,
                    asked: ["ダウンロードにある請求書を、月ごとのフォルダに分けて", "今月は先月と比べてどう？"],
                    others: [
                        ("b1b2c3d4e5f6", "献立", 0, "木曜は鮭が余るので、混ぜごはんにしました。"),
                        ("c1b2c3d4e5f6", "レビュー", 5, "直したほうがいい所が2つあります。"),
                    ])
            }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), before: start
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.paste("ひだり", into: hako)
                try await pause(.seconds(1))
                try shot("plain-left-\(mode.rawValue)")
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.paste("5.4マイルは何km", into: hako)
                try await pause(.seconds(1))
                try shot("plain-miles-\(mode.rawValue)")
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.type("bots")
                try await pause(.seconds(1))
                try await Keyboard.press(.enter)
                try await pause(.seconds(40))
                try alone(
                    "bots-\(mode.rawValue)", of: ["Hako", "Hako Bots", "hako"], shadow: false)
            }
        }

        /// A Bot at work with a worker, from what it is asked to what it answers.
        @Test(arguments: [MacLook.Mode.light, .dark]) func work(_ mode: MacLook.Mode) async throws {
            try speakJapanese()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let ask = "請求書を月ごとに分けて、合計を出して"
            let task = "日付のない請求書を2件読んで、発行日を教えて"
            let found = "2件とも12月の発行でした。"
            let server = try ModelServer(
                saying: "日付のない2件は、ワーカーが中を読んでいます。",
                uses: [
                    .init(
                        when: ask, tool: "Bash",
                        input: #"{"command":"ls","description":"請求書を探す"}"#),
                    .init(
                        when: ask, tool: "mcp__hako__start_worker",
                        input: #"{"title":"日付のない2件を読む","folder":"/tmp","prompt":"\#(task)"}"#),
                ], after: 2.5,
                says: { body in
                    let isBot = body.contains(ask)
                    if isBot && body.contains(found) {
                        return (
                            """
                            12件を3つのフォルダに分けました。

                            | フォルダ | 件数 | 合計 |
                            | --- | --- | --- |
                            | 2026-10 | 4件 | 96,800円 |
                            | 2026-11 | 5件 | 121,300円 |
                            | 2026-12 | 3件 | 84,700円 |
                            """, 3
                        )
                    }
                    return !isBot && body.contains(task) ? (found, 9) : nil
                })
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(
                    [], did: [], server: server,
                    others: [
                        ("b1b2c3d4e5f6", "献立", 0, "木曜は鮭が余るので、混ぜごはんにしました。"),
                        ("c1b2c3d4e5f6", "レビュー", 5, "直したほうがいい所が2つあります。"),
                    ])
            }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), before: start
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type("bots")
                try await pause(.seconds(1))
                try await Keyboard.press(.enter)
                try await pause(.seconds(40))
                let bots = ["Hako", "Hako Bots", "hako"]
                try BotsWindow.place(CGRect(x: 100, y: 100, width: 780, height: 660), in: hako)
                try await pause(.seconds(1))
                // The arrow beside the name, which shows the workers.
                try await Pointer.click(at: CGPoint(x: 204, y: 184))
                try await Pointer.park()
                try await pause(.seconds(1))
                try alone("work-00-\(mode.rawValue)", of: bots, shadow: false)
                try await Keyboard.paste(ask, into: hako)
                try await pause(.seconds(1))
                try alone("work-01-\(mode.rawValue)", of: bots, shadow: false)
                try await Keyboard.press(.enter)
                for number in 2..<26 {
                    try await pause(.milliseconds(1100))
                    try alone(
                        "work-\(String(format: "%02d", number))-\(mode.rawValue)", of: bots,
                        shadow: false)
                }
            }
        }

        /// One moment of each thing Hako does, for a page that does not move. On plain colors.
        @Test(arguments: [MacLook.Mode.light, .dark]) func still(_ mode: MacLook.Mode) async throws
        {
            try speakJapanese()
            try hideDock()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let trip = try Trip()
            defer { try? FileManager.default.removeItem(at: trip.folder) }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                for text in ["軽食、水 2リットル、雨具", "https://www.nps.gov/yose/"] {
                    try await copy(text)
                }
                try await copy { [trip.map as NSURL] }
                try await copy("Happy Isles Loop Road")
                try await copy("5.4マイル")
                try await copy { [NSPasteboardItem.of(.png, try Data(contentsOf: trip.png))] }
                try await copy("滝の手前で雨具を着る")
                let part = CGRect(x: 245, y: 150, width: 950, height: 620)
                let page = mode == .light ? 0xFFFFFF : 0x1C1C1E
                for (what, color) in [
                    ("page", page), ("red", 0xFF4B2B), ("blue", 0x9CCBF5), ("green", 0x1F5A45),
                    ("yellow", 0xF6C445),
                ] {
                    try ground(color)
                    try await pause(.seconds(3))
                    try await Pointer.park()
                    if ["page", "red", "yellow"].contains(what) {
                        let typed =
                            what == "page"
                            ? ["", "か", "め", "ぷ", "cal", "す", "ふ", "せってい", "ひだり"]
                            : ["", "か", "cal", "ぷ"]
                        for (number, text) in typed.enumerated() {
                            try await Keyboard.optionSpace()
                            try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                            if !text.isEmpty { try await Keyboard.paste(text, into: hako) }
                            try await pause(.milliseconds(1200))
                            try shot("s-\(what)-\(number)-\(mode.rawValue)", part, as: "png")
                            try await Keyboard.press(.escape)
                            try await Launcher.waitHidden(hako, "Escape hides it")
                        }
                    }
                    if ["page", "green", "blue"].contains(what) {
                        try await pressHistory()
                        try await Launcher.waitShown(hako, "the history shows")
                        try await Keyboard.press(.down)
                        try await pause(.seconds(2))
                        try shot("s-\(what)-history-\(mode.rawValue)", part, as: "png")
                        try await Keyboard.press(.escape)
                        try await pause(.milliseconds(500))
                        try await Keyboard.press(.escape)
                        try await pause(.milliseconds(500))
                    }
                }
                try await halves("s-halves", trip, mode, hako)
            }
            _ = try? run("/usr/bin/pkill", ["-x", "Preview"])
            _ = try? run("/usr/bin/pkill", ["-x", "Calendar"])
        }

        /// The history with a photo picked, before anything typed gets into it, and the halves on
        /// two more grounds.
        @Test(arguments: [MacLook.Mode.light, .dark]) func past(_ mode: MacLook.Mode) async throws {
            try speakJapanese()
            try hideDock()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let trip = try Trip()
            defer { try? FileManager.default.removeItem(at: trip.folder) }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                for text in ["軽食、水 2リットル、雨具", "https://www.nps.gov/yose/"] {
                    try await copy(text)
                }
                try await copy { [trip.map as NSURL] }
                try await copy("Happy Isles Loop Road")
                try await copy("5.4マイル")
                try await copy { [NSPasteboardItem.of(.png, try Data(contentsOf: trip.png))] }
                try await copy("滝の手前で雨具を着る")
                let part = CGRect(x: 245, y: 150, width: 950, height: 620)
                for (what, color) in [
                    ("green", 0x1F5A45), ("blue", 0x9CCBF5),
                    ("page", mode == .light ? 0xFFFFFF : 0x1C1C1E),
                ] {
                    try ground(color)
                    try await pause(.seconds(3))
                    try await Pointer.park()
                    try await pressHistory()
                    try await Launcher.waitShown(hako, "the history shows")
                    try await Keyboard.press(.down)
                    try await pause(.seconds(2))
                    try shot("p-\(what)-history-\(mode.rawValue)", part, as: "png")
                    try await Keyboard.press(.escape)
                    try await pause(.milliseconds(500))
                    try await Keyboard.press(.escape)
                    try await pause(.milliseconds(500))
                }
                try ground(0xFF4B2B)
                try await pause(.seconds(3))
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.paste("め", into: hako)
                try await pause(.milliseconds(1200))
                try shot("p-red-me-\(mode.rawValue)", part, as: "png")
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides it")
                try ground(mode == .light ? 0xFFFFFF : 0x1C1C1E)
                try await pause(.seconds(3))
                try await halves("p-halves", trip, mode, hako)
                try ground(0x9CCBF5)
                try await pause(.seconds(3))
                try shot("p-halves-blue-\(mode.rawValue)", as: "png")
            }
            _ = try? run("/usr/bin/pkill", ["-x", "Preview"])
            _ = try? run("/usr/bin/pkill", ["-x", "Calendar"])
        }

        /// The clipboard history with things that anyone takes for samples, on the ground of
        /// its band.
        @Test(arguments: [MacLook.Mode.light, .dark]) func samples(_ mode: MacLook.Mode)
            async throws
        {
            try speakJapanese()
            try hideDock()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let trip = try Trip()
            defer { try? FileManager.default.removeItem(at: trip.folder) }
            let sample = trip.folder.appending(path: "sample.pdf")
            try FileManager.default.copyItem(at: trip.map, to: sample)
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try await copy("#3B82F6")
                try await copy("user@example.com")
                try await copy { [sample as NSURL] }
                try await copy("Lorem ipsum dolor sit amet")
                try await copy { [NSPasteboardItem.of(.png, try Data(contentsOf: trip.png))] }
                try await copy("Hello, world!")
                try ground(mode == .light ? 0xDDE4E8 : 0x262C31)
                try await pause(.seconds(3))
                try await Pointer.park()
                try await pressHistory()
                try await Launcher.waitShown(hako, "the history shows")
                try await Keyboard.press(.down)
                try await pause(.seconds(2))
                try shot(
                    "samples-\(mode.rawValue)",
                    CGRect(x: 245, y: 150, width: 950, height: 620), as: "png")
                try await Keyboard.press(.escape)
            }
        }

        /// The halves on a small screen, whose words can be read on a phone.
        @Test(arguments: [MacLook.Mode.light, .dark]) func small(_ mode: MacLook.Mode) async throws
        {
            try speakJapanese()
            try hideDock()
            let display = try await SharpDisplay.start(width: 800, height: 620)
            defer { display.terminate() }
            let trip = try Trip()
            defer { try? FileManager.default.removeItem(at: trip.folder) }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try ground(mode == .light ? 0xFFFFFF : 0x1C1C1E)
                try await halves("t-halves", trip, mode, hako)
            }
            _ = try? run("/usr/bin/pkill", ["-x", "Preview"])
            _ = try? run("/usr/bin/pkill", ["-x", "Calendar"])
        }

        /// The history on each ground that the page may get.
        @Test(arguments: [MacLook.Mode.light, .dark]) func grounds(_ mode: MacLook.Mode)
            async throws
        {
            try speakJapanese()
            try hideDock()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let trip = try Trip()
            defer { try? FileManager.default.removeItem(at: trip.folder) }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                for text in ["軽食、水 2リットル、雨具", "https://www.nps.gov/yose/"] {
                    try await copy(text)
                }
                try await copy { [trip.map as NSURL] }
                try await copy("Happy Isles Loop Road")
                try await copy("5.4マイル")
                try await copy { [NSPasteboardItem.of(.png, try Data(contentsOf: trip.png))] }
                try await copy("滝の手前で雨具を着る")
                let part = CGRect(x: 245, y: 150, width: 950, height: 620)
                let light = [
                    0x3E5A50, 0xDDE4E8, 0x41566B, 0xE9ECEE, 0xC9D8CF, 0xB9C7D3, 0x5B6B62, 0xD5DBD3,
                ]
                let dark = [
                    0x22332C, 0x262C31, 0x243140, 0x2A2D30, 0x2B3A33, 0x2C3843, 0x303A35, 0x2F332E,
                ]
                for color in mode == .light ? light : dark {
                    try ground(color)
                    try await pause(.seconds(2))
                    try await Pointer.park()
                    try await pressHistory()
                    try await Launcher.waitShown(hako, "the history shows")
                    try await Keyboard.press(.down)
                    try await pause(.milliseconds(1500))
                    try shot("g-\(String(color, radix: 16))-\(mode.rawValue)", part, as: "png")
                    try await Keyboard.press(.escape)
                    try await pause(.milliseconds(500))
                    try await Keyboard.press(.escape)
                    try await pause(.milliseconds(500))
                }
            }
        }

        /// The halves on a small screen, with the photo as wide as its window.
        @Test(arguments: [MacLook.Mode.light, .dark]) func filled(_ mode: MacLook.Mode) async throws
        {
            try speakJapanese()
            try hideDock()
            let display = try await SharpDisplay.start(width: 800, height: 620)
            defer { display.terminate() }
            let trip = try Trip()
            defer { try? FileManager.default.removeItem(at: trip.folder) }
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), start: .opened
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try ground(mode == .light ? 0xFFFFFF : 0x1C1C1E)
                try run("/usr/bin/open", ["-b", "com.apple.TextEdit", trip.note.path])
                try await pause(.seconds(3))
                try await Keyboard.press(.left, [.maskControl, .maskAlternate])
                try await Keyboard.press(.down, .maskCommand)
                try run("/usr/bin/open", ["-a", "Preview", trip.photo.path])
                try await pause(.seconds(4))
                // Without its toolbar Preview goes as narrow as half of this screen.
                try osascript(
                    "tell application \"System Events\" to keystroke \"t\""
                        + " using {command down, option down}")
                try await pause(.seconds(1))
                try await Keyboard.press(.right, [.maskControl, .maskAlternate])
                try await pause(.seconds(1))
                try await Pointer.park()
                for number in 1...4 {
                    try run("/usr/bin/open", ["-b", "com.apple.TextEdit"])
                    try await pause(.seconds(1))
                    try shot("f-halves-\(number)-\(mode.rawValue)", as: "png")
                    try run("/usr/bin/open", ["-a", "Preview"])
                    try await pause(.seconds(1))
                    try osascript(
                        "tell application \"System Events\" to keystroke \"+\" using command down")
                    try await pause(.seconds(1))
                }
            }
            _ = try? run("/usr/bin/pkill", ["-x", "Preview"])
        }

        /// A Bot that did what it was asked, with what came out.
        @Test(arguments: [MacLook.Mode.light, .dark]) func done(_ mode: MacLook.Mode) async throws {
            try speakJapanese()
            let display = try await SharpDisplay.start()
            defer { display.terminate() }
            let server = try ModelServer(saying: "はい")
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(
                    [
                        """
                        12個のファイルを3つのフォルダに分けました。

                        | フォルダ | 件数 |
                        | --- | --- |
                        | 画像 | 6件 |
                        | 書類 | 4件 |
                        | その他 | 2件 |
                        """
                    ],
                    did: [
                        TalkedBefore.Did(
                            "Bash", ["command": "ls ~/Desktop"], told: "12",
                            kept: ["stdout": "12", "stderr": ""]),
                        TalkedBefore.Did(
                            "Bash", ["command": "mv ~/Desktop/*.png ~/Desktop/画像/"], told: "",
                            kept: ["stdout": "", "stderr": ""]),
                    ], server: server,
                    asked: ["デスクトップを片付けて"],
                    others: [
                        ("b1b2c3d4e5f6", "翻訳", 0, "sample.txt を翻訳しました。"),
                        ("c1b2c3d4e5f6", "レビュー", 5, "問題はありませんでした。"),
                    ])
            }
            try await withHako(
                japanese + ["--login"], look: MacLook(mode, .white), before: start
            ) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.type("bots")
                try await pause(.seconds(1))
                try await Keyboard.press(.enter)
                try await pause(.seconds(40))
                for (what, size) in [
                    ("wide", CGSize(width: 960, height: 600)),
                    ("low", CGSize(width: 760, height: 520)),
                ] {
                    try BotsWindow.place(
                        CGRect(origin: CGPoint(x: 100, y: 100), size: size), in: hako)
                    try await Pointer.park()
                    try await pause(.seconds(2))
                    try alone(
                        "done-\(what)-\(mode.rawValue)", of: ["Hako", "Hako Bots", "hako"],
                        shadow: false)
                }
            }
        }

        @Test func icons() async throws {
            try await withTidyDesktop {
                for app in [
                    "Calendar", "Notes", "Reminders", "Preview", "TextEdit", "Maps", "Music",
                    "Photos", "Mail", "System Settings", "Calculator", "Weather",
                ] {
                    try icon("/System/Applications/\(app).app", app)
                }
                try icon("/Applications/Safari.app", "Safari")
                try icon(try HakoApp.bundle().bundlePath, "Hako")
            }
        }
    }
}

/// The note in the left half, and something else in the right one.
private func halves(_ name: String, _ trip: Trip, _ mode: MacLook.Mode, _ hako: Hako) async throws {
    func left() async throws {
        try run("/usr/bin/open", ["-b", "com.apple.TextEdit", trip.note.path])
        try await pause(.seconds(3))
        try await Keyboard.press(.left, [.maskControl, .maskAlternate])
        try await pause(.seconds(1))
        try await Keyboard.press(.down, .maskCommand)
    }
    for (what, open) in [
        ("photo", ["-a", "Preview", trip.photo.path]), ("calendar", ["-a", "Calendar"]),
        ("finder", [trip.folder.path]),
    ] {
        try run("/usr/bin/open", open)
        try await pause(.seconds(what == "calendar" ? 9 : 4))
        try await Keyboard.press(.right, [.maskControl, .maskAlternate])
        try await pause(.seconds(1))
        try await left()
        try await Pointer.park()
        try await pause(.seconds(1))
        try shot("\(name)-\(what)-\(mode.rawValue)", as: "png")
        if what == "photo" {
            try await Keyboard.optionSpace()
            try await Launcher.waitShown(hako, "Option+Space shows the launcher")
            try await Keyboard.paste("ひだり", into: hako)
            try await pause(.seconds(1))
            try shot("\(name)-launcher-\(mode.rawValue)", as: "png")
            try await Keyboard.press(.escape)
            try await Launcher.waitHidden(hako, "Escape hides it")
        }
    }
}

/// Fills the desktop with one color.
private func ground(_ color: Int) throws {
    let file = FileManager.default.temporaryDirectory.appending(path: "ground-\(color).png")
    guard
        let context = CGContext(
            data: nil, width: 64, height: 64, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
    else { throw CheckFailure("no picture of a color") }
    context.setFillColor(
        CGColor(
            srgbRed: CGFloat(color >> 16) / 255, green: CGFloat(color >> 8 & 255) / 255,
            blue: CGFloat(color & 255) / 255, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: 64, height: 64))
    guard let image = context.makeImage() else { throw CheckFailure("no picture of a color") }
    try NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?
        .write(to: file)
    try osascript(
        "tell application \"System Events\" to tell every desktop"
            + " to set picture to \"\(file.path)\"")
}

/// Keeps the Dock out of a picture for good.
private func hideDock() throws {
    for setting in [["autohide", "-bool", "true"], ["autohide-delay", "-float", "1000"]] {
        try run("/usr/bin/defaults", ["write", "com.apple.dock"] + setting)
    }
    _ = try? run("/usr/bin/killall", ["Dock"])
    Thread.sleep(forTimeInterval: 3)
}

private func icon(_ path: String, _ name: String) throws {
    let icon = NSWorkspace.shared.icon(forFile: path)
    let side = 128
    guard
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: 0, bitsPerPixel: 0)
    else { throw CheckFailure("no bitmap") }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    icon.draw(in: NSRect(x: 0, y: 0, width: side, height: side))
    NSGraphicsContext.restoreGraphicsState()
    let png = bitmap.representation(using: .png, properties: [:]) ?? Data()
    try log("icon-\(name.replacing(" ", with: ""))", png)
}

/// Has the apps that start after this speak Japanese, with the Dock out of the way.
private func speakJapanese() throws {
    for setting in [
        ["-g", "AppleLanguages", "-array", "ja", "en"], ["-g", "AppleLocale", "ja_JP"],
        ["-g", "AppleShowScrollBars", "WhenScrolling"],
        ["com.apple.TextEdit", "ShowRuler", "-bool", "false"],
        ["com.apple.finder", "CreateDesktop", "-bool", "false"],
        ["com.apple.finder", "ShowPathbar", "-bool", "false"],
        ["com.apple.finder", "ShowSidebar", "-bool", "false"],
    ] {
        try run("/usr/bin/defaults", ["write"] + setting)
    }
    _ = try? run("/usr/bin/sudo", ["/usr/sbin/systemsetup", "-settimezone", "Asia/Tokyo"])
    for app in ["Dock", "Finder", "ControlCenter", "SystemUIServer"] {
        _ = try? run("/usr/bin/killall", [app])
    }
    Thread.sleep(forTimeInterval: 3)
    try osascript(
        "tell application \"System Events\" to set autohide of dock preferences to true")
}

/// What someone has of a trip they get ready for.
private struct Trip {
    let folder = FileManager.default.temporaryDirectory.appending(path: "ヨセミテ")
    let wallpaper: URL
    var photo: URL { folder.appending(path: "マーセド川.jpg") }
    var png: URL { FileManager.default.temporaryDirectory.appending(path: "river.png") }
    var map: URL { folder.appending(path: "バレーの地図.pdf") }
    var note: URL { folder.appending(path: "ヨセミテ 2日目.rtfd") }

    init() throws {
        let files = FileManager.default
        try? files.removeItem(at: folder)
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        wallpaper = try SiteFiles.photo("005", width: 2880)
        let river = try SiteFiles.photo("012", width: 1280)
        try files.copyItem(at: river, to: photo)
        for (number, name) in [("016", "草原"), ("013", "橋の上"), ("018", "エルキャピタン")] {
            try files.copyItem(
                at: try SiteFiles.photo(number, width: 1280),
                to: folder.appending(path: "\(name).jpg"))
        }
        try run(
            "/usr/bin/sips",
            [
                "-c", "960", "1280", "--cropOffset", "180", "0", "-s", "format", "png",
                "-s", "dpiWidth", "368", "-s", "dpiHeight", "368",
                river.path, "--out", png.path,
            ])
        try run("/usr/bin/sips", ["-s", "format", "pdf", river.path, "--out", map.path])
        let html = """
            <meta charset="utf-8"><style>body { font: 17px "Hiragino Sans" }
            p { margin: 0 0 7px 22px } b { font-size: 24px }</style>
            <p><b>ヨセミテ 2日目</b></p>
            <p>7:00 ハッピーアイルズから歩く</p>
            <p>往復 5.4マイル、登り 2,000フィート</p>
            <p>雨具、水 2リットル、軽食</p><p><br></p>
            """
        let source = files.temporaryDirectory.appending(path: "note.html")
        try Data(html.utf8).write(to: source)
        let plain = files.temporaryDirectory.appending(path: "note.rtf")
        try run("/usr/bin/textutil", ["-convert", "rtf", source.path, "-output", plain.path])
        let rtf = String(decoding: try Data(contentsOf: plain), as: UTF8.self)
            .replacing("\\pardeftab720", with: "\\pardeftab720\\li360\\ri360")
        try Data(rtf.utf8).write(to: plain)
        try run(
            "/usr/bin/textutil", ["-convert", "rtfd", plain.path, "-output", note.path])
    }
}

/// A display of 1440 by 900 points with two pixels to each, in the place of that of the
/// runner, for as long as its process runs.
enum SharpDisplay {
    static func start(width: Int = 1440, height: Int = 1010) async throws -> Process {
        let folder = FileManager.default.temporaryDirectory
        let source = folder.appending(path: "display.m")
        let sized = code.replacing("1440", with: "\(width)").replacing("1010", with: "\(height)")
            .replacing("2880", with: "\(width * 2)").replacing("2020", with: "\(height * 2)")
        try Data(sized.utf8).write(to: source)
        let tool = folder.appending(path: "display")
        try run(
            "/usr/bin/clang",
            [
                "-fobjc-arc", "-framework", "Foundation", "-framework", "CoreGraphics",
                source.path, "-o", tool.path,
            ])
        let process = Process()
        process.executableURL = tool
        try process.run()
        try await pause(.seconds(6), while: "the display comes")
        return process
    }

    private static let code = """
        #import <Foundation/Foundation.h>
        #import <CoreGraphics/CoreGraphics.h>
        @interface CGVirtualDisplayMode : NSObject
        - (instancetype)initWithWidth:(unsigned)w height:(unsigned)h refreshRate:(double)r;
        @end
        @interface CGVirtualDisplaySettings : NSObject
        @property(retain) NSArray *modes;
        @property unsigned hiDPI;
        @end
        @interface CGVirtualDisplayDescriptor : NSObject
        @property(retain) dispatch_queue_t queue;
        @property(retain) NSString *name;
        @property unsigned maxPixelsWide, maxPixelsHigh, serialNum, productID, vendorID;
        @property CGSize sizeInMillimeters;
        @end
        @interface CGVirtualDisplay : NSObject
        - (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)d;
        - (BOOL)applySettings:(CGVirtualDisplaySettings *)s;
        @property(readonly) unsigned displayID;
        @end
        int main(void) {
            @autoreleasepool {
                CGDirectDisplayID old = CGMainDisplayID();
                Class D = NSClassFromString(@"CGVirtualDisplayDescriptor");
                CGVirtualDisplayDescriptor *d = [D new];
                d.queue = dispatch_get_main_queue();
                d.name = @"Sharp";
                d.maxPixelsWide = 2880;
                d.maxPixelsHigh = 2020;
                d.sizeInMillimeters = CGSizeMake(330, 231);
                d.serialNum = 1;
                d.productID = 0x1234;
                d.vendorID = 0x3456;
                CGVirtualDisplay *v =
                    [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
                CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
                s.hiDPI = 1;
                Class M = NSClassFromString(@"CGVirtualDisplayMode");
                s.modes = @[ [[M alloc] initWithWidth:1440 height:1010 refreshRate:60] ];
                BOOL ok = [v applySettings:s];
                CGDirectDisplayID now = v.displayID;
                printf("applied %d, display %u, before %u\\n", ok, now, old);
                sleep(1);
                NSArray *modes = CFBridgingRelease(CGDisplayCopyAllDisplayModes(now,
                    (__bridge CFDictionaryRef)@{(__bridge id)
                        kCGDisplayShowDuplicateLowResolutionModes: @YES}));
                CGDisplayConfigRef c;
                CGBeginDisplayConfiguration(&c);
                for (id one in modes) {
                    CGDisplayModeRef m = (__bridge CGDisplayModeRef)one;
                    printf("has %zu %zu %zu\\n", CGDisplayModeGetWidth(m),
                           CGDisplayModeGetHeight(m), CGDisplayModeGetPixelWidth(m));
                    if (CGDisplayModeGetWidth(m) == 1440 && CGDisplayModeGetPixelWidth(m) == 2880)
                        CGConfigureDisplayWithDisplayMode(c, now, m, NULL);
                }
                CGConfigureDisplayOrigin(c, now, 0, 0);
                CGConfigureDisplayOrigin(c, old, 1440, 0);
                printf("configured %d\\n", CGCompleteDisplayConfiguration(c, kCGConfigureForSession));
                fflush(stdout);
                dispatch_main();
            }
        }
        """
}

/// Prints a picture of the screen to the log, or of a part of it in points.
func shot(_ name: String, _ part: CGRect? = nil, as type: String = "jpg") throws {
    let file = FileManager.default.temporaryDirectory.appending(path: "\(name).\(type)")
    let place = part.map {
        ["-R\(Int($0.minX)),\(Int($0.minY)),\(Int($0.width)),\(Int($0.height))"]
    }
    try run("/usr/sbin/screencapture", ["-x", "-t", type] + (place ?? []) + [file.path])
    try log(name, try Data(contentsOf: file))
}

enum SiteFiles {
    /// A photo of Yosemite that its photographer gave to the public domain (CC0).
    static func photo(_ number: String, width: Int) throws -> URL {
        let file = FileManager.default.temporaryDirectory.appending(
            path: "photo-\(number)-\(width).jpg")
        let name = "Yosemite_National_Park_-_HCP_-_October_07,_2022_-_\(number).jpg"
        if FileManager.default.fileExists(atPath: file.path) { return file }
        try run(
            "/usr/bin/curl",
            [
                "-sSfL", "--retry", "3", "-A", "web-page-pictures/1.0", "-o", file.path,
                "https://commons.wikimedia.org/wiki/Special:FilePath/\(name)?width=\(width)",
            ])
        return file
    }
}

/// Prints a picture of the largest window of an app, on nothing, with its shadow.
func alone(_ name: String, of owners: [String], shadow: Bool = true) throws {
    let windows = ScreenWindow.onScreen().filter { owners.contains($0.owner) && $0.layer == 0 }
    guard let window = windows.max(by: { $0.frame.width < $1.frame.width }) else {
        throw CheckFailure("no window of \(owners): \(ScreenWindow.onScreen().map(\.owner))")
    }
    let file = FileManager.default.temporaryDirectory.appending(path: "\(name).png")
    try run(
        "/usr/sbin/screencapture",
        ["-x"] + (shadow ? [] : ["-o"]) + ["-l", "\(window.id)", file.path])
    say("WINDOW \(name) \(window.frame)")
    try log(name, try Data(contentsOf: file))
}

/// Prints a file to the log, in lines short enough for it.
func log(_ name: String, _ data: Data) throws {
    let text = data.base64EncodedString()
    var at = text.startIndex
    var number = 0
    while at < text.endIndex {
        let end = text.index(at, offsetBy: 30_000, limitedBy: text.endIndex) ?? text.endIndex
        say("SHOT \(name) \(number) \(text[at..<end])")
        at = end
        number += 1
    }
}
