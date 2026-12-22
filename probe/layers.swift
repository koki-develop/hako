import AppKit

func run(_ args: [String]) -> Process {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: args[0])
    p.arguments = Array(args.dropFirst())
    try? p.run()
    return p
}
func windows() -> [Int: String] {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    var found: [Int: String] = [:]
    for w in list {
        let pid = w["kCGWindowOwnerPID"] as? Int32 ?? 0
        let app = NSRunningApplication(processIdentifier: pid)
        let b = w["kCGWindowBounds"] as? [String: Any] ?? [:]
        found[w["kCGWindowNumber"] as? Int ?? 0] =
            "layer \(w["kCGWindowLayer"] ?? "?") owner \(w["kCGWindowOwnerName"] ?? "?") bundle \(app?.bundleIdentifier ?? "nil") policy \(app.map { "\($0.activationPolicy.rawValue)" } ?? "nil") alpha \(w["kCGWindowAlpha"] ?? "?") at \(b["X"] ?? "?"),\(b["Y"] ?? "?") \(b["Width"] ?? "?")x\(b["Height"] ?? "?")"
    }
    return found
}
func key(_ code: CGKeyCode, _ flags: CGEventFlags) {
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)
        e?.flags = flags
        e?.post(tap: .cghidEventTap)
        usleep(50_000)
    }
}
func show(_ name: String, after wait: Double = 4, _ act: () -> Void) {
    let before = windows()
    act()
    Thread.sleep(forTimeInterval: wait)
    print("=== \(name)")
    for (id, text) in windows().sorted(by: { $0.key < $1.key }) where before[id] == nil { print("  \(id): \(text)") }
}
print(ProcessInfo.processInfo.operatingSystemVersionString)
print("=== at the start")
for (id, text) in windows().sorted(by: { $0.key < $1.key }) { print("  \(id): \(text)") }
_ = run(["/usr/bin/open", "-e", "/tmp/probe.txt"])
Thread.sleep(forTimeInterval: 4)
show("the character viewer (ctrl+cmd+space)") { key(49, [.maskControl, .maskCommand]) }
let png = run(["/usr/sbin/screencapture", "-x", "/tmp/viewer.png"]); png.waitUntilExit()
key(53, [])
Thread.sleep(forTimeInterval: 1)
show("a notification") { _ = run(["/usr/bin/osascript", "-e", "display notification \"hello\" with title \"probe\""]) }
show("the screenshot tools (cmd+shift+5)") { key(23, [.maskShift, .maskCommand]) }
key(53, [])
Thread.sleep(forTimeInterval: 1)
var item: Process?
show("a menu bar icon of an app without a Dock icon") {
    item = run(["/usr/bin/osascript", "-l", "JavaScript", "-e",
        "ObjC.import('AppKit'); const app=$.NSApplication.sharedApplication; app.setActivationPolicy(1); const i=$.NSStatusBar.systemStatusBar.statusItemWithLength(-1); i.button.title='PROBE'; app.run"])
}
item?.terminate()
