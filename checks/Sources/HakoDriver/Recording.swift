import CoreMedia
import Foundation
import ScreenCaptureKit

/// One frame of the screen that changed: how bright the input of the launcher is
/// on average, and how many pixels of its text area are an edge of a letter.
public struct Frame: Sendable, CustomStringConvertible {
    public let time: Double
    public let brightness: Int
    public let edges: Int

    public var description: String {
        String(format: "%.3f %d %d", time, brightness, edges)
    }
}

/// Records the screen frame by frame and measures the input of the launcher in
/// each frame. The text area starts past the placeholder and the caret of an
/// empty input, so an empty input has no letters there. Points are pixels on the
/// runner's display.
public final class Recording: NSObject, SCStreamOutput, @unchecked Sendable {
    private let left: Int
    private let top: Int
    private let width: Int
    private let lock = NSLock()
    private var frames: [Frame] = []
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

    /// Stops recording, and returns the frames that changed.
    public func stop() async throws -> [Frame] {
        try await stream?.stopCapture()
        lock.lock()
        defer { lock.unlock() }
        return frames
    }

    public func stream(
        _ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType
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
        let row = CVPixelBufferGetBytesPerRow(buffer)
        let base = address.assumingMemoryBound(to: UInt8.self)
        func luminance(_ x: Int, _ y: Int) -> Int {
            let pixel = base + y * row + x * 4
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
            for x in (left + 90)..<(left + width - 24) where abs(luminance(x, y) - luminance(x + 2, y)) > 80 {
                edges += 1
            }
        }
        let frame = Frame(
            time: Date().timeIntervalSince1970, brightness: sum / max(count, 1), edges: edges)
        lock.lock()
        frames.append(frame)
        lock.unlock()
    }
}

/// Whether a recording shows the launcher shown again with none of the text it
/// was hidden with.
public struct ReopenVerdict {
    /// A frame shows the launcher when its input is brighter than this on
    /// average: the desktop behind it on the runner is dark.
    public static let shownBrightness = 128
    /// A frame shows text in the input when it has at least this many edges of
    /// letters.
    public static let textEdges = 20

    /// How far the recording got: 1 when it saw the launcher with the text, 2 when
    /// it then saw the dark desktop without a letter, 3 when it then saw the
    /// launcher again.
    public let phase: Int
    /// The frames of the launcher shown again.
    public let shownAgain: Int
    /// The frames from the time it was hidden that had text.
    public let withText: Int

    /// Before: the launcher with the text. Hidden: the dark desktop, without a
    /// letter. After: the launcher again. From the time it is hidden, no frame may
    /// have text, the dimmer frames of the launcher fading in included.
    public init(_ frames: [Frame]) {
        var phase = 0
        var shownAgain = 0
        var withText = 0
        for frame in frames {
            let bright = frame.brightness >= Self.shownBrightness
            let text = frame.edges >= Self.textEdges
            switch phase {
            case 0 where bright && text:
                phase = 1
                continue
            case 1 where !bright && !text:
                phase = 2
                continue
            case 0, 1:
                continue
            default:
                break
            }
            if text { withText += 1 }
            if bright {
                phase = 3
                shownAgain += 1
            }
        }
        self.phase = phase
        self.shownAgain = shownAgain
        self.withText = withText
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
