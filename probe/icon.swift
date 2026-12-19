// A probe, not for merge: what changes when the picture of an app changes,
// and whether NSWorkspace gives the new picture.
import AppKit
import CryptoKit

func render(_ path: String) -> String {
    let icon = NSWorkspace.shared.icon(forFile: path)
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 56, pixelsHigh: 56,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = ctx
    ctx.imageInterpolation = .high
    icon.draw(in: NSRect(x: 0, y: 0, width: 56, height: 56), from: .zero, operation: .copy, fraction: 1)
    ctx.flushGraphics()
    NSGraphicsContext.restoreGraphicsState()
    let png = rep.representation(using: .png, properties: [:])!
    return SHA256.hash(data: png).map { String(format: "%02x", $0) }.joined().prefix(10).description
}

let args = CommandLine.arguments
if args.count == 3 && args[1] == "render" {
    print(render(args[2]))
    exit(0)
}
if args.count == 4 && args[1] == "render-in" {
    let name = args[2] == "dark" ? NSAppearance.Name.darkAqua : NSAppearance.Name.aqua
    var out = ""
    NSAppearance(named: name)!.performAsCurrentDrawingAppearance { out = render(args[3]) }
    print(out)
    exit(0)
}
if args.count == 3 && args[1] == "note" {
    NSWorkspace.shared.noteFileSystemChanged(args[2])
    exit(0)
}
if args.count == 4 && args[1] == "seticon" {
    let image = args[3] == "-" ? nil : NSImage(contentsOfFile: args[3])
    print(NSWorkspace.shared.setIcon(image, forFile: args[2], options: []))
    exit(0)
}
// "watch <app> <icns-a> <icns-b>": the same process renders across changes.
if args.count == 2 && args[1] == "app" {
    // Like Hako: an app with a run loop on the main thread, icons made on a
    // thread of its own.
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    let worker = Thread {
        while let line = readLine() {
            let parts = line.split(separator: " ", maxSplits: 2).map(String.init)
            var out = "?"
            autoreleasepool {
                switch parts[0] {
                case "render": out = render(parts[1])
                case "render-app":
                    var appearance: NSAppearance!
                    DispatchQueue.main.sync { appearance = NSApp.effectiveAppearance }
                    appearance.performAsCurrentDrawingAppearance { out = render(parts[1]) }
                    out += " (" + appearance.name.rawValue + ")"
                case "defaults":
                    let d = UserDefaults.standard
                    out = "theme=\(d.string(forKey: "AppleIconAppearanceTheme") ?? "-") style=\(d.string(forKey: "AppleInterfaceStyle") ?? "-")"
                default: break
                }
            }
            print(out); fflush(stdout)
        }
        exit(0)
    }
    worker.start()
    app.run()
}
if args.count == 2 && args[1] == "serve" {
    while let line = readLine() {
        let parts = line.split(separator: " ", maxSplits: 2).map(String.init)
        switch parts[0] {
        case "render": print(render(parts[1]))
        case "render-in":
            let name = parts[1] == "dark" ? NSAppearance.Name.darkAqua : NSAppearance.Name.aqua
            var out = ""
            NSAppearance(named: name)!.performAsCurrentDrawingAppearance { out = render(parts[2]) }
            print(out)
        case "defaults":
            let d = UserDefaults.standard
            print("theme=\(d.string(forKey: "AppleIconAppearanceTheme") ?? "-") style=\(d.string(forKey: "AppleInterfaceStyle") ?? "-")")
        default: print("?")
        }
        fflush(stdout)
    }
    exit(0)
}
if args.count == 5 && args[1] == "same" {
    // Reads commands from stdin: "render" prints a hash; "note" notes a change.
    while let line = readLine() {
        if line == "render" { print(render(args[2])); fflush(stdout) }
        if line == "note" { NSWorkspace.shared.noteFileSystemChanged(args[2]); print("noted"); fflush(stdout) }
    }
    exit(0)
}
print("usage")
