import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// Films the middle of the screen in colour, a pixel to a point, and keeps it.
public final class ProbeFilm: @unchecked Sendable {
    struct Shot {
        let time: Double
        let left: Int
        let top: Int
        let width: Int
        let height: Int
        let pixels: [UInt8]
    }

    private let lock = NSLock()
    private var shots: [Shot] = []
    private var stream: ScreenStream?

    private init() {}

    public static func start() async throws -> ProbeFilm {
        let film = ProbeFilm()
        film.stream = try await ScreenStream.start("the probe", scale: 1) { [weak film] frame in
            guard let film else { return }
            let width = min(frame.width, 900)
            let height = min(frame.height, 700)
            let left = (frame.width - width) / 2
            let top = (frame.height - height) / 2
            var pixels = [UInt8](repeating: 0, count: width * height * 4)
            pixels.withUnsafeMutableBytes { buffer in
                for y in 0..<height {
                    let from = frame.pixels + (top + y) * frame.rowBytes + left * 4
                    memcpy(buffer.baseAddress! + y * width * 4, from, width * 4)
                }
            }
            let shot = Shot(
                time: frame.time, left: left, top: top, width: width, height: height,
                pixels: pixels)
            film.lock.withLock { film.shots.append(shot) }
        }
        return film
    }

    /// Stops, and keeps the pictures of the window that differ, up to `most`.
    public func stop(window: CGRect, name: String, folder: URL, most: Int) async throws {
        try await stream?.stop()
        var last: [UInt8] = []
        var saved = 0
        for shot in lock.withLock({ self.shots }) {
            let cut = Self.cut(shot, window)
            guard cut.pixels != last, saved < most else { continue }
            let file = folder.appending(
                path: String(format: "%@-full-%.3f.png", name, shot.time))
            last = cut.pixels
            guard Self.measure(shot, window).shown else { continue }
            saved += 1
            try Self.write(cut, to: file)
        }
    }

    private static func cut(_ shot: Shot, _ window: CGRect) -> Shot {
        let left = Int(window.minX) - shot.left
        let top = Int(window.minY) - shot.top
        let width = Int(window.width)
        let height = Int(window.height)
        var pixels: [UInt8] = []
        pixels.reserveCapacity(width * height * 4)
        for y in top..<(top + height) {
            let from = (y * shot.width + left) * 4
            pixels += shot.pixels[from..<(from + width * 4)]
        }
        return Shot(
            time: shot.time, left: Int(window.minX), top: Int(window.minY), width: width,
            height: height, pixels: pixels)
    }

    private static func measure(_ shot: Shot, _ window: CGRect) -> ShowLook {
        let width = shot.width / 2
        let height = shot.height / 2
        func grey(_ x: Int, _ y: Int) -> Int {
            guard x >= 0, y >= 0, x < width, y < height else { return 255 }
            var sum = 0
            let first = (y * 2 * shot.width + x * 2) * 4
            for part in 0..<4 {
                let at = first + (part & 1) * 4 + (part >> 1) * shot.width * 4
                sum +=
                    Int(shot.pixels[at + 2]) * 299 + Int(shot.pixels[at + 1]) * 587
                    + Int(shot.pixels[at]) * 114
            }
            return sum / 4000
        }
        let left = (Int(window.minX) - shot.left) / 2 + 4
        let right = (Int(window.maxX) - shot.left) / 2 - 4
        let top = (Int(window.minY) - shot.top) / 2
        let bottom = (Int(window.maxY) - shot.top) / 2
        func dark(_ from: Int, _ to: Int) -> Bool {
            var sum = 0
            var count = 0
            for y in from..<to {
                for x in left..<right {
                    sum += grey(x, y)
                    count += 1
                }
            }
            return count > 0 && sum / count < 160
        }
        var edges = 0
        var sum = 0
        var count = 0
        for y in (top + 2)..<(bottom - 2) {
            for x in left..<(right - 1) {
                let here = grey(x, y)
                if abs(here - grey(x + 1, y)) > 40 { edges += 1 }
                sum += here
                count += 1
            }
        }
        return ShowLook(
            time: shot.time, top: dark(top + 4, top + 26), bottom: dark(bottom - 26, bottom - 4),
            edges: edges, grey: sum / max(count, 1))
    }

    static func write(_ shot: Shot, to file: URL) throws {
        let data = Data(shot.pixels) as CFData
        guard let provider = CGDataProvider(data: data),
            let image = CGImage(
                width: shot.width, height: shot.height, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: shot.width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: CGBitmapInfo(
                    rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue
                        | CGBitmapInfo.byteOrder32Little.rawValue),
                provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent),
            let to = CGImageDestinationCreateWithURL(
                file as CFURL, UTType.png.identifier as CFString, 1, nil)
        else { throw CheckFailure("no picture for \(file.path)") }
        CGImageDestinationAddImage(to, image, nil)
        try check(CGImageDestinationFinalize(to), "no picture written to \(file.path)")
    }
}
