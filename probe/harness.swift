// A probe, not part of the app: does a WKWebView tell real pointer motion
// apart from the mouse events it makes up when content moves under a still
// pointer, and what does a control-click send?
import AppKit
import WebKit

final class Handler: NSObject, WKScriptMessageHandler {
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        print("  page: \(m.body)")
        fflush(stdout)
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let configuration = WKWebViewConfiguration()
let handler = Handler()
configuration.userContentController.add(handler, name: "probe")
final class Panel: NSWindow { override var canBecomeKey: Bool { true } }
let top = 800.0
let window = Panel(contentRect: NSRect(x: 300, y: top - 400, width: 750, height: 400), styleMask: [.borderless], backing: .buffered, defer: false)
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
var last = CGPoint.zero
// Moves the pointer as a mouse does: the event carries how far it went.
func move(_ p: CGPoint) {
    let e = CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)!
    e.setIntegerValueField(.mouseEventDeltaX, value: Int64(p.x - last.x))
    e.setIntegerValueField(.mouseEventDeltaY, value: Int64(p.y - last.y))
    e.post(tap: .cghidEventTap)
    last = p
}
func click(_ p: CGPoint, _ flags: CGEventFlags) {
    for t in [CGEventType.leftMouseDown, .leftMouseUp] {
        let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!
        e.flags = flags
        e.post(tap: .cghidEventTap)
    }
}
func height(_ h: Double) { window.setFrame(NSRect(x: window.frame.minX, y: top - h, width: 750, height: h), display: true) }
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
    await step("1 pointer onto row A03, moving as a mouse does") { let (x, y) = xy(await js("probe.row(3)")); last = screen(x, y - 30); move(screen(x, y - 15)); await pause(0.2); move(screen(x, y)) }
    await step("2 list scrolled 120px by script under the still pointer") { _ = await js("probe.scrollTo(120)") }
    await step("3 rows replaced under the still pointer") { _ = await js("probe.fill('B')") }
    await step("4 pointer moves 6px") { move(CGPoint(x: last.x + 6, y: last.y)) }
    await step("5 window shrinks to the input; pointer moves below it, outside the window") {
        _ = await js("probe.scrollTo(0)"); _ = await js("probe.empty()"); height(60)
        await pause(0.5)
        move(CGPoint(x: last.x, y: NSScreen.screens[0].frame.height - top + 190))
    }
    await step("6 window grows to 400 under the still pointer, rows listed (as typing does)") { height(400); _ = await js("probe.fill('C')") }
    await step("7 hide; pointer moves while hidden; show at 60 high; grow under the pointer") {
        _ = await js("probe.empty()"); window.orderOut(nil); app.hide(nil); height(60)
        await pause(0.5)
        move(CGPoint(x: last.x + 40, y: last.y + 20))
        await pause(0.5)
        app.unhide(nil); window.makeKeyAndOrderFront(nil); app.activate(ignoringOtherApps: true)
        await pause(1)
        say("  shown: \(await js("probe.state()"))")
        height(400); _ = await js("probe.fill('D')")
    }
    await step("8 control-click on row D04") { let (x, y) = xy(await js("probe.row(4)")); let p = screen(x, y); move(p); await pause(0.4); click(p, .maskControl) }
    await step("9 command-click on row D05") { let (x, y) = xy(await js("probe.row(5)")); let p = screen(x, y); move(p); await pause(0.4); click(p, .maskCommand) }
    await step("10 plain click on row D06") { let (x, y) = xy(await js("probe.row(6)")); let p = screen(x, y); move(p); await pause(0.4); click(p, []) }
    say("DONE")
    exit(0)
}
DispatchQueue.main.asyncAfter(deadline: .now() + 300) { say("TIMEOUT"); exit(1) }
app.run()
