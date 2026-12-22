import AppKit

// A probe, not for merge (DEV-380): pictures of the hotkey in the settings.
let out = CommandLine.arguments[2]
let process = Process()
process.executableURL = URL(fileURLWithPath: CommandLine.arguments[1])
process.arguments = ["--login", "-AppleLanguages", "(ja)"]
func press(_ key: CGKeyCode, _ flags: CGEventFlags = []) {
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: CGEventSource(stateID: .hidSystemState), virtualKey: key, keyDown: down)
        e?.flags = flags; e?.post(tap: .cghidEventTap); usleep(40_000)
    }
    usleep(700_000)
}
func window() -> (Int, CGRect)? {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for w in list where w["kCGWindowOwnerPID"] as? Int32 == process.processIdentifier && w["kCGWindowLayer"] as? Int == 0 {
        return (w["kCGWindowNumber"] as! Int, CGRect(dictionaryRepresentation: w["kCGWindowBounds"] as! CFDictionary)!)
    }
    return nil
}
func mouse(_ p: CGPoint, click: Bool) {
    for t: CGEventType in click ? [.mouseMoved, .leftMouseDown, .leftMouseUp] : [.mouseMoved] {
        CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap); usleep(60_000)
    }
    usleep(400_000)
}
func shot(_ name: String) {
    guard let (id, frame) = window() else { print("no window for \(name)"); return }
    print("\(name) \(frame)")
    let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    p.arguments = ["-x", "-o", "-l\(id)", "\(out)/\(name).png"]; try! p.run(); p.waitUntilExit()
}
try! process.run()
let record = NSHomeDirectory() + "/Library/Logs/me.koki.hako/hako.log"
func text() -> String { (try? String(contentsOfFile: record, encoding: .utf8)) ?? "" }
let end = Date() + 40
while !text().contains("the launcher's page has drawn"), Date() < end { usleep(200_000) }
sleep(1)
func all() -> String {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return list.map { "\($0["kCGWindowOwnerName"] ?? "?")/\($0["kCGWindowOwnerPID"] ?? "?")@\($0["kCGWindowLayer"] ?? "?")" }.joined(separator: " ")
}
for mode in ["light", "dark"] {
    let o = Process(); o.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
    o.arguments = ["-e", "tell application \"System Events\" to tell appearance preferences to set dark mode to \(mode == "dark")"]
    try! o.run(); o.waitUntilExit(); sleep(2)
    press(49, .maskAlternate); print("launcher: \(all())"); press(43, .maskCommand); sleep(3); print("settings: \(all())")
    guard let (_, f) = window() else { print("no window"); continue }
    let field = CGPoint(x: f.maxX - 60, y: f.minY + 72), aside = CGPoint(x: f.minX + 300, y: f.minY + 190)
    mouse(aside, click: false); shot("\(mode)-1-normal")
    mouse(field, click: true); mouse(aside, click: false); shot("\(mode)-2-recording")
    press(38, .maskCommand); shot("\(mode)-3-refused")
    mouse(field, click: true); press(40, [.maskControl, .maskAlternate]); mouse(aside, click: false); shot("\(mode)-4-changed")
    press(13, .maskCommand); sleep(1)
}
process.terminate()
print("hako \(process.processIdentifier)\n" + text())
