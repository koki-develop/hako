// A probe, not for merge (DEV-344).
import AppKit
import WebKit

let variant = CommandLine.arguments[1]
let out = FileHandle(forWritingAtPath: CommandLine.arguments[2])!
func say(_ s: String) {
    out.seekToEndOfFile()
    out.write("[\(variant)] \(s)\n".data(using: .utf8)!)
}
typealias Conn = @convention(c) () -> Int32
typealias Active = @convention(c) (Int32) -> UInt64
typealias Spaces = @convention(c) (Int32, Int32, CFArray) -> CFArray?
let lib = dlopen(nil, RTLD_NOW)
let conn = unsafeBitCast(dlsym(lib, "CGSMainConnectionID"), to: Conn.self)
let active = unsafeBitCast(dlsym(lib, "CGSGetActiveSpace"), to: Active.self)
let spaces = unsafeBitCast(dlsym(lib, "CGSCopySpacesForWindows"), to: Spaces.self)

final class Panel: NSPanel { override var canBecomeKey: Bool { true } }

@MainActor final class Delegate: NSObject, NSApplicationDelegate {
    var window: NSWindow!
    var web: WKWebView!
    var panel: Panel!
    var onActive: (() -> Void)?
    func applicationDidBecomeActive(_ n: Notification) {
        say("became active, space \(active(conn()))")
        let f = onActive
        onActive = nil
        f?()
    }
    func state(_ when: String) {
        let front = NSWorkspace.shared.frontmostApplication?.localizedName ?? "?"
        let mine = spaces(conn(), 7, [window.windowNumber] as CFArray)
        let list = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as! [[String: Any]]
        let layer0 = list.filter { $0[kCGWindowLayer as String] as? Int == 0 }
            .map { $0[kCGWindowOwnerName as String] as? String ?? "?" }
        say("\(when): front=\(front) active=\(NSApp.isActive) visible=\(window.isVisible) key=\(window.isKeyWindow) onActiveSpace=\(window.isOnActiveSpace) activeSpace=\(active(conn())) windowSpaces=\(mine.map { "\($0)" }?.replacingOccurrences(of: "\n", with: "") ?? "nil") onScreen=\(layer0)")
    }
    func make() {
        let c = WKWebViewConfiguration()
        c.preferences.tabFocusesLinks = true
        window = NSWindow(
            contentRect: NSRect(x: 200, y: 300, width: 580, height: 220),
            styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        web = WKWebView(frame: window.contentView!.bounds, configuration: c)
        web.loadHTMLString("<button id=a>a</button><button id=b>b</button><button id=c>c</button>", baseURL: nil)
        window.contentView!.addSubview(web)
        if variant.hasPrefix("D") { window.collectionBehavior = .moveToActiveSpace }
        say("made: spaces \(spaces(conn(), 7, [window.windowNumber] as CFArray).map { "\($0)" }?.replacingOccurrences(of: "\n", with: "") ?? "nil") active \(active(conn()))")
    }
    func order() { window.makeKeyAndOrderFront(nil); window.makeKeyAndOrderFront(nil) }
    func activate() { NSApp.activate(ignoringOtherApps: true) }
    func after(_ s: Double, _ f: @escaping @MainActor () -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + s) { MainActor.assumeIsolated { f() } }
    }
    func applicationDidFinishLaunching(_ n: Notification) {
        panel = Panel(
            contentRect: NSRect(x: 200, y: 300, width: 600, height: 300),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        after(0.5) { self.panel.makeKeyAndOrderFront(nil) }
        after(1.5) {
            self.panel.orderOut(nil)
            if variant.hasPrefix("E") { NSApp.setActivationPolicy(.regular) }
            self.make()
            if !variant.hasPrefix("E") && !variant.hasPrefix("G") { NSApp.setActivationPolicy(.regular) }
            self.after(0.6) { self.show() }
        }
    }
    func show() {
        let early = !variant.hasPrefix("A")
        if early { window.makeFirstResponder(web) }
        switch variant.first! {
        case "B": activate(); order()
        case "C": onActive = { self.order() }; activate()
        case "F": order(); activate(); after(0.5) { self.window.orderFrontRegardless(); self.window.makeKey() }
        case "H": window.orderFrontRegardless(); activate(); window.makeKey()
        case "I": activate()
            after(0.5) { self.order() }
        default: order(); activate()
        }
        if !early { window.makeFirstResponder(web) }
        after(0.3) { self.state("0.3 s") }
        after(3) {
            self.state("3 s")
            self.web.evaluateJavaScript("document.activeElement.tagName+'#'+document.activeElement.id+' ring='+!!document.querySelector(':focus-visible')") { r, e in say("focus: \(r ?? e as Any)") }
        }
        after(4) { NSApp.hide(nil) }
        after(6) {
            self.state("hidden 2 s")
            NSApp.unhide(nil)
            self.order()
            self.activate()
        }
        after(9) {
            self.state("again 3 s")
            NSApp.terminate(nil)
        }
    }
}

MainActor.assumeIsolated {
    let app = NSApplication.shared
    let delegate = Delegate()
    app.delegate = delegate
    app.setActivationPolicy(.accessory)
    withExtendedLifetime(delegate) { app.run() }
}
