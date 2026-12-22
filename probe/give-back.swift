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

var refs: [EventHotKeyRef] = []
var types = [
    EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed)),
    EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyReleased)),
]
var heard = 0
InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
    let pressed = GetEventKind(event) == UInt32(kEventHotKeyPressed)
    if pressed { heard += 1 }
    log("  hot key \(pressed ? "pressed" : "released")")
    return noErr
}, 2, &types, nil, nil)
func hold() {
    var out: Unmanaged<CFArray>?
    guard CopySymbolicHotKeys(&out) == noErr, let list = out?.takeRetainedValue() as? [[String: Any]] else { return }
    for (i, one) in list.enumerated() where one[kHISymbolicHotKeyEnabled as String] as? Bool == true {
        let code = one[kHISymbolicHotKeyCode as String] as? Int ?? 65535
        let mods = one[kHISymbolicHotKeyModifiers as String] as? Int ?? 0
        if code == 65535 { continue }
        var ref: EventHotKeyRef?
        if RegisterEventHotKey(UInt32(code), UInt32(mods), EventHotKeyID(signature: 1, id: UInt32(i)), GetApplicationEventTarget(), UInt32(kEventHotKeyExclusive), &ref) == noErr, let ref { refs.append(ref) }
    }
}
func letGo() { refs.forEach { UnregisterEventHotKey($0) }; refs = [] }


func spotlightWindows() -> [String] {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return list.filter { ["Spotlight", "Screenshot", "screencaptureui"].contains($0["kCGWindowOwnerName"] as? String ?? "") }
        .map { "\($0["kCGWindowOwnerName"] ?? "")/\($0["kCGWindowLayer"] ?? "")/\(($0["kCGWindowBounds"] as? [String: Any])?["Width"] ?? "")x\(($0["kCGWindowBounds"] as? [String: Any])?["Height"] ?? "")" }
}
func shot() -> Bool { windows().contains { $0.owner == "Screenshot" } }
func open() -> Bool { spotlight() || shot() }
func front() -> String { NSWorkspace.shared.frontmostApplication?.localizedName ?? "?" }

/// Closes what is open, and says how that went.
func clear() {
    var tries = 0
    while open(), tries < 8 { key(53, [], true); key(53, [], false); usleep(500_000); tries += 1 }
    if open() { log("  STILL OPEN \(spotlightWindows()), killed"); sh("killall Spotlight; killall screencaptureui"); sleep(3) }
    DispatchQueue.main.sync { NSApp.activate(ignoringOtherApps: true); window.makeKeyAndOrderFront(nil) }
    usleep(500_000)
}

/// `delay` counts from when everything is let go; nil never holds, -1 never gives back.
func trial(_ name: String, _ code: CGKeyCode, _ mods: [(CGEventFlags, CGKeyCode)], real: Bool, after delay: Int?) {
    clear()
    if delay != nil { DispatchQueue.main.sync { hold() }; usleep(700_000) }
    let ready = !open(), was = front(), before = heard
    var shown: Double?
    let start = now()
    let done = DispatchSemaphore(value: 0)
    Thread.detachNewThread {
        while now() - start < 3.5 { if open() { shown = now() - start; break }; usleep(10_000) }
        done.signal()
    }
    if real { chord(code, mods) } else {
        let f = mods.reduce(into: CGEventFlags()) { $0.insert($1.0) }
        key(code, f, true); usleep(60_000); key(code, f, false)
    }
    let ended = now() - start
    var back: Double?
    if let delay, delay >= 0 {
        if delay > 0 { usleep(UInt32(delay) * 1000) }
        DispatchQueue.main.sync { letGo() }; back = now() - start
    }
    done.wait()
    let f = { (d: Double?) in d.map { String(format: "%.2f", $0) } ?? "-" }
    log("\(name) \(real ? "real" : "flags") delay=\(delay.map(String.init) ?? "not held") clear=\(ready) front=\(was): shown=\(f(shown)) let go=\(f(ended)) given back=\(f(back)) heard=\(heard - before) \(spotlightWindows())")
    clear()
    DispatchQueue.main.sync { letGo() }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 400, height: 300), styleMask: [.titled], backing: .buffered, defer: false)
Thread.detachNewThread {
    sleep(1)
    log("at first: \(spotlightWindows())")
    for round in 0..<2 {
        for real in [true, false] {
            for delay in [-1, nil, 0, 300, 1000, 2000] as [Int?] {
                trial("\(round) space", 49, [command], real: real, after: delay)
            }
        }
        for delay in [-1, nil, 0, 300, 1000, 2000] as [Int?] {
            trial("\(round) shot", 21, [shift, command], real: true, after: delay)
        }
    }
    exit(0)
}
app.run()
