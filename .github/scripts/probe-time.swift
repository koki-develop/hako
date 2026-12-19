// A throwaway probe for DEV-348, not for merge: how long a PNG of each app's
// icon takes in a fresh process, on the main thread or another one.
//
// usage: probe-time <main|background> <pixels>
import AppKit

setvbuf(stdout, nil, _IONBF, 0)
let onMain = CommandLine.arguments[1] == "main"
let pixels = Int(CommandLine.arguments[2])!
let workspace = NSWorkspace.shared
let home = NSHomeDirectory()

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

func ms(_ block: () -> Void) -> Double {
    let start = DispatchTime.now().uptimeNanoseconds
    block()
    return Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000
}

func pass(_ number: Int) {
    var each: [Double] = []
    var bytes = 0
    var hash = 0
    let wall = ms {
        for app in apps {
            autoreleasepool {
                var png: Data?
                each.append(ms { png = render(workspace.icon(forFile: app), pixels) })
                bytes += png?.count ?? 0
                hash = hash &* 31 &+ (png?.hashValue ?? 0)
            }
        }
    }
    let sorted = each.sorted()
    print(String(
        format: "  pass %d: %d apps in %.0f ms, median %.2f, p95 %.2f, max %.2f, %d bytes, first three %.1f %.1f %.1f",
        number, apps.count, wall, sorted[sorted.count / 2], sorted[Int(Double(sorted.count) * 0.95)],
        sorted.last!, bytes, each[0], each[1], each[2]))
}

print("\(onMain ? "main thread" : "background thread"), \(pixels) px, pid \(getpid())")
if onMain {
    for number in 1...3 { pass(number) }
} else {
    let done = DispatchSemaphore(value: 0)
    Thread.detachNewThread {
        for number in 1...3 { pass(number) }
        done.signal()
    }
    done.wait()
}
