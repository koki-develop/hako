// A probe, not for merge: what a WKWebView shows in the first frames after its
// window comes back, depending on when the page changed.
import AppKit
import WebKit

let page = """
<!doctype html><html><head><style>
html,body{margin:0;height:100%}
body.dirty{background:#ff00ff}
body.fresh{background:#ffffff}
</style></head><body class="fresh"><script>
function reset(){document.body.className='fresh'}
function dirty(){document.body.className='dirty'}
function paintThen(){requestAnimationFrame(()=>requestAnimationFrame(()=>webkit.messageHandlers.probe.postMessage('painted')))}
function resetThenPaint(){reset();requestAnimationFrame(()=>requestAnimationFrame(()=>webkit.messageHandlers.probe.postMessage('painted')))}
</script></body></html>
"""

final class Handler: NSObject, WKScriptMessageHandler {
    var painted: (() -> Void)?
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        painted?(); painted = nil
    }
}

func log(_ s: String) {
    let t = String(format: "%.3f", Date().timeIntervalSince1970)
    print("\(t) \(s)"); fflush(stdout)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let handler = Handler()
let configuration = WKWebViewConfiguration()
configuration.userContentController.add(handler, name: "probe")
let screen = NSScreen.main!.frame
let size = NSSize(width: 800, height: 500)
let window = NSWindow(
    contentRect: NSRect(x: screen.midX - size.width / 2, y: screen.midY - size.height / 2,
                        width: size.width, height: size.height),
    styleMask: [.borderless], backing: .buffered, defer: false)
let webView = WKWebView(frame: window.contentView!.bounds, configuration: configuration)
webView.autoresizingMask = [.width, .height]
window.contentView!.addSubview(webView)
log("screen \(screen) backing \(NSScreen.main!.backingScaleFactor)")

func js(_ s: String, _ done: @escaping () -> Void = {}) {
    webView.evaluateJavaScript(s) { _, e in
        if let e { log("js error \(e)") }
        done()
    }
}
func after(_ s: Double, _ f: @escaping () -> Void) { DispatchQueue.main.asyncAfter(deadline: .now() + s, execute: f) }

func show() {
    log("show")
    app.unhide(nil)
    window.makeKeyAndOrderFront(nil)
    app.activate(ignoringOtherApps: true)
}
func hide(_ mode: String) {
    window.orderOut(nil)
    if mode == "app" { app.hide(nil) }
}

// Each trial: dirty and visible, hide, wait, show the way the variant says,
// keep it shown, then hide and pause so the video shows a gap.
func trial(_ variant: String, _ mode: String, _ hidden: Double, _ next: @escaping () -> Void) {
    window.alphaValue = 1
    show()
    js("dirty()")
    after(1.0) {
        log("hide \(variant) \(mode) \(hidden)")
        hide(mode)
        if variant == "B" || variant == "F" { js("reset()") { log("reset done \(variant)") } }
        after(hidden) {
            func shown() {
                log("shown \(variant) \(mode) \(hidden)")
                after(1.0) { hide("app"); after(1.0, next) }
            }
            switch variant {
            case "A":
                show(); js("reset()") { log("reset done A") }; shown()
            case "B":
                show(); shown()
            case "C":
                js("reset()") { after(0.1) { show(); shown() } }
            case "D", "F":
                window.alphaValue = 0
                var done = false
                let reveal = { (how: String) in
                    if done { return }
                    done = true
                    log("reveal \(how)")
                    window.alphaValue = 1
                    shown()
                }
                handler.painted = { reveal("painted") }
                show()
                js(variant == "D" ? "resetThenPaint()" : "paintThen()")
                after(0.5) { reveal("timeout") }
            default: fatalError()
            }
        }
    }
}

var plan: [(String, String, Double)] = []
for mode in ["app", "window"] {
    for variant in ["A", "B", "C", "D", "F"] {
        for _ in 0..<3 { plan.append((variant, mode, 1.5)) }
    }
}
plan.append(("B", "app", 10)); plan.append(("B", "window", 10))
plan.append(("A", "app", 10))

func run(_ i: Int) {
    if i == plan.count { log("DONE"); exit(0) }
    let (v, m, h) = plan[i]
    trial(v, m, h) { run(i + 1) }
}

webView.loadHTMLString(page, baseURL: nil)
after(3) { log("start"); run(0) }
after(600) { log("TIMEOUT"); exit(1) }
app.run()
