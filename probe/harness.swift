// Shows the probe page in a WKWebView and prints what it reports.
import AppKit
import WebKit

final class Handler: NSObject, WKScriptMessageHandler {
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        let text = message.body as? String ?? "\(message.body)"
        print(text)
        fflush(stdout)
        if text == "DONE" { exit(0) }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let configuration = WKWebViewConfiguration()
let handler = Handler()
configuration.userContentController.add(handler, name: "probe")
let window = NSWindow(
    contentRect: NSRect(x: 100, y: 100, width: 750, height: 400),
    styleMask: [.titled], backing: .buffered, defer: false)
let webView = WKWebView(frame: window.contentView!.bounds, configuration: configuration)
webView.autoresizingMask = [.width, .height]
window.contentView!.addSubview(webView)
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
let page = URL(fileURLWithPath: CommandLine.arguments[1])
webView.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())
DispatchQueue.main.asyncAfter(deadline: .now() + 600) {
    print("TIMEOUT")
    exit(1)
}
app.run()
