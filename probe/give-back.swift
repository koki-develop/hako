import AppKit
import Carbon

// A probe, not for merge (DEV-380): how long an exclusive hot key has to stay
// after its keys are let go, for macOS not to act on them.
setbuf(stdout, nil)
let began = Date()
func now() -> Double { Date().timeIntervalSince(began) }
func log(_ s: String) { print(String(format: "[%7.3f] ", now()) + s) }

func key(_ code: CGKeyCode, _ flags: CGEventFlags, _ down: Bool) {
    let event = CGEvent(
        keyboardEventSource: CGEventSource(stateID: .hidSystemState), virtualKey: code, keyDown: down)
    event?.flags = flags
    event?.post(tap: .cghidEventTap)
}
func chord(_ code: CGKeyCode, _ mods: [(CGEventFlags, CGKeyCode)]) {
    var held: CGEventFlags = []
    for (f, c) in mods { held.insert(f); key(c, held, true); usleep(30_000) }
    key(code, held, true); usleep(60_000); key(code, held, false)
    for (f, c) in mods.reversed() { usleep(30_000); held.remove(f); key(c, held, false) }
}
let command: (CGEventFlags, CGKeyCode) = (.maskCommand, 55)
let shift: (CGEventFlags, CGKeyCode) = (.maskShift, 56)

struct Win: Hashable { let owner: String; let layer: Int }
func windows() -> Set<Win> {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return Set(list.map { Win(owner: $0["kCGWindowOwnerName"] as? String ?? "?", layer: $0["kCGWindowLayer"] as? Int ?? 0) })
}
func spotlight() -> Bool { windows().contains { $0.owner == "Spotlight" && $0.layer < 25 } }
func shotRunning() -> Bool {
    let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/pgrep"); p.arguments = ["-x", "screencaptureui"]
    p.standardOutput = Pipe(); try? p.run(); p.waitUntilExit(); return p.terminationStatus == 0
}
func sh(_ s: String) { let p = Process(); p.executableURL = URL(fileURLWithPath: "/bin/bash"); p.arguments = ["-c", s]; try? p.run(); p.waitUntilExit() }

func spotlightWindows() -> [String] {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return list.filter { ["Spotlight", "Screenshot", "screencaptureui"].contains($0["kCGWindowOwnerName"] as? String ?? "") }
        .map { "\($0["kCGWindowOwnerName"] ?? "")/\($0["kCGWindowLayer"] ?? "")/\(($0["kCGWindowBounds"] as? [String: Any])?["Width"] ?? "")x\(($0["kCGWindowBounds"] as? [String: Any])?["Height"] ?? "")" }
}

func shot() -> Bool { windows().contains { $0.owner == "Screenshot" } }
func open() -> Bool { spotlight() || shot() }

// The app: holds the shortcuts, told by its standard input.
if CommandLine.arguments.count > 1 {
    var refs: [EventHotKeyRef] = []
    var types = [EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))]
    for target in [GetApplicationEventTarget(), GetEventDispatcherTarget()] {
        InstallEventHandler(target, { _, _, _ in print("heard"); return noErr }, 1, &types, nil, nil)
    }
    func hold(_ what: String) {
        var out: Unmanaged<CFArray>?
        guard CopySymbolicHotKeys(&out) == noErr, let list = out?.takeRetainedValue() as? [[String: Any]] else { return }
        for (i, one) in list.enumerated() where one[kHISymbolicHotKeyEnabled as String] as? Bool == true {
            let code = one[kHISymbolicHotKeyCode as String] as? Int ?? 65535
            let mods = one[kHISymbolicHotKeyModifiers as String] as? Int ?? 0
            if code == 65535 || (what == "one" && !((code == 49 && mods == cmdKey) || (code == 21 && mods == cmdKey | shiftKey))) { continue }
            var ref: EventHotKeyRef?
            let target = what == "dispatcher" ? GetEventDispatcherTarget() : GetApplicationEventTarget()
            let status = RegisterEventHotKey(UInt32(code), UInt32(mods), EventHotKeyID(signature: 1, id: UInt32(i)), target, UInt32(kEventHotKeyExclusive), &ref)
            if let ref, status == noErr { refs.append(ref) }
            if code == 49 || code == 21 { print("  \(code)/\(String(mods, radix: 16)): \(status)") }
        }
    }
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    let window = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 400, height: 300), styleMask: [.titled], backing: .buffered, defer: false)
    for name in [NSWindow.didResignKeyNotification, NSWindow.didBecomeKeyNotification] {
        NotificationCenter.default.addObserver(forName: name, object: window, queue: nil) { print($0.name.rawValue.contains("Resign") ? "resigned" : "key") }
    }
    Thread.detachNewThread {
        while let line = readLine() {
            DispatchQueue.main.sync {
                switch line {
                case "front": app.activate(ignoringOtherApps: true); window.makeKeyAndOrderFront(nil)
                case "back": refs.forEach { UnregisterEventHotKey($0) }; refs = []
                default: hold(line)
                }
            }
            print("done")
        }
        exit(0)
    }
    app.run()
}

let child = Process(), toChild = Pipe(), fromChild = Pipe()
child.executableURL = URL(fileURLWithPath: CommandLine.arguments[0])
child.arguments = ["app"]
child.standardInput = toChild; child.standardOutput = fromChild
let lock = NSLock()
var told = ""
fromChild.fileHandleForReading.readabilityHandler = { h in
    let text = String(data: h.availableData, encoding: .utf8) ?? ""
    lock.lock(); told += text; lock.unlock()
}
func news() -> String { lock.lock(); defer { lock.unlock(); told = "" }; return told.replacingOccurrences(of: "\n", with: " ") }
func tell(_ s: String) -> String {
    toChild.fileHandleForWriting.write((s + "\n").data(using: .utf8)!)
    var got = ""
    let end = now() + 5
    while !got.contains("done"), now() < end { usleep(10_000); got += news() }
    return got
}
try child.run()
sleep(2)

func clear() {
    var tries = 0
    while open(), tries < 4 { key(53, [], true); key(53, [], false); usleep(400_000); tries += 1 }
    if open() { sh("killall Spotlight; killall screencaptureui"); sleep(3); log("  Escape did not close it, killed: \(spotlightWindows())") }
    _ = tell("front"); usleep(400_000)
}
func trial(_ name: String, _ code: CGKeyCode, _ mods: [(CGEventFlags, CGKeyCode)], hold how: String?, real: Bool, after delay: Int?, first: Bool) {
    clear()
    if let how { let s = tell(how); if first { log(s) }; usleep(500_000) }
    let ready = !open(); _ = news()
    var shown: Double?
    let start = now()
    let done = DispatchSemaphore(value: 0)
    Thread.detachNewThread {
        while now() - start < 2.5 { if open() { shown = now() - start; break }; usleep(10_000) }
        done.signal()
    }
    if real { chord(code, mods) } else {
        let f = mods.reduce(into: CGEventFlags()) { $0.insert($1.0) }
        key(code, f, true); usleep(60_000); key(code, f, false)
    }
    let ended = now() - start
    var heard = "", back: Double?
    if let delay { usleep(UInt32(delay) * 1000); heard = tell("back"); back = now() - start }
    done.wait(); heard += news()
    let f = { (d: Double?) in d.map { String(format: "%.2f", $0) } ?? "-" }
    log("\(name) clear=\(ready): \(shown == nil ? "NOTHING" : "SHOWN \(f(shown))") let go=\(f(ended)) back=\(f(back)) [\(heard)]")
    clear(); _ = tell("back")
}
let space: (CGKeyCode, [(CGEventFlags, CGKeyCode)]) = (49, [command]), four: (CGKeyCode, [(CGEventFlags, CGKeyCode)]) = (21, [shift, command])
for (name, k, how, real, delay, times) in [
    ("space not held", space, nil, true, nil, 2), ("space never back", space, "all", true, nil, 6),
    ("space back at 0", space, "all", true, 0, 6), ("space back at 1000", space, "all", true, 1000, 4),
    ("space one alone", space, "one", true, nil, 4), ("space dispatcher", space, "dispatcher", true, nil, 4),
    ("space flags", space, "all", false, nil, 4), ("shot not held", four, nil, true, nil, 2),
    ("shot never back", four, "all", true, nil, 4), ("shot back at 0", four, "all", true, 0, 4),
] as [(String, (CGKeyCode, [(CGEventFlags, CGKeyCode)]), String?, Bool, Int?, Int)] {
    for i in 0..<times { trial(name, k.0, k.1, hold: how, real: real, after: delay, first: i == 0) }
}
child.terminate()
