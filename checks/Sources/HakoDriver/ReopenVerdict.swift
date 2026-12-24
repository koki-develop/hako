import CoreGraphics
import Foundation

/// One frame of the screen that changed: how bright the input of the launcher is
/// on average, and how many pixels of its text area are an edge of a letter.
public struct Frame: Sendable, CustomStringConvertible, FilmedFrame {
    /// When the screen showed it, in the seconds of `Frame.now()`.
    public let time: Double
    public let cameAt: Double
    public let brightness: Int
    public let edges: Int

    public init(time: Double, cameAt: Double, brightness: Int, edges: Int) {
        self.time = time
        self.cameAt = cameAt
        self.brightness = brightness
        self.edges = edges
    }

    public var look: Look { Look(brightness: brightness, edges: edges) }

    public var description: String {
        String(format: "%.3f (came %.3f) %d %d", time, cameAt, brightness, edges)
    }

    /// The time of the clock frames are timed by, in seconds.
    public static func now() -> Double { ScreenStream.now() }

    /// Records the screen while `body` runs, and measures the input of a launcher
    /// at that left edge, top and width in each frame that changed (see `Look`).
    /// A frame is a pixel to a point of the display.
    public static func record<Outcome>(
        left: Int, top: Int, width: Int, while body: () async throws -> Outcome
    ) async throws -> (shots: [Frame], outcome: Outcome) {
        let measure = { @Sendable (shown: ScreenFrame) in
            let look = Look.measure(shown, left: left, top: top, width: width)
            return Frame(
                time: shown.time, cameAt: shown.cameAt, brightness: look.brightness,
                edges: look.edges)
        }
        return try await Film.take("the recording", scale: 1, keep: measure) { _ in
            try await body()
        }
    }
}

/// How the input of the launcher looks at one moment: how bright it is on
/// average, and how many pixels of its text area are an edge of a letter. The
/// text area starts past the placeholder and the caret of an empty input, so an
/// empty input has no letters there.
public struct Look: Sendable, CustomStringConvertible {
    public let brightness: Int
    public let edges: Int

    public init(brightness: Int, edges: Int) {
        self.brightness = brightness
        self.edges = edges
    }

    /// The launcher is there: its input is brighter than this on average, and the
    /// desktop behind it on the runner is dark.
    public var bright: Bool { brightness >= 128 }
    /// The input has text: at least this many edges of letters.
    public var text: Bool { edges >= 20 }

    public var description: String { "brightness \(brightness), edges \(edges)" }

    /// Measures the input of a launcher at that left edge, top and width, in a
    /// frame whose pixels are a point of the screen.
    static func measure(_ frame: ScreenFrame, left: Int, top: Int, width: Int) -> Look {
        func luminance(_ x: Int, _ y: Int) -> Int { frame.brightness(x, y) / 1000 }
        var sum = 0
        var count = 0
        var edges = 0
        for y in (top + 4)..<(top + 56) {
            for x in (left + 4)..<(left + width - 4) {
                sum += luminance(x, y)
                count += 1
            }
        }
        for y in (top + 12)..<(top + 48) {
            for x in (left + 90)..<(left + width - 24)
            where abs(luminance(x, y) - luminance(x + 2, y)) > 80 {
                edges += 1
            }
        }
        return Look(brightness: sum / max(count, 1), edges: edges)
    }

    /// Measures the input of a launcher at that left edge, top and width in a
    /// picture of the whole main display, drawn a point to a pixel as the
    /// recording sees it.
    public static func measure(picture url: URL, left: Int, top: Int, width: Int) throws -> Look {
        let display = CGDisplayBounds(CGMainDisplayID())
        let drawn = try DrawnPicture(
            url, size: (Int(display.width), Int(display.height)),
            order: CGImageAlphaInfo.premultipliedFirst.rawValue
                | CGBitmapInfo.byteOrder32Little.rawValue)
        return drawn.pixels.withUnsafeBufferPointer { buffer in
            let now = ScreenStream.now()
            return measure(
                ScreenFrame(
                    time: now, cameAt: now, pixels: buffer.baseAddress!,
                    rowBytes: drawn.width * 4, width: drawn.width, height: drawn.height),
                left: left, top: top, width: width)
        }
    }
}

/// Whether a recording shows the launcher shown again with none of the text it
/// was hidden with. The launcher is gone from the first frame without text after
/// the check went to hide it, and any text from then on is wrong. The time macOS
/// lists no launcher any more does not tell that, as the screen still shows it
/// for a frame or two after. The recording sends a frame only when the screen
/// changes, so the dark desktop behind the hidden launcher may come as one frame
/// or none: a picture taken while it is hidden shows it instead, and the launcher
/// is gone by then at the latest.
public struct ReopenVerdict {
    /// The frames before it was gone with the launcher and its text: none means
    /// the recording does not measure the launcher.
    public let withTextBefore: Int
    /// The frames from the time it was gone that had text, the dimmer frames of
    /// the launcher fading in included.
    public let withText: Int
    /// When the first of those was, in seconds from the time the check went to
    /// press Option+Space: less than 0 while the launcher was hidden.
    public let firstText: Double?
    /// The frames of the launcher from the time the check went to press
    /// Option+Space.
    public let shownAgain: Int
    /// Where the launcher was, while it was hidden.
    public let whileHidden: Look
    /// The whole recording, in words: how it ended, when the check did what, and
    /// the brightness and edges of the frames, with how many in a row had each.
    public let recording: String

    /// The times are the ones the check took: before it hid the launcher, after
    /// it took the picture `whileHidden` is measured in, and before it pressed
    /// Option+Space to show it again.
    public init(
        _ frames: [Frame], hidingAt: Double, pictureAt: Double, pressedAt: Double,
        whileHidden: Look
    ) {
        let withoutText = frames.filter { $0.time >= hidingAt && !$0.look.text }.map(\.time)
        let goneAt = min(withoutText.min() ?? pictureAt, pictureAt)
        let textAgain = frames.filter { $0.time >= goneAt && $0.look.text }.map(\.time)
        withTextBefore =
            frames.filter { $0.time < goneAt && $0.look.bright && $0.look.text }.count
        withText = textAgain.count
        firstText = textAgain.min().map { $0 - pressedAt }
        shownAgain = frames.filter { $0.time >= pressedAt && $0.look.bright }.count
        self.whileHidden = whileHidden
        recording =
            frames.ending
            + String(
                format: "; the launcher hidden at %.3f, the picture %.2f s after that,"
                    + " Option+Space %.2f s after it; brightness and edges, in seconds from then: ",
                hidingAt, pictureAt - hidingAt, pressedAt - hidingAt)
            + Self.summary(frames, from: hidingAt)
    }

    /// What is wrong, for the launcher hidden that way, or nothing.
    public func problems(hiddenBy way: String) -> [String] {
        var problems: [String] = []
        if withTextBefore == 0 {
            problems.append(
                "the recording did not see the text before the launcher was hidden by \(way),"
                    + " so it does not measure the launcher")
        }
        if whileHidden.bright || whileHidden.text {
            problems.append(
                "the launcher is still on the screen while it is hidden by \(way)"
                    + " (where it was: \(whileHidden))")
        }
        if let firstText {
            problems.append(
                "the launcher shown again after \(way) had the text it was hidden with,"
                    + " in \(withText) frames, the first "
                    + String(format: "%.2f", firstText)
                    + " s after the check turned to Option+Space,"
                    + " with \(shownAgain) frames of the launcher"
                    + " recorded after it was shown again")
        }
        if shownAgain == 0 {
            problems.append("the recording did not see the launcher shown again after \(way)")
        }
        return problems
    }

    /// What a check that found something wrong says: what that is, and the
    /// recording. Nothing when nothing is wrong.
    public func failure(hiddenBy way: String) -> String? {
        let problems = problems(hiddenBy: way)
        return problems.isEmpty ? nil : problems.joined(separator: "; ") + " (\(recording))"
    }

    private static func summary(_ frames: [Frame], from start: Double) -> String {
        var runs: [(first: Frame, count: Int)] = []
        for frame in frames {
            if let last = runs.last?.first, last.brightness == frame.brightness,
                last.edges == frame.edges
            {
                runs[runs.count - 1].count += 1
            } else {
                runs.append((frame, 1))
            }
        }
        return runs.map { first, count in
            String(format: "%.2f s (came %.2f s) ", first.time - start, first.cameAt - start)
                + "\(first.brightness) \(first.edges) x\(count)"
        }.joined(separator: ", ")
    }
}
