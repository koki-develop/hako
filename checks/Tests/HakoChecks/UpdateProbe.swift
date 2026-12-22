import ApplicationServices
import Foundation
import HakoDriver
import Testing

private let app = "/Applications/Hako.app"
private let log = NSHomeDirectory() + "/Library/Logs/me.koki.hako/hako.log"
private let env = ProcessInfo.processInfo.environment

private func pids() -> [pid_t] {
    ((try? run("/usr/bin/pgrep", ["-f", "^\(app)/Contents/MacOS/"])) ?? "")
        .split(separator: "\n").compactMap { pid_t($0) }
}
private func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success
        ? value : nil
}
private func children(_ element: AXUIElement) -> [AXUIElement] {
    attribute(element, "AXChildren") as? [AXUIElement] ?? []
}
private func extra(_ pid: pid_t) -> AXUIElement? {
    let hako = AXUIElementCreateApplication(pid)
    guard let bar = attribute(hako, "AXExtrasMenuBar") else { return nil }
    return children(bar as! AXUIElement).first
}
private func items(_ extra: AXUIElement) -> [AXUIElement] {
    children(extra).first.map(children) ?? []
}
private func title(_ item: AXUIElement) -> String { attribute(item, "AXTitle") as? String ?? "" }
private func text() -> String { (try? String(contentsOfFile: log, encoding: .utf8)) ?? "" }
private func quitAll() async throws {
    for pid in pids() { kill(pid, SIGTERM) }
    try await pause(.seconds(1))
    for pid in pids() { kill(pid, SIGKILL) }
    try? FileManager.default.removeItem(atPath: log)
}
private func install(_ from: String) throws {
    try? FileManager.default.removeItem(atPath: app)
    try run("/bin/cp", ["-R", env[from]!, app])
}
private func version() -> String {
    (try? run(
        "/usr/libexec/PlistBuddy",
        ["-c", "Print :CFBundleShortVersionString", app + "/Contents/Info.plist"])) ?? "none"
}
private func until(_ words: String, _ seconds: Int = 20) async throws {
    for _ in 0..<(seconds * 4) {
        if text().contains(words) { return }
        try await pause(.milliseconds(250))
    }
    say("NOT SEEN: \(words)")
}
private func start(_ arguments: [String] = [], mark: String = "1") throws {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: app + "/Contents/MacOS/hako")
    process.arguments = arguments
    process.environment = env.merging(["HAKO_PROBE_MARK": mark]) { $1 }
    process.standardError = FileHandle.nullDevice
    try process.run()
}
private func shoot(_ name: String, _ rect: String) throws {
    try run("/usr/sbin/screencapture", ["-x", "-R", rect, env["PROBE_OUT"]! + "/\(name).png"])
}
private func press(_ words: String) async throws {
    guard let pid = pids().first, let extra = extra(pid) else { return say("NO MENU EXTRA") }
    let frame = Accessibility.frameOf(extra)
    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
    try await pause(.milliseconds(800))
    say("menu for \(words): \(items(extra).map(title))")
    try await Keyboard.press(.down)
    try await pause(.milliseconds(300))
    try await Keyboard.press(.enter)
}
private func menuPicture(_ name: String) async throws {
    guard let pid = pids().first, let extra = extra(pid) else { return say("NO MENU EXTRA") }
    let frame = Accessibility.frameOf(extra)
    say("extra at \(frame)")
    try shoot(name + "-bar", "\(Int(frame.midX) - 90),0,180,\(Int(frame.maxY) + 4)")
    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
    try await pause(.seconds(1))
    try shoot(name + "-menu", "\(Int(frame.midX) - 110),0,330,200")
    try await Keyboard.press(.escape)
    try await pause(.milliseconds(500))
}
private func dump(_ what: String) {
    say("==== \(what)")
    for line in text().split(separator: "\n")
    where line.contains("PROBE") || line.contains("started (") || line.contains("updater")
        || line.contains("open")
    {
        say("  " + line)
    }
}

@Suite(.serialized) struct UpdateProbe {
    /// What typing reaches with an alert of Hako on the screen.
    @Test func keyboardOverAnAlert() async throws {
        try await quitAll()
        try run(env["PROBE_SPOIL"]!, ["older"])
        try install("OLD_APP")
        for clicksAway in [false, true] {
            try start(["--login"])
            try await until("PROBE nothing newer")
            try await pause(.seconds(4))
            try await press("アップデートを確認")
            try await pause(.seconds(3))
            say("==== an alert is open, clicked away from it: \(clicksAway)")
            say("alerts \((try? Desktop.alerts()) ?? "?")")
            if clicksAway { try await Pointer.click(at: CGPoint(x: 1500, y: 700)) }
            try await Keyboard.optionSpace()
            try await pause(.seconds(2))
            say("shown: \(windows())")
            try await Keyboard.type("calcu")
            try await pause(.seconds(2))
            try shoot("typed-\(clicksAway)", "0,0,1920,1000")
            say("focused: \(focused())")
            try await Keyboard.press(.enter)
            try await pause(.seconds(2))
            say("after Enter: \(windows()) alerts \((try? Desktop.alerts()) ?? "?")")
            try shoot("entered-\(clicksAway)", "0,0,1920,1000")
            try Desktop.quit("Calculator")
            dump("the record")
            closeAlerts()
            try await quitAll()
        }
        try run(env["PROBE_SPOIL"]!, ["restore"])
    }

    /// What has the keyboard, as assistive technology is told.
    private func focused() -> String {
        guard let element = attribute(AXUIElementCreateSystemWide(), "AXFocusedUIElement") else {
            return "nothing"
        }
        var pid: pid_t = 0
        AXUIElementGetPid(element as! AXUIElement, &pid)
        return "\((try? run("/bin/ps", ["-o", "comm=", "-p", "\(pid)"])) ?? "?") "
            + "\(attribute(element as! AXUIElement, "AXRole") ?? "" as AnyObject): "
            + "\(attribute(element as! AXUIElement, "AXValue") ?? "" as AnyObject)"
    }

    @Test func everything() async throws {
        try await quitAll()
        for (mode, desktop) in [(MacLook.Mode.light, MacLook.Desktop.white), (.dark, .black)] {
            try await Appearance.set(MacLook(mode, desktop))
            for mark in ["1", "2", "3"] {
                try install("OLD_APP")
                try start(["--login"], mark: mark)
                try await until("PROBE marked")
                try await pause(.seconds(1))
                try await menuPicture("\(mode.rawValue)-\(mark)")
                try await quitAll()
            }
        }
        // Plain update.
        try install("OLD_APP")
        try start(["--login"])
        try await until("PROBE marked")
        let before = pids()
        try await press("アップデート（")
        try await until("PROBE installed")
        try await pause(.seconds(6))
        say("pids \(before) -> \(pids()), version \(version()), windows \(windows())")
        say(
            (try? run("/bin/ps", ["-o", "pid,ppid,pgid,command", "-p", "\(pids().first ?? 1)"]))
                ?? "")
        say(
            "codesign: \((try? run("/usr/bin/codesign", ["--verify", "--deep", "--strict", app])) ?? "BROKEN")"
        )
        say("alerts: \((try? Desktop.alerts()) ?? "?")")
        try await Keyboard.optionSpace()
        try await pause(.seconds(2))
        say("after Option+Space: windows \(windows())")
        dump("a plain update")
        try await quitAll()
        // Started by launchd, as at login.
        try install("OLD_APP")
        let agent = NSTemporaryDirectory() + "probe.plist"
        try """
        <?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>Label</key><string>Hako</string>
        <key>ProgramArguments</key><array><string>\(app)/Contents/MacOS/hako</string><string>--login</string></array>
        <key>RunAtLoad</key><true/></dict></plist>
        """.write(toFile: agent, atomically: true, encoding: .utf8)
        try run("/bin/launchctl", ["bootstrap", "gui/\(getuid())", agent])
        try await until("PROBE marked")
        let login = pids()
        try await press("アップデート（")
        try await until("PROBE installed")
        try await pause(.seconds(10))
        say("at login: pids \(login) -> \(pids()), version \(version())")
        dump("an update of a Hako launchd started")
        _ = try? run("/bin/launchctl", ["bootout", "gui/\(getuid())/Hako"])
        try await quitAll()
        // Failures: what the download gives is changed on the server.
        for bad in ["altered", "cut", "gone"] {
            try install("OLD_APP")
            try start(["--login"])
            try await until("PROBE marked")
            try run(env["PROBE_SPOIL"]!, [bad])
            try await press("アップデート（")
            try await until("PROBE could not install", 30)
            try await pause(.seconds(2))
            say("\(bad): version \(version()), alerts: \((try? Desktop.alerts()) ?? "?")")
            if bad == "altered" { try alertPicture("alert-failed") }
            dump("the download is \(bad)")
            try run(env["PROBE_SPOIL"]!, ["restore"])
            try await quitAll()
            closeAlerts()
        }
        // Asked by hand: nothing newer, and no server.
        try run(env["PROBE_SPOIL"]!, ["older"])
        try install("OLD_APP")
        try start(["--login"])
        try await until("PROBE nothing newer")
        try await press("アップデートを確認")
        try await pause(.seconds(3))
        say("latest: alerts \((try? Desktop.alerts()) ?? "?")")
        try alertPicture("alert-latest")
        try await Keyboard.optionSpace()
        try await pause(.seconds(2))
        say("launcher over the alert: windows \(windows())")
        try shoot("alert-launcher", "0,0,1920,1000")
        closeAlerts()
        try await quitAll()
        // On a disk nothing can be written to.
        try run(env["PROBE_SPOIL"]!, ["restore"])
        let readOnly = Process()
        readOnly.executableURL = URL(fileURLWithPath: env["OLD_READONLY"]! + "/Contents/MacOS/hako")
        readOnly.arguments = ["--login"]
        readOnly.standardError = FileHandle.nullDevice
        try readOnly.run()
        try await until("PROBE marked")
        if let extra = extra(readOnly.processIdentifier) {
            let frame = Accessibility.frameOf(extra)
            try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
            try await pause(.milliseconds(800))
            try await Keyboard.press(.down)
            try await Keyboard.press(.enter)
        }
        try await until("PROBE could not install")
        dump("on a read-only disk")
        readOnly.terminate()
        closeAlerts()
        try await Appearance.restore()
    }

    /// The layer and the size of each window of Hako on the screen.
    private func windows() -> String {
        let all =
            CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]
            ?? []
        let mine = Set(pids().map(Int.init))
        return all.filter {
            mine.contains(($0[kCGWindowOwnerPID as String] as? NSNumber)?.intValue ?? 0)
        }.map {
            let bounds = $0[kCGWindowBounds as String] as? [String: Any] ?? [:]
            return
                "\($0[kCGWindowLayer as String] ?? "?"):\(bounds["Width"] ?? "?")x\(bounds["Height"] ?? "?")"
        }.joined(separator: " ") + " front: \((try? Desktop.frontmostApp()) ?? "?")"
    }

    private func alertPicture(_ name: String) throws {
        let all =
            CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]
            ?? []
        for window in all
        where (window[kCGWindowOwnerName as String] as? String) == "UserNotificationCenter" {
            let id = (window[kCGWindowNumber as String] as? NSNumber)?.intValue ?? 0
            try run(
                "/usr/sbin/screencapture",
                ["-x", "-l", "\(id)", env["PROBE_OUT"]! + "/\(name).png"])
        }
    }

    private func closeAlerts() {
        _ = try? run("/usr/bin/pkill", ["UserNotificationCenter"])
    }
}
