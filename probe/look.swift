// A probe, not for merge (DEV-404): what macOS hands out as the icon of each app.
import AppKit
let apps = URL(fileURLWithPath: CommandLine.arguments[1]), out = CommandLine.arguments[2]
for app in try! FileManager.default.contentsOfDirectory(at: apps, includingPropertiesForKeys: nil) {
    for px in [16, 32, 64, 128, 256, 512, 1024] {
        let icon = NSWorkspace.shared.icon(forFile: app.path)
        let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        icon.draw(in: NSRect(x: 0, y: 0, width: px, height: px))
        try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(out)/ws-\(app.deletingPathExtension().lastPathComponent)-\(px).png"))
    }
}
