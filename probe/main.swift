// A probe, not for merge: how smoothly the pages move in WebKit, before the change and with it.
import AppKit
import WebKit

setvbuf(stdout, nil, _IOLBF, 0)
let args = Array(CommandLine.arguments.dropFirst())
let page = args[1]

final class Delegate: NSObject, WKNavigationDelegate {
  var loaded: CheckedContinuation<Void, Never>?
  func webView(_: WKWebView, didFinish _: WKNavigation!) { loaded?.resume(); loaded = nil }
}

@MainActor func pid(_ view: WKWebView) -> Int32 { view.value(forKey: "_webProcessIdentifier") as? Int32 ?? 0 }
func cpu(_ pid: Int32) -> Double {
  var info = rusage_info_v4()
  let ok = withUnsafeMutablePointer(to: &info) {
    $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(pid, RUSAGE_INFO_V4, $0) }
  }
  var base = mach_timebase_info_data_t(); mach_timebase_info(&base)
  return ok == 0 ? Double(info.ri_user_time + info.ri_system_time) * Double(base.numer) / Double(base.denom) / 1e6 : -1
}

@MainActor func main() async {
  let isLauncher = page.contains("launcher")
  let size = isLauncher ? NSSize(width: 750, height: 460) : NSSize(width: 960, height: 640)
  let window = NSWindow(contentRect: NSRect(origin: NSPoint(x: 20, y: 60), size: size), styleMask: [.titled], backing: .buffered, defer: false)
  let view = WKWebView(frame: NSRect(origin: .zero, size: size))
  let delegate = Delegate()
  view.navigationDelegate = delegate
  window.contentView = view
  window.level = .floating
  window.makeKeyAndOrderFront(nil)
  NSApp.activate(ignoringOtherApps: true)
  let html = try! String(contentsOfFile: page, encoding: .utf8)
  await withCheckedContinuation { delegate.loaded = $0; view.loadHTMLString(html, baseURL: URL(string: "https://hako.test")) }
  try? await Task.sleep(for: .seconds(2))
  do {
    if args[0] == "bench" {
      let web = pid(view), before = cpu(web)
      let out = try await view.callAsyncJavaScript("return await bench(name)", arguments: ["name": isLauncher ? "launcher" : "bots"], contentWorld: .page) as? String ?? "?"
      let used = cpu(web) - before
      let rows = (try? JSONSerialization.jsonObject(with: Data(out.utf8)) as? [Any]) ?? [out]
      for row in rows { print((try? JSONSerialization.data(withJSONObject: row, options: [.sortedKeys, .fragmentsAllowed])).flatMap { String(data: $0, encoding: .utf8) } ?? "\(row)") }
      print("cpu of the page: \(Int(used)) ms")
    } else {
      // Thirty times slower, to see it.
      let what = args[2]
      _ = try await view.callAsyncJavaScript("const s=document.createElement('style');s.textContent=':root{--comes:6000ms!important;--goes:3600ms!important}';document.head.append(s);\(what);await new Promise(r=>setTimeout(r,300))", contentWorld: .page)
      for at in [0.02, 0.15, 0.4, 1] {
        _ = try await view.callAsyncJavaScript("for(const a of document.getAnimations()){if(a.effect?.target?.closest?.('.bot-mark,.spinner'))continue;a.pause();a.currentTime=a.effect.getComputedTiming().endTime*at-1}await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))", arguments: ["at": at], contentWorld: .page)
        let image = try await view.takeSnapshot(configuration: nil)
        let rep = NSBitmapImageRep(data: image.tiffRepresentation!)!
        let jpg = rep.representation(using: .jpeg, properties: [.compressionFactor: 0.3])!
        print("=== picture \(args[3])-\(at) \(jpg.base64EncodedString())")
      }
      let state = try await view.callAsyncJavaScript("return [...document.querySelectorAll('.code,.offers,.actions')].slice(-1).map(e=>e.className+' '+e.offsetHeight+' '+getComputedStyle(e).marginBottom+' '+getComputedStyle(e).clipPath).join()", contentWorld: .page)
      print("state \(state ?? "?")")
    }
  } catch { print("error: \(error)") }
  exit(0)
}
let app = NSApplication.shared
app.setActivationPolicy(.regular)
Task { @MainActor in await main() }
app.run()
