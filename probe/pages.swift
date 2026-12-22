// A probe, not for merge (DEV-344): the designs of the settings window in the WebKit and the windows of macOS.
import AppKit
import WebKit

let folder = URL(fileURLWithPath: CommandLine.arguments[1])
let out = CommandLine.arguments[2]
let mode = CommandLine.arguments[3]
let app = NSApplication.shared
app.setActivationPolicy(.regular)
@MainActor func pause(_ s: Double) async { try? await Task.sleep(nanoseconds: UInt64(s * 1e9)) }
@MainActor func load(_ view: WKWebView, _ name: String) async {
    view.loadFileURL(folder.appending(path: "\(name).html"), allowingReadAccessTo: folder)
    await pause(1.5)
}
@MainActor func board(_ name: String, _ w: Double, _ h: Double) async throws {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: w, height: h), styleMask: [.borderless], backing: .buffered, defer: false)
    let view = WKWebView(frame: window.contentView!.bounds)
    window.contentView!.addSubview(view)
    window.orderFront(nil)
    await load(view, name)
    let image = try await view.takeSnapshot(configuration: nil)
    try NSBitmapImageRep(data: image.tiffRepresentation!)!.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(out)/\(name).png"))
    let size = try await view.evaluateJavaScript("[document.documentElement.scrollWidth, document.documentElement.scrollHeight].join()")
    print("frame \(name) scroll \(size) of \(w),\(h)")
    window.orderOut(nil)
}
@MainActor func window(_ kind: String, _ name: String, _ width: Double) async throws {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: width, height: 400), styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.title = kind == "A" && name.contains("grow") ? "ウインドウ操作" : "Hako の設定"
    let box = window.contentView!
    if kind != "A" {
        window.styleMask.insert(.fullSizeContentView)
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.titlebarSeparatorStyle = .none
    }
    if kind == "B" {
        let side = NSVisualEffectView(frame: box.bounds)
        side.material = .sidebar
        side.autoresizingMask = [.width, .height]
        box.addSubview(side)
    }
    if kind == "C" {
        window.isOpaque = false
        window.backgroundColor = .clear
        let glass = NSGlassEffectView(frame: box.bounds)
        glass.cornerRadius = 16
        glass.tintColor = (mode == "dark" ? NSColor.black : NSColor.white).withAlphaComponent(0.85)
        glass.autoresizingMask = [.width, .height]
        box.addSubview(glass)
    }
    let view = WKWebView(frame: box.bounds)
    view.setValue(false, forKey: "drawsBackground")
    view.autoresizingMask = [.width, .height]
    box.addSubview(view)
    window.standardWindowButton(.miniaturizeButton)?.isEnabled = false
    window.standardWindowButton(.zoomButton)?.isEnabled = false
    await load(view, name)
    let height = try await view.evaluateJavaScript("document.body.firstElementChild.offsetHeight") as! Double
    window.setContentSize(NSSize(width: width, height: height))
    window.center()
    window.makeKeyAndOrderFront(nil)
    app.activate(ignoringOtherApps: true)
    await pause(1)
    let f = window.frame
    let top = NSScreen.main!.frame.height - f.maxY
    print("frame \(name) \(f)")
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    p.arguments = ["-x", "-R", "\(Int(f.minX) - 40),\(Int(top) - 30),\(Int(f.width) + 80),\(Int(f.height) + 80)", "\(out)/\(name).png"]
    try p.run(); p.waitUntilExit()
    window.orderOut(nil)
}
Task { @MainActor in
    await pause(2)
    do {
        for line in try String(contentsOf: folder.appending(path: "manifest.txt"), encoding: .utf8).split(separator: "\n") {
            let f = line.split(separator: " ").map(String.init)
            if f[0] == "board" { if mode == "light" { try await board(f[1], Double(f[2])!, Double(f[3])!) } }
            else if f[3] == mode { try await window(f[0], f[1], Double(f[2])!) }
        }
    } catch { print("error \(error)") }
    exit(0)
}
app.run()
