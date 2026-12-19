// A throwaway probe for DEV-348, not for merge: asks a real Mac what icon
// NSWorkspace gives an app, how long turning one into a PNG takes, and
// whether the runner can take a screenshot.
//
// usage: probe-icons <folder for what it writes>
import AppKit
import CryptoKit
import UniformTypeIdentifiers

let out = URL(fileURLWithPath: CommandLine.arguments[1])
try! FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)

func sha(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined().prefix(12).description
}

/// Draws the image into a bitmap of `pixels` and encodes it as PNG.
func render(_ image: NSImage, _ pixels: Int) -> Data? {
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)
    else { return nil }
    rep.size = NSSize(width: pixels, height: pixels)
    guard let context = NSGraphicsContext(bitmapImageRep: rep) else { return nil }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    context.imageInterpolation = .high
    image.draw(
        in: NSRect(x: 0, y: 0, width: pixels, height: pixels), from: .zero, operation: .copy,
        fraction: 1)
    context.flushGraphics()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

/// The other way: let the image pick a representation for the size.
func renderCG(_ image: NSImage, _ pixels: Int) -> (Data?, Int, Int) {
    var rect = NSRect(x: 0, y: 0, width: pixels, height: pixels)
    guard let cg = image.cgImage(forProposedRect: &rect, context: nil, hints: nil) else {
        return (nil, 0, 0)
    }
    let rep = NSBitmapImageRep(cgImage: cg)
    return (rep.representation(using: .png, properties: [:]), cg.width, cg.height)
}

func centre(_ png: Data) -> String {
    guard let rep = NSBitmapImageRep(data: png),
        let color = rep.colorAt(x: rep.pixelsWide / 2, y: rep.pixelsHigh / 2)
    else { return "?" }
    return String(
        format: "%dx%d centre rgba(%.0f,%.0f,%.0f,%.2f)", rep.pixelsWide, rep.pixelsHigh,
        color.redComponent * 255, color.greenComponent * 255, color.blueComponent * 255,
        color.alphaComponent)
}

func describe(_ label: String, _ image: NSImage, save: String? = nil) -> String? {
    let reps = image.representations.map { "\(type(of: $0)) \($0.pixelsWide)x\($0.pixelsHigh)" }
    print("[\(label)] size \(image.size) valid \(image.isValid) reps \(reps.count): \(reps.prefix(12))")
    guard let png = render(image, 56) else {
        print("[\(label)] render failed")
        return nil
    }
    let (cgPng, w, h) = renderCG(image, 56)
    print("[\(label)] draw: \(png.count) bytes sha \(sha(png)) \(centre(png))")
    print("[\(label)] cgImage: \(cgPng?.count ?? -1) bytes \(w)x\(h)")
    if let save { try! png.write(to: out.appendingPathComponent(save)) }
    if let save, let big = render(image, 256) {
        try! big.write(to: out.appendingPathComponent("256-" + save))
    }
    return sha(png)
}

func makeApp(_ path: String, plist: Bool, executable: Bool, extra: String = "") {
    let fm = FileManager.default
    try? fm.removeItem(atPath: path)
    try! fm.createDirectory(atPath: path + "/Contents/MacOS", withIntermediateDirectories: true)
    try! fm.createDirectory(atPath: path + "/Contents/Resources", withIntermediateDirectories: true)
    let name = URL(fileURLWithPath: path).deletingPathExtension().lastPathComponent
    if plist {
        let text = """
            <?xml version="1.0" encoding="UTF-8"?>
            <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
            <plist version="1.0">
            <dict>
            	<key>CFBundleExecutable</key>
            	<string>run</string>
            	<key>CFBundleIdentifier</key>
            	<string>com.example.\(name)</string>
            	<key>CFBundleName</key>
            	<string>\(name)</string>
            	<key>CFBundlePackageType</key>
            	<string>APPL</string>
            \(extra)
            </dict>
            </plist>
            """
        try! text.write(toFile: path + "/Contents/Info.plist", atomically: true, encoding: .utf8)
    }
    if executable {
        try! "#!/bin/sh\ntrue\n".write(
            toFile: path + "/Contents/MacOS/run", atomically: true, encoding: .utf8)
        try! fm.setAttributes([.posixPermissions: 0o755], ofItemAtPath: path + "/Contents/MacOS/run")
    }
}

func solidPNG(_ pixels: Int) -> Data {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    let context = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    NSColor(deviceRed: 1, green: 0, blue: 1, alpha: 1).setFill()
    NSRect(x: 0, y: 0, width: pixels, height: pixels).fill()
    context.flushGraphics()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let workspace = NSWorkspace.shared
let tmp = NSTemporaryDirectory() + "hako-probe"
let home = NSHomeDirectory()
try? FileManager.default.createDirectory(atPath: home + "/Applications", withIntermediateDirectories: true)

print("== 1. what an app without an icon gets")
makeApp(tmp + "/NoIconTmp.app", plist: true, executable: true)
makeApp(home + "/Applications/NoIconHome.app", plist: true, executable: true)
makeApp(tmp + "/BareFolder.app", plist: false, executable: false)
makeApp(tmp + "/MissingIconFile.app", plist: true, executable: true, extra: "<key>CFBundleIconFile</key><string>nope</string>")

var shas: [String: String] = [:]
shas["no icon, tmp"] = describe("no icon, tmp", workspace.icon(forFile: tmp + "/NoIconTmp.app"), save: "noicon-tmp.png")
shas["no icon, ~/Applications"] = describe("no icon, ~/Applications", workspace.icon(forFile: home + "/Applications/NoIconHome.app"), save: "noicon-home.png")
shas["bare folder.app"] = describe("bare folder.app", workspace.icon(forFile: tmp + "/BareFolder.app"), save: "bare.png")
shas["names a missing icon file"] = describe("names a missing icon file", workspace.icon(forFile: tmp + "/MissingIconFile.app"), save: "missing-icon-file.png")
shas["path that does not exist"] = describe("path that does not exist", workspace.icon(forFile: tmp + "/Nope.app"), save: "nonexistent.png")
shas["generic: UTType.applicationBundle"] = describe("generic: UTType.applicationBundle", workspace.icon(for: .applicationBundle), save: "generic-bundle.png")
shas["generic: UTType.application"] = describe("generic: UTType.application", workspace.icon(for: .application))
shas["generic: UTType.data"] = describe("generic: UTType.data", workspace.icon(for: .data), save: "generic-document.png")
shas["generic: UTType.folder"] = describe("generic: UTType.folder", workspace.icon(for: .folder), save: "generic-folder.png")
shas["TextEdit"] = describe("TextEdit", workspace.icon(forFile: "/System/Applications/TextEdit.app"), save: "textedit.png")
shas["Finder"] = describe("Finder", workspace.icon(forFile: "/System/Library/CoreServices/Finder.app"), save: "finder.png")
shas["Safari"] = describe("Safari", workspace.icon(forFile: "/Applications/Safari.app"), save: "safari.png")
print("-- same picture?")
for (label, value) in shas.sorted(by: { $0.key < $1.key }) { print("  \(value)  \(label)") }

print("== 2. an app with an icon of one colour")
let colourApp = home + "/Applications/ColourIcon.app"
makeApp(colourApp, plist: true, executable: true, extra: "<key>CFBundleIconFile</key><string>icon</string>")
let iconset = tmp + "/icon.iconset"
try? FileManager.default.removeItem(atPath: iconset)
try! FileManager.default.createDirectory(atPath: iconset, withIntermediateDirectories: true)
for (points, scale) in [(16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2), (512, 1), (512, 2)] {
    let name = "icon_\(points)x\(points)\(scale == 2 ? "@2x" : "").png"
    try! solidPNG(points * scale).write(to: URL(fileURLWithPath: iconset + "/" + name))
}
let iconutil = Process()
iconutil.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
iconutil.arguments = ["-c", "icns", iconset, "-o", colourApp + "/Contents/Resources/icon.icns"]
try! iconutil.run()
iconutil.waitUntilExit()
print("iconutil exit \(iconutil.terminationStatus)")
_ = describe("one colour", workspace.icon(forFile: colourApp), save: "colour.png")
if let png = render(workspace.icon(forFile: colourApp), 56), let rep = NSBitmapImageRep(data: png) {
    var magenta = 0
    for y in 0..<rep.pixelsHigh {
        for x in 0..<rep.pixelsWide {
            if let c = rep.colorAt(x: x, y: y), c.redComponent > 0.8, c.greenComponent < 0.3, c.blueComponent > 0.8, c.alphaComponent > 0.9 {
                magenta += 1
            }
        }
    }
    print("[one colour] magenta pixels in 56x56: \(magenta) of \(rep.pixelsHigh * rep.pixelsWide)")
}

print("== 3. how long every app takes")
func bundles(in folder: String) -> [String] {
    let fm = FileManager.default
    var found: [String] = []
    for name in (try? fm.contentsOfDirectory(atPath: folder)) ?? [] {
        let path = folder + "/" + name
        var isDir: ObjCBool = false
        guard fm.fileExists(atPath: path, isDirectory: &isDir), isDir.boolValue else { continue }
        if name.hasSuffix(".app") {
            found.append(path)
        } else {
            for inner in (try? fm.contentsOfDirectory(atPath: path)) ?? [] where inner.hasSuffix(".app") {
                found.append(path + "/" + inner)
            }
        }
    }
    return found
}
var apps = bundles(in: "/Applications") + bundles(in: "/System/Applications") + bundles(in: home + "/Applications")
    + bundles(in: "/System/Library/CoreServices/Applications") + ["/System/Library/CoreServices/Finder.app"]
apps.sort()
print("apps: \(apps.count)")

func ms(_ block: () -> Void) -> Double {
    let start = DispatchTime.now().uptimeNanoseconds
    block()
    return Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000
}
func stats(_ label: String, _ values: [Double]) {
    let sorted = values.sorted()
    let total = sorted.reduce(0, +)
    print(String(
        format: "  %@: total %.1f, median %.2f, p95 %.2f, max %.2f", label, total,
        sorted[sorted.count / 2], sorted[Int(Double(sorted.count) * 0.95)], sorted.last!))
}

func pass(_ label: String, pixels: Int) {
    var icon: [Double] = []
    var draw: [Double] = []
    var bytes: [Double] = []
    var failed = 0
    var slowest: [(Double, String)] = []
    for app in apps {
        autoreleasepool {
            var image: NSImage!
            let a = ms { image = workspace.icon(forFile: app) }
            var png: Data?
            let b = ms { png = render(image, pixels) }
            icon.append(a)
            draw.append(b)
            slowest.append((a + b, app))
            if let png { bytes.append(Double(png.count)) } else { failed += 1 }
        }
    }
    print("\(label) (\(pixels) px, main thread: \(Thread.isMainThread), failed: \(failed))")
    stats("icon(forFile:) ms", icon)
    stats("draw and encode ms", draw)
    stats("png bytes", bytes)
    print("  slowest: \(slowest.sorted { $0.0 > $1.0 }.prefix(3).map { String(format: "%.1f ms %@", $0.0, $0.1) })")
}

let done = DispatchSemaphore(value: 0)
DispatchQueue.global().async {
    pass("first pass, background thread", pixels: 56)
    pass("second pass, background thread", pixels: 56)
    pass("third pass at 64", pixels: 64)
    pass("at 128", pixels: 128)
    done.signal()
}
done.wait()

// Eight at once, as a list of rows would ask.
var results = [Data?](repeating: nil, count: apps.count)
let lock = NSLock()
let all = ms {
    DispatchQueue.concurrentPerform(iterations: apps.count) { index in
        autoreleasepool {
            let png = render(workspace.icon(forFile: apps[index]), 56)
            lock.lock()
            results[index] = png
            lock.unlock()
        }
    }
}
print(String(format: "all at once on many threads: %.1f ms, failed %d", all, results.filter { $0 == nil }.count))

// A sheet of every icon, to look at.
let columns = 12
let cell = 64
let rows = (apps.count + columns - 1) / columns
let sheet = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: columns * cell, pixelsHigh: rows * cell, bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
    bitsPerPixel: 0)!
let sheetContext = NSGraphicsContext(bitmapImageRep: sheet)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = sheetContext
NSColor(deviceWhite: 0.2, alpha: 1).setFill()
NSRect(x: 0, y: 0, width: columns * cell, height: rows * cell).fill()
for (index, app) in apps.enumerated() {
    let x = (index % columns) * cell + 4
    let y = (rows - 1 - index / columns) * cell + 4
    workspace.icon(forFile: app).draw(
        in: NSRect(x: x, y: y, width: 56, height: 56), from: .zero, operation: .sourceOver, fraction: 1)
}
sheetContext.flushGraphics()
NSGraphicsContext.restoreGraphicsState()
try! sheet.representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent("sheet.png"))


print("== 3b. where the time goes, second look at every app")
func variants() {
    var draw: [Double] = [], encode: [Double] = [], cg: [Double] = [], cgEncode: [Double] = [], low: [Double] = [], best: [Double] = []
    for app in apps {
        autoreleasepool {
            let image = workspace.icon(forFile: app)
            // draw into a bitmap, then encode, timed apart
            let rep = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: 56, pixelsHigh: 56, bitsPerSample: 8, samplesPerPixel: 4,
                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            rep.size = NSSize(width: 56, height: 56)
            let context = NSGraphicsContext(bitmapImageRep: rep)!
            draw.append(ms {
                NSGraphicsContext.saveGraphicsState()
                NSGraphicsContext.current = context
                context.imageInterpolation = .high
                image.draw(in: NSRect(x: 0, y: 0, width: 56, height: 56), from: .zero, operation: .copy, fraction: 1)
                context.flushGraphics()
                NSGraphicsContext.restoreGraphicsState()
            })
            encode.append(ms { _ = rep.representation(using: .png, properties: [:]) })
            // the image picks a representation
            var cgImage: CGImage?
            cg.append(ms {
                var rect = NSRect(x: 0, y: 0, width: 56, height: 56)
                cgImage = image.cgImage(forProposedRect: &rect, context: nil, hints: nil)
            })
            cgEncode.append(ms { if let cgImage { _ = NSBitmapImageRep(cgImage: cgImage).representation(using: .png, properties: [:]) } })
            // default interpolation
            let rep2 = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: 56, pixelsHigh: 56, bitsPerSample: 8, samplesPerPixel: 4,
                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            rep2.size = NSSize(width: 56, height: 56)
            let context2 = NSGraphicsContext(bitmapImageRep: rep2)!
            low.append(ms {
                NSGraphicsContext.saveGraphicsState()
                NSGraphicsContext.current = context2
                image.draw(in: NSRect(x: 0, y: 0, width: 56, height: 56), from: .zero, operation: .copy, fraction: 1)
                context2.flushGraphics()
                NSGraphicsContext.restoreGraphicsState()
            })
            // one representation drawn directly
            let rep3 = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: 56, pixelsHigh: 56, bitsPerSample: 8, samplesPerPixel: 4,
                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            rep3.size = NSSize(width: 56, height: 56)
            let context3 = NSGraphicsContext(bitmapImageRep: rep3)!
            best.append(ms {
                NSGraphicsContext.saveGraphicsState()
                NSGraphicsContext.current = context3
                let rect = NSRect(x: 0, y: 0, width: 56, height: 56)
                _ = image.bestRepresentation(for: rect, context: context3, hints: nil)?.draw(in: rect)
                context3.flushGraphics()
                NSGraphicsContext.restoreGraphicsState()
            })
        }
    }
    stats("draw into a bitmap ms", draw)
    stats("encode png ms", encode)
    stats("cgImage(forProposedRect:) ms", cg)
    stats("encode that cgImage ms", cgEncode)
    stats("draw again, default interpolation ms", low)
    stats("draw the best representation ms", best)
}
let done2 = DispatchSemaphore(value: 0)
DispatchQueue.global().async {
    variants()
    done2.signal()
}
done2.wait()
print("cpu: \(ProcessInfo.processInfo.activeProcessorCount) cores, \(ProcessInfo.processInfo.physicalMemory / 1_073_741_824) GB")

print("== 3c. the pictures, to look at")
for name in ["256-noicon-tmp.png", "noicon-tmp.png", "bare.png", "colour.png", "textedit.png", "nonexistent.png"] {
    if let data = try? Data(contentsOf: out.appendingPathComponent(name)) {
        print("BASE64 \(name) \(data.base64EncodedString())")
    }
}

print("== 4. can the runner take a screenshot")
let capture = Process()
capture.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
capture.arguments = ["-x", out.appendingPathComponent("screen.png").path]
try! capture.run()
capture.waitUntilExit()
print("screencapture exit \(capture.terminationStatus)")
if let data = try? Data(contentsOf: out.appendingPathComponent("screen.png")), let rep = NSBitmapImageRep(data: data) {
    var colours = Set<String>()
    for y in stride(from: 0, to: rep.pixelsHigh, by: 37) {
        for x in stride(from: 0, to: rep.pixelsWide, by: 41) {
            if let c = rep.colorAt(x: x, y: y) {
                colours.insert(String(format: "%.0f,%.0f,%.0f", c.redComponent * 255, c.greenComponent * 255, c.blueComponent * 255))
            }
        }
    }
    print("screen.png: \(data.count) bytes, \(rep.pixelsWide)x\(rep.pixelsHigh), \(colours.count) colours in the sample")
} else {
    print("screen.png: not written or not readable")
}
print("screens: \(NSScreen.screens.map { "\($0.frame) scale \($0.backingScaleFactor)" })")
