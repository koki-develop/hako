import CoreGraphics
import Foundation

/// Whether a part of the screen stays as it is while something happens.
public enum Stillness {
    /// Films the part, given in points, while `body` runs. Gives how far the brightness
    /// of any of its pixels went from the first frame, of 255.
    public static func farthest(in part: CGRect, while body: () async throws -> Void)
        async throws -> Int
    {
        let part = part.integral
        let look = { @Sendable (shown: ScreenFrame) in
            (Int(part.minY)..<Int(part.maxY)).flatMap { y in
                (Int(part.minX)..<Int(part.maxX)).map { x in shown.brightness(x, y) }
            }
        }
        let (frames, _) = try await Film.take("the film of what stays", scale: 1, keep: look) {
            film in
            try await wait(for: "the film starts", seen: "no frame") { !film.shots.isEmpty }
            try await body()
        }
        let first = frames.first ?? []
        let changes = frames.map { zip($0, first).map { abs($0 - $1) }.max() ?? 0 }
        return (changes.max() ?? 0) / 1000
    }
}
