import AppKit
import Carbon
import WebKit

// A probe, not for merge (DEV-380).
let args = CommandLine.arguments
setbuf(stdout, nil)

func post(_ key: CGKeyCode, _ flags: CGEventFlags) {
    let source = CGEventSource(stateID: .hidSystemState)
    for down in [true, false] {
        let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)
        event?.flags = flags
        event?.post(tap: .cghidEventTap)
        usleep(30_000)
    }
}

func carbon(_ s: String) -> UInt32 {
    var m = 0
    if s.contains("c") { m |= cmdKey }
    if s.contains("s") { m |= shiftKey }
    if s.contains("o") { m |= optionKey }
    if s.contains("t") { m |= controlKey }
    return UInt32(m)
}

func symbolic() -> [(Int, Int, Bool)] {
    var out: Unmanaged<CFArray>?
    guard CopySymbolicHotKeys(&out) == noErr, let list = out?.takeRetainedValue() as? [[String: Any]]
    else { return [] }
    return list.map {
        (
            $0[kHISymbolicHotKeyCode as String] as? Int ?? -1,
            $0[kHISymbolicHotKeyModifiers as String] as? Int ?? -1,
            $0[kHISymbolicHotKeyEnabled as String] as? Bool ?? false
        )
    }
}

if args[1] == "press" {
    var f: CGEventFlags = []
    let s = args[3]
    if s.contains("c") { f.insert(.maskCommand) }
    if s.contains("s") { f.insert(.maskShift) }
    if s.contains("o") { f.insert(.maskAlternate) }
    if s.contains("t") { f.insert(.maskControl) }
    if s.contains("f") { f.insert(.maskSecondaryFn) }
    post(CGKeyCode(args[2])!, f)
    exit(0)
}
if args[1] == "symbolic" {
    for (code, mods, on) in symbolic() { print("SYM code=\(code) mods=\(String(mods, radix: 16)) on=\(on)") }
    exit(0)
}
if args[1] == "windows" {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    let names = list.filter { ($0["kCGWindowLayer"] as? Int ?? 0) < 25 || ($0["kCGWindowOwnerName"] as? String) == "Spotlight" }
        .map { "\($0["kCGWindowOwnerName"] ?? "?")@\($0["kCGWindowLayer"] ?? 0)" }
    print("front=\(NSWorkspace.shared.frontmostApplication?.localizedName ?? "?") windows=\(names)")
    exit(0)
}


if args[1] == "drive" {
    let here = args[2]
    var sent: [String: Int] = ["A": 0, "B": 0]
    let began = Date()
    func log(_ a: String) -> String { (try? String(contentsOfFile: "\(here)/\(a).log", encoding: .utf8)) ?? "" }
    func until(_ s: Double, _ ok: () -> Bool) { let end = Date() + s; while !ok(), Date() < end { usleep(30_000) } }
    func tell(_ a: String, _ c: String) {
        sent[a]! += 1
        let h = FileHandle(forWritingAtPath: "\(here)/\(a).cmd")!; h.seekToEndOfFile(); h.write((c + "\n").data(using: .utf8)!)
        let n = sent[a]!
        until(4) { log(a).contains("done \(n)\n") }
    }
    func spotlight() -> Bool {
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
        return list.contains { ($0["kCGWindowOwnerName"] as? String) == "Spotlight" && ($0["kCGWindowLayer"] as? Int ?? 0) < 25 }
    }
    func front() -> String {
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
        return list.first { ($0["kCGWindowLayer"] as? Int) == 0 }?["kCGWindowOwnerName"] as? String ?? "?"
    }
    func pressed(_ k: Int, _ s: String) {
        let a0 = log("A").count, b0 = log("B").count
        var f: CGEventFlags = []
        if s.contains("c") { f.insert(.maskCommand) }
        if s.contains("s") { f.insert(.maskShift) }
        if s.contains("o") { f.insert(.maskAlternate) }
        if s.contains("t") { f.insert(.maskControl) }
        if [96, 123, 124, 125, 126, 103, 105].contains(k) { f.insert(.maskSecondaryFn) }
        post(CGKeyCode(k), f)
        usleep(700_000)
        let open = spotlight()
        let news = { (a: String, n: Int) in String(log(a).dropFirst(n)).replacingOccurrences(of: "\n", with: " | ") }
        print("  press \(k) \(s) [\(String(format: "%.0f", Date().timeIntervalSince(began)))s]: A{\(news("A", a0))} B{\(news("B", b0))} spotlight=\(open) front=\(front())")
        if open { post(53, []); usleep(400_000); if spotlight() { post(53, []); usleep(400_000) } }
        tell("B", "front"); usleep(200_000)
    }
    func title(_ t: String) { print("=== \(t) [\(String(format: "%.0f", Date().timeIntervalSince(began)))s]") }
    until(60) { log("A").contains("READY") && log("B").contains("READY") }
    title("started")
    let keys: [(Int, String)] = [(49, "o"), (49, "c"), (49, "co"), (40, "cot"), (126, "t"), (12, "c"), (4, "c"), (43, "c"), (0, "o"), (96, ""), (53, ""), (48, ""), (33, "co"), (93, "co"), (102, "o"), (104, "o"), (50, "c"), (2, "co"), (53, "c")]
    tell("B", "window"); usleep(1_500_000)
    title("1 the window in front, nothing else"); for (k, s) in keys { pressed(k, s) }
    title("2 the page alone, the monitor lets go"); tell("B", "consume:0"); for (k, s) in [(49, "o"), (0, "o"), (33, "co"), (96, "")] { pressed(k, s) }; tell("B", "consume:1")
    title("3 the system's own registered, options 0"); tell("B", "symreg:0"); for (k, s) in [(49, "c"), (49, "co"), (126, "t"), (2, "co"), (50, "c")] { pressed(k, s) }; tell("B", "unreg")
    title("4 the system's own registered exclusively"); tell("B", "symreg:1"); for (k, s) in [(49, "c"), (49, "co"), (126, "t"), (2, "co"), (50, "c"), (53, "c")] { pressed(k, s) }; tell("B", "unreg")
    title("5 let go again"); pressed(49, "c")
    title("6 hot keys disabled by PushSymbolicHotKeyMode"); tell("B", "push:1"); for (k, s) in [(49, "c"), (49, "co"), (126, "t")] { pressed(k, s) }; tell("B", "pop")
    title("7 A holds a key, options 0"); tell("A", "reg:40:cot:0"); pressed(40, "cot")
    tell("B", "reg:40:cot:0"); print("  B registers it too"); pressed(40, "cot"); tell("B", "unreg")
    tell("B", "reg:40:cot:1"); print("  B registers it exclusively"); pressed(40, "cot"); tell("B", "unreg"); tell("A", "unreg")
    title("8 A holds a key exclusively"); tell("A", "reg:40:cot:1"); tell("B", "try:40:cot:0"); tell("B", "try:40:cot:1"); tell("B", "reg:40:cot:0"); pressed(40, "cot"); tell("B", "unreg"); tell("A", "unreg")
    title("9 what can be registered"); for t in ["0:o", "0:os", "0:s", "0:", "96:", "96:s", "93:co", "94:co", "102:o", "104:o"] { tell("B", "try:\(t):0") }
    title("10 the system's own, tried"); tell("B", "say:options 0"); tell("B", "symtry:0"); tell("B", "say:exclusive"); tell("B", "symtry:1")
    title("end"); print(log("B"))
    exit(0)
}

// serve <log> <commands>
let log = FileHandle(forWritingAtPath: args[2])!
func say(_ s: String) { log.seekToEndOfFile(); log.write((s + "\n").data(using: .utf8)!) }

final class Page: NSObject, WKScriptMessageHandler {
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) { say("page \(m.body)") }
}
let page = Page()
let app = NSApplication.shared
var refs: [EventHotKeyRef?] = []
var types = [EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))]
InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
    var id = EventHotKeyID()
    GetEventParameter(event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID), nil,
        MemoryLayout<EventHotKeyID>.size, nil, &id)
    say("hotkey \(id.id)")
    return noErr
}, 1, &types, nil, nil)
var next: UInt32 = 1
func register(_ key: UInt32, _ mods: UInt32, _ options: UInt32) -> OSStatus {
    var ref: EventHotKeyRef?
    let status = RegisterEventHotKey(key, mods, EventHotKeyID(signature: 0x7072_6f62, id: next), GetApplicationEventTarget(), options, &ref)
    next += 1
    refs.append(ref)
    return status
}
var token: UnsafeMutableRawPointer?
var consume = true
var monitor: Any?
var window: NSWindow?
func run(_ command: String) {
    let p = command.split(separator: ":", omittingEmptySubsequences: false).map(String.init)
    switch p[0] {
    case "reg": say("reg \(command) id=\(next) status=\(register(UInt32(p[1])!, carbon(p[2]), UInt32(p[3])!))")
    case "try":
        let s = register(UInt32(p[1])!, carbon(p[2]), UInt32(p[3])!)
        if let r = refs.last ?? nil { UnregisterEventHotKey(r) }
        say("try \(command) status=\(s)")
    case "symreg":
        var statuses: [OSStatus: Int] = [:]
        for (code, mods, on) in symbolic() where on && code != 65535 {
            let id = next
            let s = register(UInt32(code), UInt32(mods), UInt32(p[1])!)
            statuses[s, default: 0] += 1
            say("symreg id=\(id) code=\(code) mods=\(String(mods, radix: 16)) status=\(s)")
        }
        say("symreg \(statuses)")
    case "symtry":
        for (code, mods, on) in symbolic() where on && code != 65535 {
            let s = register(UInt32(code), UInt32(mods), UInt32(p[1])!)
            if let r = refs.last ?? nil { UnregisterEventHotKey(r) }
            if s != 0 { say("symtry code=\(code) mods=\(String(mods, radix: 16)) status=\(s)") }
        }
        say("symtry done")
    case "push":
        token = PushSymbolicHotKeyMode(OptionBits(p[1])!)
        say("push \(p[1]) token=\(token as Any) mode=\(GetSymbolicHotKeyMode()) trusted=\(AXIsProcessTrusted())")
    case "window":
        app.setActivationPolicy(.regular)
        let menu = NSMenu(); let item = NSMenuItem(); let sub = NSMenu()
        sub.addItem(withTitle: "Hide", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        sub.addItem(withTitle: "Quit", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        item.submenu = sub; menu.addItem(item); app.mainMenu = menu
        let config = WKWebViewConfiguration()
        config.userContentController.add(page, name: "p")
        let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 500, height: 200), configuration: config)
        web.loadHTMLString("<button autofocus id=b>x</button><script>b.focus();addEventListener('keydown',e=>{webkit.messageHandlers.p.postMessage(`code=${e.code} key=${e.key} alt=${e.altKey} ctrl=${e.ctrlKey} meta=${e.metaKey} shift=${e.shiftKey}`)},true)</script>", baseURL: nil)
        let w = NSWindow(contentRect: web.frame, styleMask: [.titled, .closable], backing: .buffered, defer: false)
        w.contentView = web; w.title = "Probe"; w.center(); w.makeKeyAndOrderFront(nil); w.makeFirstResponder(web)
        window = w
        NSEvent.addLocalMonitorForEvents(matching: [.keyDown]) { e in
            say("monitor code=\(e.keyCode) mods=\(String(e.modifierFlags.rawValue, radix: 16)) chars=\(e.charactersIgnoringModifiers ?? "")")
            return consume ? nil : e
        }
        for name in [NSWindow.didResignKeyNotification, NSWindow.didBecomeKeyNotification] {
            NotificationCenter.default.addObserver(forName: name, object: w, queue: nil) { n in say("window \(n.name.rawValue)") }
        }
        app.activate(ignoringOtherApps: true)
    case "unreg":
        for case let r? in refs { UnregisterEventHotKey(r) }
        refs = []
    case "pop": PopSymbolicHotKeyMode(token)
    case "front": app.activate(ignoringOtherApps: true); window?.makeKeyAndOrderFront(nil)
    case "consume": consume = p[1] == "1"
    case "say": say(p[1])
    default: say("? \(command)")
    }
}

var done = 0
Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in
    let text = (try? String(contentsOfFile: args[3], encoding: .utf8)) ?? ""
    let lines = text.split(separator: "\n").map(String.init)
    while done < lines.count { let line = lines[done]; done += 1; run(line); if line != "say" { say("done \(done)") } }
}
say("READY")
app.run()
