import CoreGraphics
import Foundation
import ImageIO

/// One frame of the whole screen in grey, at half its size.
public struct Still: Sendable {
    /// Points of the screen to a pixel, each way.
    static let scale = 2

    let time: Double
    let cameAt: Double
    let width: Int
    let height: Int
    let pixels: [UInt8]

    init(_ frame: ScreenFrame) {
        time = frame.time
        cameAt = frame.cameAt
        width = frame.width
        height = frame.height
        var pixels = [UInt8](repeating: 255, count: width * height)
        for y in 0..<height {
            for x in 0..<width {
                pixels[y * width + x] = UInt8(frame.brightness(x, y) / 1000)
            }
        }
        self.pixels = pixels
    }
}

extension Film where Shot == Still {
    /// Keeps no more frames once those of the window as it is now have come. A Mac that
    /// is busy hands them over seconds after the screen showed them, and a film that
    /// ends before that lacks the window, or ends with one that is not whole yet. When
    /// they never come, it says no: the film has not what there is to judge.
    public func end(showing window: CGRect) async throws {
        if hasEnded { return }
        let settled = ShowLook.measure(try await Self.asItIs(), in: window)
        let asked = Frame.now()
        let limit = 10.0
        while true {
            let last = shots.last.map { ShowLook.measure($0, in: window) }
            if ShowLook.hasCaughtUp(last, with: settled, since: asked, now: Frame.now()) { break }
            guard Frame.now() - asked < limit else {
                throw CheckFailure(
                    "the film has not come to the window as it is after \(limit) seconds:"
                        + " its last frame is \(last.map(\.description) ?? "none"),"
                        + " and the window is \(settled)\n\(last?.picture.sketch ?? "")")
            }
            try await pause(.milliseconds(50), while: "the film comes to the window as it is")
        }
        end()
    }

    /// The screen as it is, which a film that begins now has first.
    private static func asItIs() async throws -> Still {
        let (stills, _) = try await take(
            "the screen as it is", scale: Still.scale, keep: Still.init
        ) { film in
            try await wait(for: "the screen as it is comes") { !film.shots.isEmpty }
        }
        guard let still = stills.first else { throw CheckFailure("the screen has no picture") }
        return still
    }
}

/// What a window looks like in one frame of the film, in grey.
public struct GreyPicture: Sendable {
    /// How far a pixel is from that of another picture to be unlike it. The
    /// side of the settings gets lighter by less once they have the keyboard.
    static let shade = 20
    /// What macOS draws anew once a window has the keyboard, in pixels: its
    /// edge, and the box in its corner that has the buttons to close it.
    static let edge = 3
    static let buttons = (width: 48, height: 18)

    let width: Int
    let height: Int
    let pixels: [UInt8]

    public init(width: Int, height: Int, pixels: [UInt8]) {
        self.width = width
        self.height = height
        self.pixels = pixels
    }

    /// How many pixels are unlike those of the other picture of the window, apart
    /// from what macOS draws anew.
    func unlike(_ other: GreyPicture) -> Int {
        guard width == other.width, height == other.height else { return width * height }
        var unlike = 0
        for y in Self.edge..<max(height - Self.edge, Self.edge) {
            for x in Self.edge..<max(width - Self.edge, Self.edge)
            where x >= Self.buttons.width || y >= Self.buttons.height {
                let at = y * width + x
                if abs(Int(pixels[at]) - Int(other.pixels[at])) > Self.shade { unlike += 1 }
            }
        }
        return unlike
    }

    /// The picture in letters, the darker the denser, for a log: its files are not at
    /// hand to all who read that. Empty when there is no picture.
    var sketch: String {
        let (columns, rows) = (60, 16)
        guard width >= columns, height >= rows else { return "" }
        let shades = Array("@#*+=-:. ")
        return (0..<rows).map { row in
            String(
                (0..<columns).map { column in
                    var (sum, count) = (0, 0)
                    for y in row * height / rows..<(row + 1) * height / rows {
                        for x in column * width / columns..<(column + 1) * width / columns {
                            sum += Int(pixels[y * width + x])
                            count += 1
                        }
                    }
                    return shades[sum / count * (shades.count - 1) / 255]
                })
        }.joined(separator: "\n")
    }

    /// Writes it as a PNG.
    public func write(to url: URL) throws {
        guard let data = CGDataProvider(data: Data(pixels) as CFData),
            let image = CGImage(
                width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 8,
                bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(),
                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.none.rawValue),
                provider: data, decode: nil, shouldInterpolate: false, intent: .defaultIntent),
            let destination = CGImageDestinationCreateWithURL(
                url as CFURL, "public.png" as CFString, 1, nil)
        else { throw CheckFailure("cannot write \(url.lastPathComponent)") }
        CGImageDestinationAddImage(destination, image, nil)
        try check(CGImageDestinationFinalize(destination), "cannot write \(url.lastPathComponent)")
    }
}

/// How the place of the launcher looks in one frame of the film: whether the
/// top of it (the input) and the bottom of it (the last rows) stand out from
/// the white desktop behind it, how many edges of letters and icons it has,
/// its average grey, and the picture of it.
public struct ShowLook: Sendable, CustomStringConvertible, FilmedFrame {
    public let time: Double
    public let cameAt: Double
    /// The place it was measured in, in points.
    let place: CGRect
    public let top: Bool
    public let bottom: Bool
    public let edges: Int
    public let grey: Int
    public let picture: GreyPicture

    public init(
        time: Double, cameAt: Double, place: CGRect, top: Bool, bottom: Bool, edges: Int,
        grey: Int, picture: GreyPicture
    ) {
        self.time = time
        self.cameAt = cameAt
        self.place = place
        self.top = top
        self.bottom = bottom
        self.edges = edges
        self.grey = grey
        self.picture = picture
    }

    /// Some of the launcher is on the screen.
    public var shown: Bool { top || bottom }

    public var description: String {
        String(
            format: "%.3f (came %.3f) top %@ bottom %@ edges %d grey %d", time, cameAt,
            "\(top)", "\(bottom)", edges, grey)
    }

    /// The launcher stands out from the white desktop where its average grey is
    /// darker than this: the glass is tinted toward black in dark mode.
    static let darker = 160

    /// Films the screen while `body` runs, and measures each frame that changed
    /// where `body` says the launcher is, in points. Where it shows is not known
    /// beforehand, so whole frames are kept until then. A `body` that goes on to change
    /// what was filmed ends the film itself before that (`end(showing:)`).
    public static func film(
        while body: (Film<Still>) async throws -> CGRect
    ) async throws -> [ShowLook] {
        let (stills, launcher) = try await Film.take(
            "the film", scale: Still.scale, keep: Still.init
        ) { film in
            let launcher = try await body(film)
            try await film.end(showing: launcher)
            return launcher
        }
        return stills.map { measure($0, in: launcher) }
    }

    /// Whether a film whose last frame is this one has the window as it was at `since`,
    /// when it had settled as `settled` has it: the frame looks like that, and either the
    /// screen showed it after that, or no other has come for a second. Frames come only of
    /// what changes, so a window that is still has none after that, and one with a caret
    /// has many.
    public static func hasCaughtUp(
        _ last: ShowLook?, with settled: ShowLook, since: Double, now: Double
    ) -> Bool {
        guard let last, last.isLike(settled) else { return false }
        return last.time >= since || now - last.cameAt >= 1
    }

    /// Whether both have the same on them, but for a caret.
    private func isLike(_ other: ShowLook) -> Bool {
        top == other.top && bottom == other.bottom && abs(grey - other.grey) <= 5
            && Double(abs(edges - other.edges)) <= Double(other.edges) * 0.05
    }

    static func measure(_ still: Still, in launcher: CGRect) -> ShowLook {
        let scale = Still.scale
        let left = Int(launcher.minX) / scale + 4
        let right = Int(launcher.maxX) / scale - 4
        let top = Int(launcher.minY) / scale
        let bottom = Int(launcher.maxY) / scale
        func grey(_ x: Int, _ y: Int) -> Int {
            guard x >= 0, x < still.width, y >= 0, y < still.height else { return 255 }
            return Int(still.pixels[y * still.width + x])
        }
        func band(_ from: Int, _ to: Int) -> Bool {
            var sum = 0
            var count = 0
            for y in from..<to {
                for x in left..<right {
                    sum += grey(x, y)
                    count += 1
                }
            }
            return count > 0 && sum / count < darker
        }
        guard right > left + 1, bottom > top + 30 else {
            return ShowLook(
                time: still.time, cameAt: still.cameAt, place: launcher, top: false,
                bottom: false, edges: 0, grey: 255,
                picture: GreyPicture(width: 0, height: 0, pixels: []))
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
        let columns = Int(launcher.minX) / scale..<Int(launcher.maxX) / scale
        let picture = GreyPicture(
            width: columns.count, height: bottom - top,
            pixels: (top..<bottom).flatMap { y in columns.map { x in UInt8(grey(x, y)) } })
        return ShowLook(
            time: still.time, cameAt: still.cameAt, place: launcher,
            top: band(top + 4, top + 26), bottom: band(bottom - 26, bottom - 4), edges: edges,
            grey: sum / max(count, 1), picture: picture)
    }
}

/// The verdict on a film of the launcher shown for the first time: from its
/// first frame on the screen, it is as tall as it is once it has settled, and
/// has as much on it. A frame of the whole launcher fading in, as macOS shows
/// it the first time Hako comes forward, has all of it at less contrast over
/// the desktop: it is lighter all over, and counts as whole. A window that macOS
/// opens with motion is judged by less (`motion`).
public struct FirstShowVerdict {
    /// The share of the edges of the settled launcher a frame of it needs to
    /// count as having its content: icons of other apps can come and go. On the
    /// Macs of CI, its first frame had 98% and more when it was whole, and 77% to
    /// 82% without its icons.
    static let content = 0.9
    /// How much lighter than the settled launcher a frame is, on average, when
    /// it is fading in over the white desktop.
    static let fading = 40
    /// The share of the edges of the settled launcher a frame fading in still
    /// has: all of it, at less contrast. An empty window fading in has almost
    /// none.
    static let fadingContent = 0.3
    /// The pixels a frame of a window that does not change may have unlike the
    /// settled one. On a Mac of CI, whole settings had none, and settings that
    /// lacked their version alone had 58.
    static let unlike = 10
    /// The share of the edges of the fullest frame that each needs when macOS opens the window
    /// with motion, from a smaller picture of it. In 349 films on the Macs of CI, a frame had 82% and
    /// more, or 2% and less when what the page shows was gone.
    static let opening = 0.5

    public let looks: [ShowLook]
    /// Whether the window shows nothing that comes later or changes by itself,
    /// so that each frame is like the settled one.
    let still: Bool
    /// Whether macOS opens the window with motion, so that it is not as large from its
    /// first frame as it is once it has settled. What its page shows has to be there all
    /// the same, and to stay.
    let motion: Bool

    public init(_ looks: [ShowLook], still: Bool = false, motion: Bool = false) {
        self.looks = looks.sorted { $0.time < $1.time }
        self.still = still
        self.motion = motion
    }

    /// The frames of the launcher on the screen.
    public var shown: [ShowLook] { looks.filter(\.shown) }

    /// The frames that show it without all of it.
    public var partial: [ShowLook] {
        guard let settled = looks.last else { return [] }
        // What the page showed may be gone for good.
        let whole = motion ? shown.map(\.edges).max() ?? 0 : settled.edges
        return shown.filter { look in
            let share = Double(look.edges) / Double(whole)
            if !motion && (!look.top || !look.bottom) { return true }
            if look.grey >= settled.grey + Self.fading { return share < Self.fadingContent }
            return share < (motion ? Self.opening : Self.content)
                || (still && look.picture.unlike(settled.picture) > Self.unlike)
        }
    }

    /// What is wrong, or nothing.
    public func problems(of window: String = "the launcher") -> [String] {
        guard let settled = looks.last, settled.top, settled.bottom, settled.edges > 0 else {
            return [
                "the last frame of the film is not \(window) with what it shows,"
                    + " so the film does not measure it"
            ]
        }
        let partial = partial
        guard let first = partial.first else { return [] }
        return [
            "\(window) showed without all of it in \(partial.count) of \(shown.count) frames,"
                + " first at \(first), \(first.picture.unlike(settled.picture)) pixels unlike"
                + " how it settled with \(settled.edges) edges"
        ]
    }

    /// What a check that found something wrong says: what that is, and the frames
    /// that tell why, as the pictures of a failed check are not at hand to all who
    /// read its log. Nothing when nothing is wrong.
    public func failure(of window: String = "the launcher") -> String? {
        let problems = problems(of: window)
        if problems.isEmpty { return nil }
        let shown = shown
        let few = shown.prefix(12)
        var film = looks.ending
        if !shown.isEmpty {
            film +=
                "; \(shown.count) with \(window)"
                + (few.count < shown.count ? ", the first \(few.count): " : ": ")
                + Self.summary(Array(few))
        } else if let place = looks.last?.place {
            film += "; none with \(window), looked for at \(place)"
        }
        let sketches = [("the first wrong one", partial.first), ("the last", looks.last)]
            .compactMap { which, look in
                look.map(\.picture.sketch).flatMap { $0.isEmpty ? nil : "\n\(which):\n\($0)" }
            }
        return problems.joined(separator: "; ") + " (\(film))" + sketches.joined()
    }

    /// Each frame, one a line.
    public static func summary(_ looks: [ShowLook]) -> String {
        looks.map(\.description).joined(separator: "\n")
    }
}
