import CoreMedia
import Foundation
import ScreenCaptureKit

/// One frame of the main display that changed, for as long as the function it
/// is handed to runs.
struct ScreenFrame {
    /// When the screen showed it, in the seconds of `ScreenStream.now()`.
    /// Frames can wait in the queue while the ones before them are measured, so
    /// this is not when the frame arrived.
    let time: Double
    /// Its pixels, in BGRA.
    let pixels: UnsafePointer<UInt8>
    let rowBytes: Int
    let width: Int
    let height: Int

    /// How bright a pixel is, from 0 to 255 in thousandths.
    func brightness(_ x: Int, _ y: Int) -> Int {
        let pixel = pixels + y * rowBytes + x * 4
        return Int(pixel[2]) * 299 + Int(pixel[1]) * 587 + Int(pixel[0]) * 114
    }
}

/// The frames of the main display as macOS shows them, handed one by one to
/// what measures or keeps them (see `Film`).
final class ScreenStream: NSObject, SCStreamOutput, @unchecked Sendable {
    /// What the frames are for, in the errors: "the film".
    private let name: String
    private let take: @Sendable (ScreenFrame) -> Void
    private let lock = NSLock()
    /// The frames that came without the time the screen showed them, and were
    /// left out.
    private var untimed = 0
    private var stream: SCStream?

    private init(name: String, take: @escaping @Sendable (ScreenFrame) -> Void) {
        self.name = name
        self.take = take
    }

    /// Starts the stream, with a pixel to `scale` points of the display each
    /// way, and hands each frame to `take`, one at a time.
    static func start(
        _ name: String, scale: Int, take: @escaping @Sendable (ScreenFrame) -> Void
    ) async throws -> ScreenStream {
        let output = ScreenStream(name: name, take: take)
        let content = try await SCShareableContent.excludingDesktopWindows(
            false, onScreenWindowsOnly: false)
        guard let display = content.displays.first else {
            throw CheckFailure("there is no display for \(name)")
        }
        let configuration = SCStreamConfiguration()
        configuration.width = display.width / scale
        configuration.height = display.height / scale
        configuration.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        configuration.pixelFormat = kCVPixelFormatType_32BGRA
        configuration.showsCursor = false
        let stream = SCStream(
            filter: SCContentFilter(display: display, excludingWindows: []),
            configuration: configuration, delegate: nil)
        try stream.addStreamOutput(
            output, type: .screen, sampleHandlerQueue: DispatchQueue(label: name))
        try await stream.startCapture()
        output.stream = stream
        return output
    }

    /// Stops the stream. A frame without the time the screen showed it cannot
    /// be told from the ones before or after a time the check took, so the stop
    /// fails when there was one.
    func stop() async throws {
        try await stream?.stopCapture()
        let untimed = lock.withLock { self.untimed }
        try check(
            untimed == 0, "\(untimed) frames of \(name) came without the time they were shown")
    }

    /// The time of the clock frames are timed by, in seconds.
    static func now() -> Double {
        seconds(mach_absolute_time())
    }

    private static func seconds(_ ticks: UInt64) -> Double {
        var base = mach_timebase_info_data_t()
        mach_timebase_info(&base)
        return Double(ticks) * Double(base.numer) / Double(base.denom) / 1_000_000_000
    }

    func stream(
        _ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer,
        of type: SCStreamOutputType
    ) {
        let arrived = Self.now()
        if type == .screen {
            let info =
                CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false)
                as? [[SCStreamFrameInfo: Any]]
            let status = info?.first?[.status] as? Int ?? -1
            let shown = (info?.first?[.displayTime] as? UInt64).map(Self.seconds) ?? 0
            let rects = (info?.first?[.dirtyRects] as? [NSDictionary] ?? []).compactMap {
                CGRect(dictionaryRepresentation: $0 as CFDictionary)
            }
            Trial.note(
                String(
                    format: "arrived %.3f shown %.3f status %d dirty %@", arrived, shown, status,
                    "\(rects.prefix(6))"))
        }
        defer { if type == .screen { Trial.note(String(format: "  done %.3f", Self.now())) } }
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
        take(
            ScreenFrame(
                time: Self.seconds(ticks), pixels: address.assumingMemoryBound(to: UInt8.self),
                rowBytes: CVPixelBufferGetBytesPerRow(buffer),
                width: CVPixelBufferGetWidth(buffer), height: CVPixelBufferGetHeight(buffer)))
    }
}
