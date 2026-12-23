import CoreGraphics
import Foundation
import ImageIO

/// A probe, not for merge: the frames of the screen as a window comes up.
public final class ProbeFilm: @unchecked Sendable {
    struct Shot {
        let time: Double
        let width: Int
        let height: Int
        let rowBytes: Int
        let data: Data

        func mean(_ rect: CGRect) -> Double {
            var sum = 0
            var count = 0
            for y in Int(rect.minY / 2)..<Int(rect.maxY / 2) {
                for x in Int(rect.minX / 2)..<Int(rect.maxX / 2) {
                    let at = y * rowBytes + x * 4
                    sum += Int(data[at]) + Int(data[at + 1]) + Int(data[at + 2])
                    count += 3
                }
            }
            return Double(sum) / Double(max(count, 1))
        }

        func save(_ url: URL) {
            let info = CGBitmapInfo(
                rawValue: CGBitmapInfo.byteOrder32Little.rawValue
                    | CGImageAlphaInfo.noneSkipFirst.rawValue)
            guard let provider = CGDataProvider(data: data as CFData),
                let image = CGImage(
                    width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                    bytesPerRow: rowBytes, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: info,
                    provider: provider, decode: nil, shouldInterpolate: false,
                    intent: .defaultIntent),
                let file = CGImageDestinationCreateWithURL(
                    url as CFURL, "public.png" as CFString, 1, nil)
            else { return }
            CGImageDestinationAddImage(file, image, nil)
            CGImageDestinationFinalize(file)
        }
    }

    private let lock = NSLock()
    private var shots: [Shot] = []
    private var stream: ScreenStream?
    public var opened = 0.0

    private init() {}

    public static func start() async throws -> ProbeFilm {
        let film = ProbeFilm()
        film.stream = try await ScreenStream.start("the probe film", scale: 2) {
            [weak film] frame in
            guard let film else { return }
            let shot = Shot(
                time: frame.time, width: frame.width, height: frame.height,
                rowBytes: frame.rowBytes,
                data: Data(bytes: frame.pixels, count: frame.rowBytes * frame.height))
            film.lock.withLock { if film.shots.count < 900 { film.shots.append(shot) } }
        }
        return film
    }

    public func open() { opened = ScreenStream.now() }

    /// Says what each frame shows of the window at the place, and saves the
    /// first ones and the last.
    public func stop(_ name: String, window: CGRect) async throws {
        try await stream?.stop()
        let shots = lock.withLock { self.shots }
        func part(_ x: Double, _ y: Double, _ width: Double, _ height: Double) -> CGRect {
            CGRect(x: window.minX + x, y: window.minY + y, width: width, height: height)
        }
        let folder = ProcessInfo.processInfo.environment["HAKO_SHOTS"] ?? "/tmp"
        var seen = 0
        var filled = false
        var desktop: Double?
        for shot in shots where shot.time >= opened {
            let blank = shot.mean(part(16, 200, 24, 100))
            if desktop == nil { desktop = blank }
            if seen == 0 && abs(blank - (desktop ?? 0)) < 20 { continue }
            seen += 1
            let heading = shot.mean(part(48, 86, 200, 30))
            let button = shot.mean(part(52, 330, 80, 26))
            let mark = shot.mean(part(470, 200, 50, 100))
            let whole = abs(blank - mark) > 60 && abs(blank - button) > 60
            if seen <= 12 || (whole && !filled) {
                print(
                    "PROBE \(name) frame \(seen) \(Int((shot.time - opened) * 1000)) ms:"
                        + " blank \(Int(blank)) heading \(Int(heading)) button \(Int(button))"
                        + " mark \(Int(mark)) whole \(whole)")
            }
            if seen <= 3 || (whole && !filled) {
                shot.save(URL(filePath: "\(folder)/\(name)-\(seen).png"))
            }
            if whole { filled = true }
        }
        print("PROBE \(name) frames \(shots.count) visible \(seen) filled \(filled)")
        shots.last?.save(URL(filePath: "\(folder)/\(name)-last.png"))
    }
}
