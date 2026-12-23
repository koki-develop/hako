import CoreGraphics
import Foundation
import ImageIO

/// A picture read into sRGB pixels: red, green, blue and alpha, 8 bits each,
/// row by row from the top.
public struct Picture {
    public let width: Int
    public let height: Int
    /// How many pixels of the picture a point of the screen is.
    public let scale: Double
    private let pixels: [UInt8]

    /// Reads the picture in the file. With `pointsWide`, it shows a part of the
    /// screen that many points wide from its top left, and its pixels are told
    /// apart from points; without it, a pixel is a point.
    public init(contentsOf url: URL, pointsWide: Double? = nil) throws {
        let drawn = try DrawnPicture(url, order: CGImageAlphaInfo.premultipliedLast.rawValue)
        self.width = drawn.width
        self.height = drawn.height
        self.scale = pointsWide.map { Double(drawn.width) / $0 } ?? 1
        self.pixels = drawn.pixels
    }

    /// A picture of the main display, with what it has to a point.
    public static func screen() throws -> Picture {
        try shoot(
            pointsWide: Double(CGDisplayBounds(CGMainDisplayID()).width), Screen.shootAll)
    }

    /// A picture of one window, without its shadow.
    public static func window(_ window: ScreenWindow) throws -> Picture {
        try shoot(pointsWide: Double(window.frame.width)) {
            try Screen.shoot(window: window.id, to: $0)
        }
    }

    private static func shoot(pointsWide: Double, _ shoot: (URL) throws -> Void) throws -> Picture {
        let file = FileManager.default.temporaryDirectory
            .appending(path: "hako-picture-\(UUID().uuidString).png")
        defer { try? FileManager.default.removeItem(at: file) }
        try shoot(file)
        return try Picture(contentsOf: file, pointsWide: pointsWide)
    }

    /// The colour of a pixel, from 0 to 1, with the alpha taken out.
    public func color(x: Int, y: Int) -> (red: Double, green: Double, blue: Double)? {
        guard x >= 0, y >= 0, x < width, y < height else { return nil }
        let at = (y * width + x) * 4
        let alpha = Double(pixels[at + 3])
        guard alpha > 0 else { return nil }
        let red = Double(pixels[at]) / alpha
        let green = Double(pixels[at + 1]) / alpha
        let blue = Double(pixels[at + 2]) / alpha
        return (red, green, blue)
    }

    /// How many pixels have the test icon's colour, and the box they are in.
    public func magenta() -> (count: Int, box: String) {
        var count = 0
        var (left, top, right, bottom) = (Int.max, Int.max, -1, -1)
        for y in 0..<height {
            for x in 0..<width {
                guard let (red, green, blue) = color(x: x, y: y) else { continue }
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

    /// The pixels inside `box`, given in pixels from the top left, as red, green
    /// and blue from 0 to 1. A box partly outside the picture gives the pixels
    /// inside it.
    public func colours(in box: CGRect) -> [(Double, Double, Double)] {
        let box = box.integral.intersection(CGRect(x: 0, y: 0, width: width, height: height))
        guard !box.isNull, !box.isEmpty else { return [] }
        var colours: [(Double, Double, Double)] = []
        for y in Int(box.minY)..<Int(box.maxY) {
            for x in Int(box.minX)..<Int(box.maxX) {
                if let (red, green, blue) = color(x: x, y: y) {
                    colours.append((red, green, blue))
                }
            }
        }
        return colours
    }

    /// The relative luminance of each pixel in the rectangle, given in points:
    /// from 0 for black to 1 for white, as WCAG measures contrast with.
    public func luminances(in rect: CGRect) -> [Double] {
        let left = Int((rect.minX * scale).rounded(.down))
        let top = Int((rect.minY * scale).rounded(.down))
        let right = max(left + 1, Int((rect.maxX * scale).rounded(.down)))
        let bottom = max(top + 1, Int((rect.maxY * scale).rounded(.down)))
        var found: [Double] = []
        for y in top..<bottom {
            for x in left..<right {
                if let color = color(x: x, y: y) {
                    found.append(luminance(color))
                }
            }
        }
        return found
    }

    /// The mean luminance of the rectangle, given in points.
    public func meanLuminance(in rect: CGRect) throws -> Double {
        let found = luminances(in: rect)
        try check(!found.isEmpty, "the picture of the screen has nothing at \(rect)")
        return found.reduce(0, +) / Double(found.count)
    }
}

/// The relative luminance of an sRGB colour, as WCAG defines it.
public func luminance(_ color: (red: Double, green: Double, blue: Double)) -> Double {
    func linear(_ value: Double) -> Double {
        value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
    }
    return 0.2126 * linear(color.red) + 0.7152 * linear(color.green)
        + 0.0722 * linear(color.blue)
}

/// The contrast ratio of two luminances, as WCAG defines it: from 1 for the
/// same to 21 for black on white.
public func contrast(_ one: Double, _ other: Double) -> Double {
    (max(one, other) + 0.05) / (min(one, other) + 0.05)
}

/// The middle value, or the mean of the two in the middle.
public func median(_ values: [Double]) -> Double {
    let sorted = values.sorted()
    guard !sorted.isEmpty else { return 0 }
    let middle = sorted.count / 2
    return sorted.count % 2 == 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2
}

/// The picture in a file, drawn into sRGB pixels of 8 bits a part, row by row
/// from the top.
struct DrawnPicture {
    let width: Int
    let height: Int
    let pixels: [UInt8]

    /// Draws it at its own size unless one is given. `order` is where the alpha
    /// and the colours are in a pixel, as the bitmap info of a `CGContext`.
    init(_ url: URL, size: (width: Int, height: Int)? = nil, order: UInt32) throws {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
            let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { throw CheckFailure("cannot read \(url.path)") }
        let (width, height) = size ?? (image.width, image.height)
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer in
            guard
                let context = CGContext(
                    data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                    bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: order)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        try check(drawn, "cannot read the pixels of \(url.path)")
        self.width = width
        self.height = height
        self.pixels = pixels
    }
}
