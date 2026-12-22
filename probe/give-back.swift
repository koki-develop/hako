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

/// Seconds until `shows`, or nil when it does not within 2.5.
func wait(_ shows: () -> Bool) -> Double? {
    let start = now()
    while now() - start < 2.5 { if shows() { return now() - start }; usleep(20_000) }
    return nil
}
func say(_ t: Double?) -> String { t.map { String(format: "SHOWN after %.2f s", $0) } ?? "nothing" }

func trial(_ name: String, _ code: CGKeyCode, _ mods: [(CGEventFlags, CGKeyCode)], after delay: Int?, _ shows: () -> Bool) {
    if delay != nil { DispatchQueue.main.sync { hold() }; usleep(700_000) }
    let before = heard
    chord(code, mods)
    if let delay, delay < 2500 {
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(delay)) { letGo(); log("  given back") }
    }
    let t = wait(shows)
    log("\(name) delay=\(delay.map(String.init) ?? "not held"): \(say(t)), heard \(heard - before)")
    if t != nil { usleep(400_000); key(53, [], true); key(53, [], false); usleep(700_000) }
    DispatchQueue.main.sync { letGo() }
    usleep(300_000)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
Thread.detachNewThread {
    sleep(1)
    let base = windows()
    log("=== Command+Shift+4, not held")
    chord(21, [shift, command]); sleep(2)
    log("new windows: \(windows().subtracting(base)), process: \(shotRunning())")
    key(53, [], true); key(53, [], false); sleep(1)
    log("after Escape, process: \(shotRunning())")
    log("=== Command+Space"); 
    for cold in [true, false] {
        for delay in [nil, 0, 50, 100, 200, 400, 800, 1600, 2500] as [Int?] {
            for _ in 0..<2 {
                if cold { sh("killall Spotlight"); sleep(2) }
                trial("Spotlight \(cold ? "cold" : "warm")", 49, [command], after: delay, spotlight)
            }
        }
    }
    exit(0)
}
app.run()
