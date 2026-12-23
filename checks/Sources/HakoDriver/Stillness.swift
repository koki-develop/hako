import CoreGraphics
import Foundation
import ImageIO

/// Whether a part of the screen stays as it is while something happens.
public enum Stillness {
    /// Films the part, given in points, while `body` runs. Gives how far the brightness
    /// of any of its pixels went from the first frame, of 255.
    public static func farthest(in part: CGRect, while body: () async throws -> Void)
        async throws -> Int
    {
        let part = part.integral
        let crop = CGRect(x: part.minX - 60, y: part.minY - 40, width: 830, height: 640)
        let raws = Raws()
        let look = { @Sendable (shown: ScreenFrame) in
            raws.add(shown, crop)
            return (Int(part.minY)..<Int(part.maxY)).flatMap { y in
                (Int(part.minX)..<Int(part.maxX)).map { x in shown.brightness(x, y) }
            }
        }
        let (frames, _) = try await Film.take("the film of what stays", scale: 1, keep: look) {
            film in
            try await wait(for: "the film starts", seen: "no frame") { !film.shots.isEmpty }
            try await body()
        }
        try raws.write()
        let first = frames.first ?? []
        let changes = frames.map { zip($0, first).map { abs($0 - $1) }.max() ?? 0 }
        return (changes.max() ?? 0) / 1000
    }
}

/// Not for merge.
final class Raws: @unchecked Sendable {
    private let lock = NSLock()
    private var all: [(Double, Int, Int, Data)] = []
    func add(_ shown: ScreenFrame, _ crop: CGRect) {
        let (x, y) = (max(0, Int(crop.minX)), max(0, Int(crop.minY)))
        let (w, h) = (
            min(Int(crop.width), shown.width - x), min(Int(crop.height), shown.height - y)
        )
        var data = Data(capacity: w * h * 4)
        for row in y..<(y + h) {
            data.append(shown.pixels + row * shown.rowBytes + x * 4, count: w * 4)
        }
        lock.withLock { if all.count < 60 { all.append((shown.time, w, h, data)) } }
    }
    func write() throws {
        let folder = URL(filePath: "/tmp/pics")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let run = Int(Date().timeIntervalSince1970)
        let start = all.first?.0 ?? 0
        for (number, (time, w, h, data)) in all.enumerated() {
            let image = CGImage(
                width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4,
                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                bitmapInfo: CGBitmapInfo(
                    rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue
                        | CGBitmapInfo.byteOrder32Little.rawValue),
                provider: CGDataProvider(data: data as CFData)!, decode: nil,
                shouldInterpolate: false, intent: .defaultIntent)!
            let ms = Int((time - start) * 1000)
            let to = folder.appending(
                path: "\(run)-film-\(String(format: "%02d", number))-\(ms)ms.jpg")
            let out = CGImageDestinationCreateWithURL(
                to as CFURL, "public.jpeg" as CFString, 1, nil)!
            CGImageDestinationAddImage(out, image, nil)
            _ = CGImageDestinationFinalize(out)
        }
    }
}
