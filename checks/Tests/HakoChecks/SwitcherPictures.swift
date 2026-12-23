import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Takes pictures of the switcher over the windows of real apps, to be looked at. It
    /// fails so that CI keeps them. Not for main.
    @Suite struct SwitcherPictures {
        @Test(arguments: [MacLook(.light, .white), MacLook(.dark, .black)], [3, 20])
        func shoot(_ look: MacLook, _ count: Int) async throws {
            for permission in Permission.allCases { try permission.give() }
            defer { for permission in Permission.allCases { try? permission.forget() } }
            try await withHako(japanese + ["--login"], look: look, start: .opened) { hako in
                try await Record.wait(
                    for: "Hako listens for its hotkeys", in: hako,
                    lines: "registered the global hotkeys")
                try await openWindows(count)
                let folder = FileManager.default.temporaryDirectory
                    .appending(path: "switcher-\(UUID().uuidString)")
                try FileManager.default.createDirectory(
                    at: folder, withIntermediateDirectories: true)
                let name = "\(look.mode.rawValue)-\(count)"
                var files: [URL] = []
                try await Keyboard.hold(.maskAlternate) {
                    try await Keyboard.press(.tab, .maskAlternate)
                    try await wait(for: "the list shows", in: hako) {
                        Switcher.window(of: hako) != nil
                    }
                    for (moment, seconds) in [("first", 0.0), ("then", 2.0)] {
                        try await pause(.seconds(seconds))
                        let file = folder.appending(path: "\(name)-\(moment).png")
                        try Screen.shootAll(to: file)
                        files.append(file)
                    }
                    say("the list has \(Switcher.titles(in: hako))")
                    say("alerts: \((try? Desktop.alerts()) ?? "?")")
                    try await Keyboard.press(.escape, .maskAlternate)
                }
                await attach(files)
                throw CheckFailure("the pictures are taken")
            }
        }
    }
}

private func openWindows(_ count: Int) async throws {
    let folder = FileManager.default.temporaryDirectory
        .appending(path: "papers-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let names = [
        "旅行の計画", "買い物メモ", "Release notes", "議事録", "読みたい本", "main.rs", "予算",
        "レシピ", "README", "日記", "引っ越し", "Ideas", "手紙", "練習メニュー",
    ]
    let sizes = [(900, 620), (560, 760), (1200, 700), (700, 480), (460, 640), (1000, 800)]
    let papers = count <= 3 ? 1 : count - 6
    for (at, name) in names.prefix(papers).enumerated() {
        let file = folder.appending(path: "\(name).txt")
        let line = "\(name)\n\n明日の朝までに読み返す。Check the numbers again before noon.\n"
        try String(repeating: line, count: 6 + at).write(
            to: file, atomically: true, encoding: .utf8)
        let (width, height) = sizes[at % sizes.count]
        let (left, top) = (60 + 30 * at, 50 + 14 * at)
        try osascript(
            """
            tell application "TextEdit"
                activate
                open POSIX file "\(file.path)"
                delay 0.5
                set bounds of front window to {\(left), \(top), \(left + width), \(top + height)}
            end tell
            """)
    }
    let folders = ["/Applications", "/Library", "/System", "/Users", "/usr/share"]
    for (at, path) in folders.prefix(count <= 3 ? 1 : 5).enumerated() {
        try osascript(
            """
            tell application "Finder"
                activate
                set shown to make new Finder window to (POSIX file "\(path)")
                set bounds of shown to {\(120 + 40 * at), \(80 + 30 * at), \
            \(900 + 40 * at), \(560 + 30 * at)}
            end tell
            """)
    }
    try run("/usr/bin/open", ["-a", "System Settings"])
    try await pause(.seconds(4), while: "the windows open")
}

private func osascript(_ script: String) throws {
    try run("/usr/bin/osascript", ["-e", script])
}
