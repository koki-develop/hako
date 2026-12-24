import CoreGraphics

/// The colours of the main display in each frame that changed: when a window of
/// `WindowsApp`, or the picture of one, was at a place.
public struct ColourFilm: Sendable {
    /// Points of the display to a pixel, each way.
    private static let scale = 8

    private struct Shot: Sendable {
        let time: Double
        let width: Int
        /// Red, green and blue of one pixel after another, from 0 to 255.
        let parts: [UInt8]

        init(_ frame: ScreenFrame) {
            time = frame.time
            width = frame.width
            var parts: [UInt8] = []
            parts.reserveCapacity(frame.width * frame.height * 3)
            for y in 0..<frame.height {
                for x in 0..<frame.width {
                    let pixel = frame.pixels + y * frame.rowBytes + x * 4
                    parts += [pixel[2], pixel[1], pixel[0]]
                }
            }
            self.parts = parts
        }
    }

    private let shots: [Shot]

    /// Films while `body` runs, which starts once the film has a frame.
    public static func take<Outcome>(
        while body: () async throws -> Outcome
    ) async throws -> (film: ColourFilm, outcome: Outcome) {
        let (shots, outcome) = try await Film.take(
            "the film of the colours", scale: scale, keep: Shot.init
        ) { film in
            try await wait(for: "the film has a frame") { !film.shots.isEmpty }
            return try await body()
        }
        return (ColourFilm(shots: shots), outcome)
    }

    /// Whether the colour was at the point of the display at the time, in the
    /// seconds of `Pointer.hold`.
    public func has(_ colour: WindowsApp.Colour, at point: CGPoint, time: Double) -> Bool {
        guard let shot = shots.last(where: { $0.time <= time }) else { return false }
        let start = (Int(point.y) / Self.scale * shot.width + Int(point.x) / Self.scale) * 3
        guard shot.parts.indices.contains(start + 2) else { return false }
        let seen = shot.parts[start...start + 2].map { Double($0) / 255 }
        return colour.isNear((seen[0], seen[1], seen[2]))
    }
}
