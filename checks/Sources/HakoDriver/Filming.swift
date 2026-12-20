import CoreGraphics
import CoreMedia
import Foundation
import ScreenCaptureKit

/// Films the whole screen frame by frame, at half its size and in grey, for
/// a check that does not know beforehand where the launcher will show: once it
/// has shown, each frame is measured where it is (see `ShowLook`).
public final class Filming: NSObject, SCStreamOutput, @unchecked Sendable {
    /// One frame: when the screen showed it, and its grey pixels.
    struct Still {
        let time: Double
        let pixels: [UInt8]
    }

    /// Pixels of the film to a point of the screen, each way.
    static let scale = 2
    private let width: Int
    private let height: Int
    private let lock = NSLock()
    private var stills: [Still] = []
    private var untimed = 0
    private var stream: SCStream?

    private init(width: Int, height: Int) {
        self.width = width
        self.height = height
    }

    /// Starts filming the main display.
    public static func start() async throws -> Filming {
        let content = try await SCShareableContent.excludingDesktopWindows(
            false, onScreenWindowsOnly: false)
        guard let display = content.displays.first else {
            throw CheckFailure("there is no display to film")
        }
        let filming = Filming(width: display.width / scale, height: display.height / scale)
        let configuration = SCStreamConfiguration()
        configuration.width = filming.width
        configuration.height = filming.height
        configuration.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        configuration.pixelFormat = kCVPixelFormatType_32BGRA
        configuration.showsCursor = false
        let stream = SCStream(
            filter: SCContentFilter(display: display, excludingWindows: []),
            configuration: configuration, delegate: nil)
        try stream.addStreamOutput(
            filming, type: .screen, sampleHandlerQueue: DispatchQueue(label: "filming"))
        try await stream.startCapture()
        filming.stream = stream
        return filming
    }

    /// Stops filming, and measures each frame that changed where the launcher
    /// is, at that frame of the screen, in points.
    public func stop(measuring launcher: CGRect) async throws -> [ShowLook] {
        try await stream?.stopCapture()
        let (stills, untimed) = lock.withLock { (self.stills, self.untimed) }
        try check(
            untimed == 0,
            "\(untimed) frames of the film came without the time they were shown")
        return stills.map { ShowLook.measure($0, width: width, in: launcher) }
    }

    /// PROBE: per stripe of 20 points, the edges and the mean grey of the
    /// first frames that show the launcher.
    public func stripes(_ looks: [ShowLook], in launcher: CGRect, count: Int) -> String {
        let stills = lock.withLock { self.stills }
        var lines: [String] = []
        let left = Int(launcher.minX) / Self.scale + 4
        let right = Int(launcher.maxX) / Self.scale - 4
        let top = Int(launcher.minY) / Self.scale
        let bottom = Int(launcher.maxY) / Self.scale
        for (index, still) in stills.enumerated() where index < looks.count && looks[index].shown {
            var parts: [String] = []
            var y0 = top
            while y0 < bottom {
                var edges = 0
                var sum = 0
                var n = 0
                for y in y0..<min(y0 + 10, bottom) {
                    for x in left..<(right - 1) {
                        let a = Int(still.pixels[y * width + x])
                        let b = Int(still.pixels[y * width + x + 1])
                        if abs(a - b) > 40 { edges += 1 }
                        sum += a
                        n += 1
                    }
                }
                parts.append("\(edges)/\(sum / max(n, 1))")
                y0 += 10
            }
            lines.append(String(format: "%.3f ", still.time) + parts.joined(separator: " "))
            if lines.count >= count { break }
        }
        return lines.joined(separator: "\n")
    }

    /// PROBE: writes the frames that show the launcher as PGM files.
    public func dump(_ looks: [ShowLook], to folder: URL, count: Int) throws {
        let stills = lock.withLock { self.stills }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var written = 0
        for (index, still) in stills.enumerated() where index < looks.count && looks[index].shown {
            var data = Data("P5\n\(width) \(height)\n255\n".utf8)
            data.append(contentsOf: still.pixels)
            try data.write(to: folder.appending(path: String(format: "%03d-%.3f.pgm", written, still.time)))
            written += 1
            if written >= count { break }
        }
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
        guard let ticks = info.first?[.displayTime] as? UInt64 else {
            lock.withLock { untimed += 1 }
            return
        }
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        guard let address = CVPixelBufferGetBaseAddress(buffer) else { return }
        let base = address.assumingMemoryBound(to: UInt8.self)
        let rowBytes = CVPixelBufferGetBytesPerRow(buffer)
        let rows = min(height, CVPixelBufferGetHeight(buffer))
        let columns = min(width, CVPixelBufferGetWidth(buffer))
        var pixels = [UInt8](repeating: 255, count: width * height)
        for y in 0..<rows {
            for x in 0..<columns {
                let pixel = base + y * rowBytes + x * 4
                let red = Int(pixel[2]) * 299
                let green = Int(pixel[1]) * 587
                let blue = Int(pixel[0]) * 114
                pixels[y * width + x] = UInt8((red + green + blue) / 1000)
            }
        }
        let still = Still(time: Recording.seconds(ticks), pixels: pixels)
        lock.withLock { stills.append(still) }
    }
}

/// How the place of the launcher looks in one frame of the film: whether the
/// top of it (the input) and the bottom of it (the last rows) stand out from
/// the white desktop behind it, and how many edges of letters and icons it has.
public struct ShowLook: Sendable, CustomStringConvertible {
    public let time: Double
    public let top: Bool
    public let bottom: Bool
    public let edges: Int

    public init(time: Double, top: Bool, bottom: Bool, edges: Int) {
        self.time = time
        self.top = top
        self.bottom = bottom
        self.edges = edges
    }

    /// Some of the launcher is on the screen.
    public var shown: Bool { top || bottom }

    public var description: String {
        String(format: "%.3f top %@ bottom %@ edges %d", time, "\(top)", "\(bottom)", edges)
    }

    /// The launcher stands out from the white desktop where its average grey is
    /// darker than this: the glass is tinted toward black in dark mode.
    static let darker = 160

    static func measure(_ still: Filming.Still, width: Int, in launcher: CGRect) -> ShowLook {
        let scale = Filming.scale
        let left = Int(launcher.minX) / scale + 4
        let right = Int(launcher.maxX) / scale - 4
        let top = Int(launcher.minY) / scale
        let bottom = Int(launcher.maxY) / scale
        let height = still.pixels.count / width
        func grey(_ x: Int, _ y: Int) -> Int {
            guard x >= 0, x < width, y >= 0, y < height else { return 255 }
            return Int(still.pixels[y * width + x])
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
        var edges = 0
        for y in (top + 2)..<(bottom - 2) {
            for x in left..<(right - 1) where abs(grey(x, y) - grey(x + 1, y)) > 40 {
                edges += 1
            }
        }
        return ShowLook(
            time: still.time, top: band(top + 4, top + 26), bottom: band(bottom - 26, bottom - 4),
            edges: edges)
    }
}

/// The verdict on a film of the launcher shown for the first time: from its
/// first frame on the screen, it is as tall as it is once it has settled, and
/// has as much on it.
public struct FirstShowVerdict {
    /// The share of the edges of the settled launcher a frame of it needs to
    /// count as having its content: icons of other apps can come and go.
    static let content = 0.8

    public let looks: [ShowLook]

    public init(_ looks: [ShowLook]) {
        self.looks = looks.sorted { $0.time < $1.time }
    }

    /// The frames of the launcher on the screen.
    public var shown: [ShowLook] { looks.filter(\.shown) }

    /// What is wrong, or nothing.
    public func problems() -> [String] {
        guard let settled = looks.last, settled.top, settled.bottom, settled.edges > 0 else {
            return [
                "the last frame of the film is not the launcher with its list,"
                    + " so the film does not measure it"
            ]
        }
        let partial = shown.filter {
            !$0.top || !$0.bottom || Double($0.edges) < Double(settled.edges) * Self.content
        }
        guard !partial.isEmpty else { return [] }
        let first = partial[0]
        return [
            "the launcher showed without all of it in \(partial.count) of \(shown.count) frames,"
                + " first at \(first) where it settled with \(settled.edges) edges"
        ]
    }

    /// Each frame, one a line.
    public static func summary(_ looks: [ShowLook]) -> String {
        looks.map(\.description).joined(separator: "\n")
    }
}
