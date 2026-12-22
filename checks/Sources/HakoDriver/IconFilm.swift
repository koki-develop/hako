import CoreGraphics
import Foundation

/// How Hako's icon in the menu bar looks in one frame of the screen: how far
/// each part of it is from the brightness of the menu bar around it, from 0
/// where the menu bar shows.
public struct IconLook: Sendable, CustomStringConvertible {
    /// When the screen showed it, in seconds.
    public let time: Double
    /// The lower half of the H, where nothing else is ever drawn.
    public let h: Double
    /// Where the box is in the icon at rest.
    public let box: Double
    /// Above that, where a new box comes in.
    public let above: Double
    /// The dot at the upper right that marks the icon.
    public let dot: Double

    /// Less than half of the box is in its place. It is so for half a second of
    /// each lap; it is all gone for a few frames alone, which a busy Mac can
    /// leave out.
    public var isBoxOut: Bool { box < 0.4 }

    public var description: String {
        String(format: "%.3f h %.2f box %.2f above %.2f dot %.2f", time, h, box, above, dot)
    }

    /// How many times the box goes out of the icon.
    public static func laps(_ looks: some Sequence<IconLook>) -> Int {
        zip(looks, looks.dropFirst()).filter { !$0.isBoxOut && $1.isBoxOut }.count
    }

    /// Measures the icon whose picture has its top left at the point.
    static func measure(_ frame: ScreenFrame, at origin: CGPoint) -> IconLook {
        func brightness(_ part: CGRect) -> Double {
            let part = part.offsetBy(dx: origin.x, dy: origin.y)
            var sum = 0
            for y in Int(part.minY)..<Int(part.maxY) {
                for x in Int(part.minX)..<Int(part.maxX) {
                    let pixel = frame.pixels + y * frame.rowBytes + x * 4
                    sum += Int(pixel[2]) * 299 + Int(pixel[1]) * 587 + Int(pixel[0]) * 114
                }
            }
            return Double(sum) / 1000 / Double(part.width * part.height)
        }
        // At the left of the H, also inside the highlight of an open menu.
        let around = brightness(CGRect(x: 1, y: 6, width: 2, height: 10))
        func ink(_ part: CGRect) -> Double {
            abs(brightness(part) - around) / max(around, 1)
        }
        return IconLook(
            time: frame.time,
            h: ink(CGRect(x: 4, y: 11, width: 14, height: 7)),
            box: ink(CGRect(x: 9, y: 5, width: 4, height: 5)),
            above: ink(CGRect(x: 9, y: 0, width: 4, height: 4)),
            dot: ink(CGRect(x: 17, y: 1, width: 4, height: 4)))
    }
}

/// Films Hako's icon in the menu bar, and measures it in each frame that
/// changed.
public final class IconFilm: @unchecked Sendable {
    /// The side of the picture of the icon, in points.
    private static let side = 22.0
    private let lock = NSLock()
    private var taken: [IconLook] = []
    private var stream: ScreenStream?

    private init() {}

    /// Starts filming, and returns once the icon has been seen.
    public static func start(of hako: Hako) async throws -> IconFilm {
        let frame = try await MenuBar.settledIconFrame(of: hako)
        let origin = CGPoint(x: frame.midX - side / 2, y: frame.midY - side / 2)
        let film = IconFilm()
        film.stream = try await ScreenStream.start("the film of the icon", scale: 1) {
            [weak film] frame in
            guard let film else { return }
            let look = IconLook.measure(frame, at: origin)
            film.lock.withLock { film.taken.append(look) }
        }
        try await wait(for: "the film sees the icon", in: hako) { !film.looks.isEmpty }
        return film
    }

    /// The icon in each frame so far.
    public var looks: [IconLook] { lock.withLock { taken } }

    /// How many times the box has gone out of the icon.
    public var laps: Int { IconLook.laps(looks) }

    public func stop() async throws -> [IconLook] {
        try await stream?.stop()
        return looks
    }
}
