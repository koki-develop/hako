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

// serve <log> <command>...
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
var window: NSWindow?
for command in args.dropFirst(3) {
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
        let token = PushSymbolicHotKeyMode(OptionBits(p[1])!)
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
        let consume = p.count > 1 && p[1] == "consume"
        NSEvent.addLocalMonitorForEvents(matching: [.keyDown]) { e in
            say("monitor code=\(e.keyCode) mods=\(String(e.modifierFlags.rawValue, radix: 16)) chars=\(e.charactersIgnoringModifiers ?? "")")
            return consume ? nil : e
        }
        for name in [NSWindow.didResignKeyNotification, NSWindow.didBecomeKeyNotification] {
            NotificationCenter.default.addObserver(forName: name, object: w, queue: nil) { n in say("window \(n.name.rawValue)") }
        }
        app.activate(ignoringOtherApps: true)
    default: say("? \(command)")
    }
}
say("READY")
app.run()
