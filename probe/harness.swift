// A probe, not part of the app: how a WKWebView treats the pointer over a
// scrolling list whose page keeps the keyboard in its input.
import AppKit
import WebKit

final class Handler: NSObject, WKScriptMessageHandler {
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        print("  page: \(m.body)")
        fflush(stdout)
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let configuration = WKWebViewConfiguration()
let handler = Handler()
configuration.userContentController.add(handler, name: "probe")
let window = NSWindow(contentRect: NSRect(x: 300, y: 300, width: 750, height: 400), styleMask: [.titled], backing: .buffered, defer: false)
let webView = WKWebView(frame: window.contentView!.bounds, configuration: configuration)
webView.autoresizingMask = [.width, .height]
window.contentView!.addSubview(webView)
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
let page = URL(fileURLWithPath: CommandLine.arguments[1])
webView.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())

func say(_ s: String) { print(s); fflush(stdout) }
@MainActor func js(_ s: String) async -> String {
    do { return "\(try await webView.evaluateJavaScript(s) ?? "nil")" } catch { return "jserror \(error)" }
}
@MainActor func pause(_ s: Double) async { try? await Task.sleep(nanoseconds: UInt64(s * 1_000_000_000)) }
func screen(_ x: Double, _ y: Double) -> CGPoint {
    let p = window.convertPoint(toScreen: webView.convert(NSPoint(x: x, y: y), to: nil))
    return CGPoint(x: p.x, y: NSScreen.screens[0].frame.height - p.y)
}
func mouse(_ t: CGEventType, _ p: CGPoint) {
    CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!.post(tap: .cghidEventTap)
}
func wheel(_ px: Int32) {
    CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: px, wheel2: 0, wheel3: 0)!.post(tap: .cghidEventTap)
}
func key(_ code: CGKeyCode) {
    CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: true)!.post(tap: .cghidEventTap)
    CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: false)!.post(tap: .cghidEventTap)
}
@MainActor func xy(_ s: String) -> (Double, Double) {
    let parts = s.trimmingCharacters(in: CharacterSet(charactersIn: "[]")).split(separator: ",").map { Double($0)! }
    return (parts[0], parts[1])
}
@MainActor func step(_ title: String, _ body: () async -> Void) async {
    say("== \(title)")
    await body()
    await pause(1.0)
    say("  state: \(await js("probe.state()"))")
}

Task { @MainActor in
    await pause(3)
    say("AXIsProcessTrusted: \(AXIsProcessTrusted())")
    var p = CGPoint.zero
    await step("start") {}
    await step("1 pointer onto row A03") { let (x, y) = xy(await js("probe.row(3)")); p = screen(x, y); mouse(.mouseMoved, p) }
    await step("2 the same point again (no motion)") { mouse(.mouseMoved, p) }
    await step("3 list scrolled 120px by script under the still pointer (as ctrl+n does)") { _ = await js("probe.scrollTo(120)") }
    await step("4 rows replaced under the still pointer (as typing does)") { _ = await js("probe.fill('B')") }
    await step("5 wheel -200px under the still pointer") { wheel(-200) }
    await step("6 pointer moves 3px") { p.x += 3; mouse(.mouseMoved, p) }
    await step("7 click the row under the pointer") { mouse(.leftMouseDown, p); await pause(0.1); mouse(.leftMouseUp, p) }
    await step("8 type x") { key(7) }
    await step("9 press on row B05, drag to row B08, release") {
        _ = await js("probe.scrollTo(0)")
        await pause(0.5)
        let (x1, y1) = xy(await js("probe.row(5)")); let (_, y2) = xy(await js("probe.row(8)"))
        let a = screen(x1, y1), b = screen(x1, y2)
        mouse(.mouseMoved, a); await pause(0.3); mouse(.leftMouseDown, a); await pause(0.1)
        mouse(.leftMouseDragged, CGPoint(x: a.x, y: (a.y + b.y) / 2)); await pause(0.1)
        mouse(.leftMouseDragged, b); await pause(0.1); mouse(.leftMouseUp, b)
        p = b
    }
    for round in 1...2 {
        await step("10.\(round) drag the scrollbar down 150px from the top of the list (round \(round))") {
            if round == 2 { _ = await js("probe.scrollTo(0)"); await pause(0.3); wheel(-1); await pause(0.2) }
            let l = await js("probe.list()").trimmingCharacters(in: CharacterSet(charactersIn: "[]")).split(separator: ",").map { Double($0)! }
            let a = screen(l[2] - 5, l[1] + 20), b = screen(l[2] - 5, l[1] + 170)
            say("  list rect \(l), pressing at \(a)")
            mouse(.mouseMoved, a); await pause(0.4); mouse(.leftMouseDown, a); await pause(0.1)
            for i in 1...5 { mouse(.leftMouseDragged, CGPoint(x: a.x, y: a.y + (b.y - a.y) * Double(i) / 5)); await pause(0.05) }
            mouse(.leftMouseUp, b)
            p = b
        }
    }
    await step("11 type y after the scrollbar drags") { key(16) }
    // Hiding as Hako does: the page empties itself, the window goes, the app hides.
    for (label, moveWindow, movePointer) in [("same place, pointer still", false, false), ("window moved 300px right, pointer still", true, false), ("same place, pointer moved off the window while hidden", false, true)] {
        await step("12 [\(label)] pointer onto row 2, then hide") {
            _ = await js("probe.scrollTo(0)"); _ = await js("probe.fill('C')"); await pause(0.3)
            let (x, y) = xy(await js("probe.row(2)")); p = screen(x, y); mouse(.mouseMoved, p); await pause(0.5)
            say("  before hiding: \(await js("probe.state()"))")
            _ = await js("probe.empty()")
            window.orderOut(nil); app.hide(nil)
            await pause(1)
            if movePointer { p = CGPoint(x: 20, y: 20); mouse(.mouseMoved, p) }
            if moveWindow { var f = window.frame; f.origin.x += 300; window.setFrame(f, display: false) }
        }
        await step("12 [\(label)] show again, input alone") {
            app.unhide(nil); window.makeKeyAndOrderFront(nil); app.activate(ignoringOtherApps: true)
        }
        await step("12 [\(label)] rows listed again (as typing does)") { _ = await js("probe.fill('D')") }
        if moveWindow { var f = window.frame; f.origin.x -= 300; window.setFrame(f, display: false) }
    }
    say("DONE")
    exit(0)
}
DispatchQueue.main.asyncAfter(deadline: .now() + 300) { say("TIMEOUT"); exit(1) }
app.run()
