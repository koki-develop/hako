import CoreGraphics
import Foundation
import ImageIO

/// Pictures of the screen, and the colours the checks paint.
public enum Screen {
    /// A picture of one window, without its shadow.
    public static func shoot(window: CGWindowID, to url: URL) throws {
        try run("/usr/sbin/screencapture", ["-x", "-o", "-l", "\(window)", url.path])
    }

    /// A picture of the whole screen.
    public static func shootAll(to url: URL) throws {
        try run("/usr/sbin/screencapture", ["-x", url.path])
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

    /// How many pixels of a picture have the test icon's colour, and the box
    /// they are in.
    public static func magenta(in url: URL) throws -> (count: Int, box: String) {
        let picture = try Picture(contentsOf: url)
        var count = 0
        var (left, top, right, bottom) = (Int.max, Int.max, -1, -1)
        for y in 0..<picture.height {
            for x in 0..<picture.width {
                guard let (red, green, blue) = picture.color(x: x, y: y) else { continue }
                // The screen and the glass shift a colour a little, so near enough counts.
                guard red > 0.75, green < 0.35, blue > 0.75 else { continue }
                count += 1
                (left, top, right, bottom) = (
                    min(left, x), min(top, y), max(right, x), max(bottom, y)
                )
            }
        }
        return (count, count > 0 ? "\(left),\(top) to \(right),\(bottom)" : "nowhere")
    }

    /// The pixels of a picture inside `box`, given in pixels from its top left,
    /// as red, green and blue from 0 to 1. A box partly outside the picture
    /// gives the pixels inside it.
    public static func colours(in url: URL, box: CGRect) throws -> [(Double, Double, Double)] {
        let picture = try Picture(contentsOf: url)
        let box = box.integral.intersection(
            CGRect(x: 0, y: 0, width: picture.width, height: picture.height))
        guard !box.isNull, !box.isEmpty else { return [] }
        var colours: [(Double, Double, Double)] = []
        for y in Int(box.minY)..<Int(box.maxY) {
            for x in Int(box.minX)..<Int(box.maxX) {
                if let (red, green, blue) = picture.color(x: x, y: y) {
                    colours.append((red, green, blue))
                }
            }
        }
        return colours
    }
}
