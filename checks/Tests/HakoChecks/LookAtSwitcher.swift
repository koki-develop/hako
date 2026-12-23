import ApplicationServices
import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Looks at the switcher from outside, over the windows of real apps. It fails so that
    /// it is read. Not for main.
    @Suite struct LookAtSwitcher {
        @Test func tree() async throws {
            try await withSwitcher { hako in
                let app = try WindowsApp([.red, .green, .blue])
                defer { app.quit() }
                for colour in WindowsApp.Colour.allCases { try await app.activate(colour) }
                try await look(hako, "tree")
                try await app.dock(.red)
                try await app.activate(.green)
                try await app.fillScreen(.green)
                try await look(hako, "full")
                try await pause(.seconds(3))
                try await look(hako, "full-again")
            }
        }

        @Test(arguments: [MacLook(.light, .black)])
        func shoot(_ look: MacLook) async throws {
            try await withSwitcher(look) { hako in
                for count in [3] {
                    try await openWindows(count)
                    try await HakoChecks.look(hako, "\(look.mode.rawValue)-\(count)")
                }
            }
        }
    }
}

private func withSwitcher(
    _ look: MacLook? = nil, _ body: (Hako) async throws -> Void
) async throws {
    // Has replayd read what it keeps before.
    try Screen.shootAll(to: FileManager.default.temporaryDirectory.appending(path: "first.png"))
    replayd("before the permission")
    for permission in Permission.allCases { try permission.give() }
    replayd("after the permission")
    defer { for permission in Permission.allCases { try? permission.forget() } }
    try await withHako(japanese + ["--login"], look: look, start: .opened) { hako in
        try await Record.wait(
            for: "Hako listens for its hotkeys", in: hako, lines: "registered the global hotkeys")
        try await pause(.seconds(5))
        let start = Date()
        try await body(hako)
        replayd("after the list")
        let seconds = Int(-start.timeIntervalSinceNow) + 20
        let told = try run(
            "/usr/bin/log",
            [
                "show", "--last", "\(seconds)s", "--info", "--debug", "--style", "compact",
                "--predicate", "process == \"replayd\"",
            ])
        let lines = told.split(separator: "\n").filter {
            $0.contains("Alert") || $0.contains("Approval") || $0.contains("alert")
        }
        for line in lines.prefix(60) { say("replayd: \(line.prefix(400))") }
        throw CheckFailure("looked at")
    }
}

private func replayd(_ when: String) {
    let folder = FileManager.default.homeDirectoryForCurrentUser.appending(
        path: "Library/Group Containers/group.com.apple.replayd")
    let list = (try? run("/bin/ls", ["-laR", folder.path])) ?? "no folder"
    let kept =
        (try? run(
            "/usr/bin/plutil",
            ["-p", folder.appending(path: "ScreenCaptureApprovals.plist").path])) ?? "no file"
    let runs = (try? run("/usr/bin/pgrep", ["-l", "replayd"])) ?? "not running"
    say("approvals \(when): \(runs)\n\(list)\n\(kept)")
}

/// Holds the list open, and says what there is of it.
private func look(_ hako: Hako, _ name: String) async throws {
    try await Keyboard.hold(.maskAlternate) {
        try await Keyboard.press(.tab, .maskAlternate)
        var last = ""
        for step in 0..<40 {
            let windows = ScreenWindow.all().filter { $0.pid == hako.pid && $0.layer >= 3 }
            let shown = Set(ScreenWindow.onScreen().map(\.id))
            let now = windows.map {
                "\($0.id) \($0.title) layer \($0.layer) alpha \($0.alpha) \($0.frame)"
                    + " on screen \(shown.contains($0.id))"
            }.joined(separator: " | ")
            if now != last { say("\(name) at \(step * 50) ms: \(now)") }
            last = now
            try await pause(.milliseconds(50))
        }
        try show("\(name)")
        let app = AXUIElementCreateApplication(hako.pid)
        for (at, window) in children(app).enumerated() { describe(window, "\(name) \(at)", 0) }
        try await Keyboard.press(.escape, .maskAlternate)
    }
    try await pause(.seconds(1))
}

private func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: CFTypeRef?
    AXUIElementCopyAttributeValue(element, name as CFString, &value)
    return value
}

private func children(_ element: AXUIElement) -> [AXUIElement] {
    attribute(element, "AXChildren") as? [AXUIElement] ?? []
}

private func describe(_ element: AXUIElement, _ name: String, _ depth: Int) {
    let keys = [
        "AXRole", "AXSubrole", "AXIdentifier", "AXTitle", "AXDescription", "AXValue", "AXSelected",
    ]
    let words = keys.compactMap { key in attribute(element, key).map { "\(key)=\($0)" } }
    say("tree \(name) \(String(repeating: "  ", count: depth))\(words.joined(separator: " "))")
    guard depth < 12 else { return }
    for child in children(element).prefix(25) { describe(child, name, depth + 1) }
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

private func openWindows(_ count: Int) async throws {
    let folder = FileManager.default.temporaryDirectory
        .appending(path: "papers-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let names = [
        "旅行の計画", "買い物メモ", "Release notes", "議事録", "読みたい本", "main.rs", "予算",
        "レシピ", "README", "日記", "引っ越し", "Ideas", "手紙", "練習メニュー",
    ]
    let papers = count <= 3 ? 1 : count - 6
    for (at, name) in names.prefix(papers).enumerated() {
        let file = folder.appending(path: "\(name).txt")
        let line = "\(name)\n\n明日の朝までに読み返す。Check the numbers again before noon.\n"
        try String(repeating: line, count: 6 + at).write(
            to: file, atomically: true, encoding: .utf8)
        try run("/usr/bin/open", ["-a", "TextEdit", file.path])
        try await pause(.milliseconds(700))
    }
    let folders = ["/Applications", "/Library", "/System", "/Users", "/usr/share"]
    for path in folders.prefix(count <= 3 ? 1 : 5) {
        try run("/usr/bin/open", [path])
        try await pause(.milliseconds(700))
    }
    try run("/usr/bin/open", ["-a", "System Settings"])
    try await pause(.seconds(4), while: "the windows open")
    for name in ["TextEdit", "Finder"] { try size(name) }
    try await pause(.seconds(1))
}

/// Gives the windows of the app sizes that differ.
private func size(_ name: String) throws {
    let sizes = [(900, 620), (560, 760), (1200, 700), (700, 480), (460, 640), (1000, 800)]
    let pid = try run("/usr/bin/pgrep", ["-x", name])
    guard let pid = pid_t(pid.trimmingCharacters(in: .whitespacesAndNewlines)) else { return }
    let windows =
        attribute(AXUIElementCreateApplication(pid), "AXWindows") as? [AXUIElement] ?? []
    for (at, window) in windows.enumerated() {
        var place = CGPoint(x: 40 + 24 * at, y: 40 + 12 * at)
        var size = CGSize(width: sizes[at % 6].0, height: sizes[at % 6].1)
        AXUIElementSetAttributeValue(
            window, "AXPosition" as CFString, AXValueCreate(.cgPoint, &place)!)
        AXUIElementSetAttributeValue(window, "AXSize" as CFString, AXValueCreate(.cgSize, &size)!)
    }
}
