import CoreGraphics
import Foundation

/// How far a part of the screen went from how it was while something happened.
public struct Stillness: Sendable, CustomStringConvertible {
    /// How far the brightness of any of its pixels went from the first frame, of
    /// 255.
    public let farthest: Int
    /// The frame that went that far, counted from 1, and its time from the first
    /// one, in seconds.
    let frame: Int
    let seconds: Double
    /// How far the last frame is from the first.
    let last: Int
    let frames: Int

    /// The brightness of each pixel is in thousandths of 255.
    public init(_ frames: [(time: Double, pixels: [Int])]) {
        let first = frames.first
        let changes = frames.map { frame in
            (zip(frame.pixels, first?.pixels ?? []).map { abs($0 - $1) }.max() ?? 0) / 1000
        }
        farthest = changes.max() ?? 0
        let at = changes.firstIndex(of: farthest) ?? 0
        frame = at + 1
        seconds = first.map { frames[at].time - $0.time } ?? 0
        last = changes.last ?? 0
        self.frames = frames.count
    }

    /// Films the part, given in points, while `body` runs.
    public static func film(
        of part: CGRect, while body: () async throws -> Void
    ) async throws -> Stillness {
        let part = part.integral
        let look = { @Sendable (shown: ScreenFrame) in
            let pixels = (Int(part.minY)..<Int(part.maxY)).flatMap { y in
                (Int(part.minX)..<Int(part.maxX)).map { x in shown.brightness(x, y) }
            }
            let rows = stride(from: 0, to: shown.height, by: 4).map { y in
                let sum = (Int(part.minX)..<Int(part.maxX)).map { shown.brightness($0, y) / 1000 }
                return String(format: "%02x", sum.reduce(0, +) / sum.count)
            }.joined()
            return (time: shown.time, pixels: pixels, rows: rows)
        }
        let (frames, _) = try await Film.take("the film of what stays", scale: 1, keep: look) {
            film in
            try await wait(for: "the film starts", seen: "no frame") { !film.shots.isEmpty }
            try await body()
        }
        let still = Stillness(frames.map { (time: $0.time, pixels: $0.pixels) })
        if still.farthest > 24 {
            let bad = still.frame - 1
            for at in max(0, bad - 3)...min(frames.count - 1, bad + 3) {
                say("PROBE \(at) \(at == bad ? "BAD" : "") \(frames[at].time) \(frames[at].rows)")
            }
        }
        return still
    }

    public var description: String {
        if farthest == 0 { return "0 in each of \(frames) frames" }
        return "\(farthest) in frame \(frame) of \(frames), "
            + String(format: "%.2f", seconds) + " s in, and \(last) in the last"
    }
}
