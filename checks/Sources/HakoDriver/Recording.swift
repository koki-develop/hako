import CoreGraphics
import CoreMedia
import Foundation
import ImageIO
import ScreenCaptureKit

/// One frame of the screen that changed: how bright the input of the launcher is
/// on average, and how many pixels of its text area are an edge of a letter.
public struct Frame: Sendable, CustomStringConvertible {
    /// When the screen showed it, in the seconds of `Recording.now()`.
    public let time: Double
    public let brightness: Int
    public let edges: Int

    public init(time: Double, brightness: Int, edges: Int) {
        self.time = time
        self.brightness = brightness
        self.edges = edges
    }

    public var look: Look { Look(brightness: brightness, edges: edges) }

    public var description: String {
        String(format: "%.3f %d %d", time, brightness, edges)
    }
}

/// Records the screen frame by frame and measures the input of the launcher in
/// each frame (see `Look`). A frame is a pixel to a point of the display.
public final class Recording: NSObject, SCStreamOutput, @unchecked Sendable {
    private let left: Int
    private let top: Int
    private let width: Int
    private let lock = NSLock()
    private var frames: [Frame] = []
    /// The frames that came without the time the screen showed them, and were
    /// left out.
    private var untimed = 0
    private var stream: SCStream?

    private init(left: Int, top: Int, width: Int) {
        self.left = left
        self.top = top
        self.width = width
    }

    /// Starts recording the screen, measuring the input of a launcher at that
    /// left edge, top and width.
    public static func start(left: Int, top: Int, width: Int) async throws -> Recording {
        let recording = Recording(left: left, top: top, width: width)
        let content = try await SCShareableContent.excludingDesktopWindows(
            false, onScreenWindowsOnly: false)
        guard let display = content.displays.first else {
            throw CheckFailure("there is no display to record")
        }
        let configuration = SCStreamConfiguration()
        configuration.width = display.width
        configuration.height = display.height
        configuration.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        configuration.pixelFormat = kCVPixelFormatType_32BGRA
        configuration.showsCursor = false
        let stream = SCStream(
            filter: SCContentFilter(display: display, excludingWindows: []),
            configuration: configuration, delegate: nil)
        try stream.addStreamOutput(
            recording, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
        try await stream.startCapture()
        recording.stream = stream
        return recording
    }

    /// The time of the clock frames are timed by, in seconds.
    public static func now() -> Double {
        seconds(mach_absolute_time())
    }

    private static func seconds(_ ticks: UInt64) -> Double {
        var base = mach_timebase_info_data_t()
        mach_timebase_info(&base)
        return Double(ticks) * Double(base.numer) / Double(base.denom) / 1_000_000_000
    }

    /// Stops recording, and returns the frames that changed. A frame without the
    /// time the screen showed it would be counted on the wrong side of a time
    /// the check took, so the recording fails instead.
    public func stop() async throws -> [Frame] {
        try await stream?.stopCapture()
        let (frames, untimed) = lock.withLock { (self.frames, self.untimed) }
        try check(
            untimed == 0,
            "\(untimed) frames of the recording came without the time they were shown")
        return frames
    }

    public func stream(
        _ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer,
        of type: SCStreamOutputType
    ) {
        guard type == .screen,
            let info = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false)
                as? [[SCStreamFrameInfo: Any]],
            let status = info.first?[.status] as? Int, SCFrameStatus(rawValue: status) == .complete,
            let buffer = CMSampleBufferGetImageBuffer(sample)
        else { return }
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        guard let address = CVPixelBufferGetBaseAddress(buffer) else { return }
        let look = Look.measure(
            address.assumingMemoryBound(to: UInt8.self),
            rowBytes: CVPixelBufferGetBytesPerRow(buffer), left: left, top: top, width: width)
        // Frames can wait in the queue while the ones before them are measured,
        // so a frame is timed by when the screen showed it, not when it arrived.
        guard let ticks = info.first?[.displayTime] as? UInt64 else {
            lock.withLock { untimed += 1 }
            return
        }
        let frame = Frame(time: Self.seconds(ticks), brightness: look.brightness, edges: look.edges)
        lock.withLock { frames.append(frame) }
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

    /// Measures the input of a launcher at that left edge, top and width, in BGRA
    /// pixels whose size is a point of the screen.
    static func measure(
        _ base: UnsafePointer<UInt8>, rowBytes: Int, left: Int, top: Int, width: Int
    ) -> Look {
        func luminance(_ x: Int, _ y: Int) -> Int {
            let pixel = base + y * rowBytes + x * 4
            return (Int(pixel[2]) * 299 + Int(pixel[1]) * 587 + Int(pixel[0]) * 114) / 1000
        }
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
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
            let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { throw CheckFailure("cannot read \(url.path)") }
        let display = CGDisplayBounds(CGMainDisplayID())
        let size = (width: Int(display.width), height: Int(display.height))
        var pixels = [UInt8](repeating: 0, count: size.width * size.height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer in
            guard
                let context = CGContext(
                    data: buffer.baseAddress, width: size.width, height: size.height,
                    bitsPerComponent: 8, bytesPerRow: size.width * 4,
                    space: CGColorSpace(name: CGColorSpace.sRGB)!,
                    bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue
                        | CGBitmapInfo.byteOrder32Little.rawValue)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: size.width, height: size.height))
            return true
        }
        try check(drawn, "cannot read the pixels of \(url.path)")
        return pixels.withUnsafeBufferPointer { buffer in
            measure(
                buffer.baseAddress!, rowBytes: size.width * 4, left: left, top: top,
                width: width)
        }
    }
}

/// Whether a recording shows the launcher shown again with none of the text it
/// was hidden with. The frames are cut by the times the check took itself: when
/// it saw the launcher hidden, and when it pressed Option+Space to show it again.
/// The recording sends a frame only when the screen changes, so the dark desktop
/// behind the hidden launcher may come as one frame or none: a picture taken
/// while it is hidden shows it instead.
public struct ReopenVerdict {
    /// The frames before it was hidden with the launcher and its text: none means
    /// the recording does not measure the launcher.
    public let withTextBefore: Int
    /// The frames from the time it was hidden that had text, the dimmer frames
    /// of the launcher fading in included.
    public let withText: Int
    /// The frames of the launcher from the time Option+Space was pressed.
    public let shownAgain: Int
    /// Where the launcher was, while it was hidden.
    public let whileHidden: Look

    public init(_ frames: [Frame], hiddenAt: Double, pressedAt: Double, whileHidden: Look) {
        let before = frames.filter { $0.time < hiddenAt }.map(\.look)
        let after = frames.filter { $0.time >= hiddenAt }
        withTextBefore = before.filter { $0.bright && $0.text }.count
        withText = after.filter { $0.look.text }.count
        shownAgain = after.filter { $0.time >= pressedAt && $0.look.bright }.count
        self.whileHidden = whileHidden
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
        if withText > 0 {
            problems.append(
                "the launcher shown again after \(way) had the text it was hidden with,"
                    + " in \(withText) frames, with \(shownAgain) frames of the launcher"
                    + " recorded after it was shown again")
        }
        if shownAgain == 0 {
            problems.append("the recording did not see the launcher shown again after \(way)")
        }
        return problems
    }

    /// The brightness and edges of the frames, with how many frames in a row had
    /// each.
    public static func summary(_ frames: [Frame]) -> String {
        var runs: [(String, Int)] = []
        for frame in frames {
            let key = "\(frame.brightness) \(frame.edges)"
            if let last = runs.last, last.0 == key {
                runs[runs.count - 1].1 += 1
            } else {
                runs.append((key, 1))
            }
        }
        return runs.map { "\($0.0) x\($0.1)" }.joined(separator: ", ")
    }
}
