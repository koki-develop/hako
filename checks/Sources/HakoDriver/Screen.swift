import CoreGraphics
import Foundation
import ImageIO

/// Pictures of the screen, and the colour of the icon one test app gets.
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
        guard
            let context = CGContext(
                data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0,
                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { throw CheckFailure("cannot paint the test icon") }
        context.setFillColor(red: 1, green: 0, blue: 1, alpha: 1)
        context.fill(CGRect(x: 0, y: 0, width: side, height: side))
        guard let image = context.makeImage(),
            let destination = CGImageDestinationCreateWithURL(
                url as CFURL, "public.png" as CFString, 1, nil)
        else { throw CheckFailure("cannot write the test icon") }
        CGImageDestinationAddImage(destination, image, nil)
        try check(CGImageDestinationFinalize(destination), "cannot write the test icon")
    }

    /// How many pixels of a picture have the test icon's colour, and the box
    /// they are in.
    public static func magenta(in url: URL) throws -> (count: Int, box: String) {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
            let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { throw CheckFailure("cannot read \(url.path)") }
        let width = image.width
        let height = image.height
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer in
            guard
                let context = CGContext(
                    data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                    bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        try check(drawn, "cannot read the pixels of \(url.path)")
        var count = 0
        var (left, top, right, bottom) = (Int.max, Int.max, -1, -1)
        for y in 0..<height {
            for x in 0..<width {
                let at = (y * width + x) * 4
                let alpha = Double(pixels[at + 3])
                guard alpha > 0 else { continue }
                let red = Double(pixels[at]) / alpha
                let green = Double(pixels[at + 1]) / alpha
                let blue = Double(pixels[at + 2]) / alpha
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
}
