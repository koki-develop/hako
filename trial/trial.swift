import AppKit
import WebKit

final class Trial: NSObject, WKNavigationDelegate {
  let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 900))
  let window = NSWindow(contentRect: NSRect(x: 50, y: 50, width: 460, height: 900), styleMask: [.titled], backing: .buffered, defer: false)
  func start() {
    window.contentView = web
    window.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
    web.navigationDelegate = self
    let file = URL(fileURLWithPath: "trial/trial.html")
    web.loadFileURL(file, allowingReadAccessTo: file.deletingLastPathComponent())
  }
  var isDemo = false
  func picture(_ name: String) async throws {
    let image = try await web.takeSnapshot(configuration: nil)
    let text = NSBitmapImageRep(data: image.tiffRepresentation!)!.representation(using: .png, properties: [:])!.base64EncodedString()
    var at = text.startIndex
    while at < text.endIndex {
      let end = text.index(at, offsetBy: 4000, limitedBy: text.endIndex) ?? text.endIndex
      print("B\(name) \(text[at..<end])"); at = end
    }
  }
  func demo() async {
    do {
      isDemo = true
      window.setContentSize(NSSize(width: 760, height: 600))
      let file = URL(fileURLWithPath: "trial/demo.html")
      web.loadFileURL(file, allowingReadAccessTo: file.deletingLastPathComponent())
      try await Task.sleep(for: .seconds(2))
      print("STILL", try await web.evaluateJavaScript("String(matchMedia('(prefers-reduced-motion: reduce)').matches)") as! String)
      for where_ in ["false", "true"] {
        let r = try await web.callAsyncJavaScript("window.where=\(where_); return await play(undefined, 'fast', 'x\(where_)')", contentWorld: .page)
        print("PLAY", where_, r as! String)
      }
      for (kind, text) in [("para", "日本語の文章が続いていく、English too. "), ("code", "const a = call(b, c); // 説明の文\\n"), ("table", "| `cargo test` | 説明の文 |\\n")] {
        let head = kind == "code" ? "```\\n" : kind == "table" ? "| a | b |\\n| - | - |\\n" : ""
        let r = try await web.callAsyncJavaScript("return await burst('\(head)'+'\(text)'.repeat(125),'\(kind)')", contentWorld: .page)
        print("BURST", kind, r as! String)
      }
      _ = try await web.evaluateJavaScript("window.where=false; play(undefined, 'fast', 'y'); 1")
      for name in ["demo0", "demo1", "demo2", "demo3"] { try await Task.sleep(for: .milliseconds(1700)); try await picture(name) }
    } catch { print("FAILED \(error)") }
  }
  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    if isDemo { return }
    Task { @MainActor in
      do {
        try await Task.sleep(for: .seconds(2))
        print("AGENT", try await web.evaluateJavaScript("navigator.userAgent + ' ' + devicePixelRatio + ' ' + document.visibilityState") as! String)
        print("RESULT", try await web.evaluateJavaScript("result()") as! String)
        print("BOXES", try await web.evaluateJavaScript("boxes()") as! String)
        for _ in 0..<2 { for kind in ["para", "code", "table"] { for on in ["false", "true"] {
          let r = try await web.callAsyncJavaScript("return await perf('\(kind)', \(on))", contentWorld: .page)
          print("PERF", r as! String)
        } } }
        let height = try await web.evaluateJavaScript("document.documentElement.scrollHeight") as! Double
        window.setContentSize(NSSize(width: 460, height: height)); web.frame.size.height = height
        try await Task.sleep(for: .seconds(1))
        for width in [460, 920] {
          let how = WKSnapshotConfiguration(); how.rect = NSRect(x: 0, y: 0, width: 460, height: height)
          how.snapshotWidth = NSNumber(value: width)
          let image = try await web.takeSnapshot(configuration: how)
          let png = NSBitmapImageRep(data: image.tiffRepresentation!)!.representation(using: .png, properties: [:])!
          let text = png.base64EncodedString()
          print("PNG \(width) \(image.size) \(text.count)")
          var at = text.startIndex
          while at < text.endIndex {
            let end = text.index(at, offsetBy: 4000, limitedBy: text.endIndex) ?? text.endIndex
            print("B\(width) \(text[at..<end])"); at = end
          }
        }
      } catch { print("FAILED \(error)") }
      await demo()
      exit(0)
    }
  }
}
setbuf(stdout, nil)
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let trial = Trial()
trial.start()
DispatchQueue.main.asyncAfter(deadline: .now() + 240) { print("TIMED OUT"); exit(1) }
app.run()
