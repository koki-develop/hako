import CoreGraphics
import Foundation
import ImageIO

/// Pictures of the screen, and the colours the checks paint.
public enum Screen {
    /// A picture of one window, without its shadow.
    public static func shoot(window: CGWindowID, to url: URL) throws {
        try run("/usr/sbin/screencapture", ["-x", "-o", "-l", "\(window)", url.path])
    }

    /// A picture of the whole screen. macOS fails to take one now and then
    /// ("could not create image from display") on a Mac that takes the next, so
    /// two failures in a row are allowed, and the record of the check says so.
    public static func shootAll(to url: URL) throws {
        try shootAll { try run("/usr/sbin/screencapture", ["-x", url.path]) }
    }

    static func shootAll(_ shoot: () throws -> Void) throws {
        let allowed = 2
        for failed in 1...allowed {
            do {
                return try shoot()
            } catch {
                say("allowed: no picture of the screen, \(failed) of \(allowed): \(error)")
                Thread.sleep(forTimeInterval: 1)
            }
        }
        try shoot()
    }

    /// Writes a square PNG of the test icon's colour, magenta: nothing else on
    /// the screen has it, so finding it in the launcher shows the icon was drawn.
    public static func paintMagenta(side: Int, to url: URL) throws {
        try paint(red: 1, green: 0, blue: 1, side: side, to: url)
    }

    /// Writes a square PNG of one colour, each part from 0 to 1.
    public static func paint(
        red: Double, green: Double, blue: Double, side: Int, to url: URL
    ) throws {
        guard
            let context = CGContext(
                data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0,
                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { throw CheckFailure("cannot paint \(url.lastPathComponent)") }
        context.setFillColor(red: red, green: green, blue: blue, alpha: 1)
        context.fill(CGRect(x: 0, y: 0, width: side, height: side))
        guard let image = context.makeImage(),
            let destination = CGImageDestinationCreateWithURL(
                url as CFURL, "public.png" as CFString, 1, nil)
        else { throw CheckFailure("cannot write \(url.lastPathComponent)") }
        CGImageDestinationAddImage(destination, image, nil)
        try check(CGImageDestinationFinalize(destination), "cannot write \(url.lastPathComponent)")
    }
}
