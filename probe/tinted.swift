// A probe, not for merge (DEV-376): what a running process gets for the icon
// of an app with its own .icns right after the Tinted style is chosen.
import AppKit
import ApplicationServices
import Foundation

setvbuf(stdout, nil, _IOLBF, 0)
func say(_ s: String) { print(s); fflush(stdout) }
let t0 = Date()
func now() -> String { String(format: "%6.2fs", Date().timeIntervalSince(t0)) }

let side = 56
let worker = DispatchQueue(label: "icons")

func sh(_ command: String) -> String {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/bin/bash")
    p.arguments = ["-c", command]
    let out = Pipe()
    p.standardOutput = out
    p.standardError = out
    try? p.run()
    p.waitUntilExit()
    return String(data: out.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8)?
        .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
}

// MARK: - the test app

func magentaPNG(_ pixels: Int, _ url: URL) {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSColor(deviceRed: 1, green: 0, blue: 1, alpha: 1).setFill()
    NSRect(x: 0, y: 0, width: pixels, height: pixels).fill()
    NSGraphicsContext.restoreGraphicsState()
    try! rep.representation(using: .png, properties: [:])!.write(to: url)
}

let app = FileManager.default.homeDirectoryForCurrentUser.appending(path: "Applications/HakoProbe01.app")
func makeApp() {
    let contents = app.appending(path: "Contents")
    let resources = contents.appending(path: "Resources")
    try? FileManager.default.createDirectory(at: resources, withIntermediateDirectories: true)
    try? FileManager.default.createDirectory(at: contents.appending(path: "MacOS"), withIntermediateDirectories: true)
    let iconset = URL(fileURLWithPath: NSTemporaryDirectory()).appending(path: "probe.iconset")
    try? FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
    for p in [16, 32, 128, 256, 512] {
        magentaPNG(p, iconset.appending(path: "icon_\(p)x\(p).png"))
        magentaPNG(p * 2, iconset.appending(path: "icon_\(p)x\(p)@2x.png"))
    }
    say(sh("/usr/bin/iconutil -c icns '\(iconset.path)' -o '\(resources.appending(path: "icon.icns").path)' && echo icns"))
    let plist = """
        <?xml version="1.0" encoding="UTF-8"?>
        <plist version="1.0"><dict>
        <key>CFBundleExecutable</key><string>run</string>
        <key>CFBundleIdentifier</key><string>com.example.HakoProbe01</string>
        <key>CFBundleName</key><string>HakoProbe01</string>
        <key>CFBundlePackageType</key><string>APPL</string>
        <key>CFBundleIconFile</key><string>icon</string>
        </dict></plist>
        """
    try! plist.write(to: contents.appending(path: "Info.plist"), atomically: true, encoding: .utf8)
    try! "#!/bin/sh\n".write(to: contents.appending(path: "MacOS/run"), atomically: true, encoding: .utf8)
    _ = sh("chmod +x '\(contents.appending(path: "MacOS/run").path)'")
}

// MARK: - drawing as Hako does

/// How long the icon took, how much of it is opaque, how many pixels are
/// magenta, and its mean colour.
func look(_ path: String) -> String {
    worker.sync {
        autoreleasepool {
            let start = Date()
            let icon = NSWorkspace.shared.icon(forFile: path)
            let rep = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
                samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                bytesPerRow: side * 4, bitsPerPixel: 32)!
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
            NSAppearance(named: .aqua)!.performAsCurrentDrawingAppearance {
                icon.draw(in: NSRect(x: 0, y: 0, width: side, height: side), from: .zero, operation: .copy, fraction: 1)
            }
            NSGraphicsContext.restoreGraphicsState()
            let ms = Date().timeIntervalSince(start) * 1000
            let b = UnsafeBufferPointer(start: rep.bitmapData!, count: side * side * 4)
            var opaque = 0, magenta = 0
            var sum = [0.0, 0.0, 0.0]
            for i in stride(from: 0, to: b.count, by: 4) {
                if b[i + 3] > 128 { opaque += 1 }
                if b[i] > 200 && b[i + 1] < 60 && b[i + 2] > 200 { magenta += 1 }
                for c in 0..<3 { sum[c] += Double(b[i + c]) }
            }
            let n = Double(side * side) * 255
            return String(format: "%5.0f ms opaque %4d magenta %4d mean %.2f %.2f %.2f",
                          ms, opaque, magenta, sum[0] / n, sum[1] / n, sum[2] / n)
        }
    }
}

// MARK: - System Settings

func attr(_ e: AXUIElement, _ a: String) -> AnyObject? {
    var v: AnyObject?
    AXUIElementCopyAttributeValue(e, a as CFString, &v)
    return v
}

func group() -> AXUIElement? {
    guard let s = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.systempreferences").first
    else { return nil }
    var queue = [AXUIElementCreateApplication(s.processIdentifier)]
    var looked = 0
    while !queue.isEmpty, looked < 5000 {
        let e = queue.removeFirst()
        looked += 1
        if attr(e, "AXRole") as? String == "AXStaticText", attr(e, "AXValue") as? String == "Icon & widget style" {
            return (attr(e, "AXParent") as! AXUIElement)
        }
        queue += (attr(e, "AXChildren") as? [AXUIElement]) ?? []
    }
    return nil
}

func press(_ name: String, role: String) {
    guard let g = group() else { say("no group"); return }
    var all = (attr(g, "AXChildren") as? [AXUIElement]) ?? []
    for e in all where attr(e, "AXRole") as? String == "AXRadioGroup" {
        all += (attr(e, "AXChildren") as? [AXUIElement]) ?? []
    }
    guard let e = all.first(where: { attr($0, "AXRole") as? String == role && attr($0, "AXDescription") as? String == name })
    else { say("no \(name)"); return }
    say("[\(now())] press \(name): \(AXUIElementPerformAction(e, kAXPressAction as CFString).rawValue)")
}

// MARK: - the run

func watch(_ seconds: Double, every: Double) {
    let end = Date().addingTimeInterval(seconds)
    while Date() < end {
        say("[\(now())] test app: \(look(app.path))")
        Thread.sleep(forTimeInterval: every)
    }
}

func drive() {
    makeApp()
    DispatchQueue.main.sync {
        NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSNotification.Name("NSWorkspaceIconAppearanceConfigurationDidChangeNotification"),
            object: nil, queue: .main
        ) { _ in say("[\(now())] icon notification") }
    }
    say("[\(now())] before: \(look(app.path))")
    say(sh("open 'x-apple.systempreferences:com.apple.Appearance-Settings.extension'; sleep 8; echo opened"))
    say("[\(now())] after opening: \(look(app.path))")
    say("== Tinted, watching the test app alone")
    press("Tinted", role: "AXButton")
    Thread.sleep(forTimeInterval: 0.3)
    press("Light", role: "AXRadioButton")
    watch(40, every: 0.25)
    say("== Default")
    press("Default", role: "AXButton")
    watch(5, every: 0.5)
    say("== Tinted again, making every app first as Hako does after a rebuild")
    press("Tinted", role: "AXButton")
    Thread.sleep(forTimeInterval: 0.5)
    let apps = (sh("ls -d /Applications/*.app /System/Applications/*.app /System/Applications/Utilities/*.app 2>/dev/null")
        .split(separator: "\n").map(String.init)) + [app.path]
    let start = Date()
    var slow: [String] = []
    for path in apps {
        let r = look(path)
        if let ms = Double(r.prefix(5).trimmingCharacters(in: .whitespaces)), ms > 200 { slow.append("\(path) \(r)") }
    }
    say(String(format: "[\(now())] made %d apps in %.1f s", apps.count, Date().timeIntervalSince(start)))
    for s in slow { say("   slow: \(s)") }
    watch(20, every: 0.5)
    press("Default", role: "AXButton")
    Thread.sleep(forTimeInterval: 2)
    try? FileManager.default.removeItem(at: app)
    say("done")
    exit(0)
}

let application = NSApplication.shared
application.setActivationPolicy(.accessory)
Thread.detachNewThread(drive)
application.run()
