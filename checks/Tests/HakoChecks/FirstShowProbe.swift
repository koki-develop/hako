import CoreGraphics
import CoreMedia
import Foundation
import HakoDriver
import ScreenCaptureKit
import Testing

// A probe for DEV-391, not for merge: what the first frames of the launcher
// shown for the first time after Hako starts have in them.

final class Scan: NSObject, SCStreamOutput, @unchecked Sendable {
    let lock = NSLock()
    var rows: [String] = []
    var stream: SCStream?
    let x: Int

    init(x: Int) { self.x = x }

    static func start() async throws -> Scan {
        let content = try await SCShareableContent.excludingDesktopWindows(
            false, onScreenWindowsOnly: false)
        let display = content.displays.first!
        let scan = Scan(x: display.width / 2)
        let configuration = SCStreamConfiguration()
        configuration.width = display.width
        configuration.height = display.height
        configuration.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        configuration.pixelFormat = kCVPixelFormatType_32BGRA
        configuration.showsCursor = false
        let stream = SCStream(
            filter: SCContentFilter(display: display, excludingWindows: []),
            configuration: configuration, delegate: nil)
        try stream.addStreamOutput(scan, type: .screen, sampleHandlerQueue: DispatchQueue(label: "scan"))
        try await stream.startCapture()
        scan.stream = stream
        return scan
    }

    func stop() async -> [String] {
        try? await stream?.stopCapture()
        return lock.withLock { rows }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
            let info = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false)
                as? [[SCStreamFrameInfo: Any]],
            let status = info.first?[.status] as? Int, SCFrameStatus(rawValue: status) == .complete,
            let buffer = CMSampleBufferGetImageBuffer(sample)
        else { return }
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        let base = CVPixelBufferGetBaseAddress(buffer)!.assumingMemoryBound(to: UInt8.self)
        let rowBytes = CVPixelBufferGetBytesPerRow(buffer)
        let height = CVPixelBufferGetHeight(buffer)
        let width = CVPixelBufferGetWidth(buffer)
        func lum(_ x: Int, _ y: Int) -> Int {
            let p = base + y * rowBytes + x * 4
            return (Int(p[2]) * 299 + Int(p[1]) * 587 + Int(p[0]) * 114) / 1000
        }
        // Rows of the middle column that differ from the black desktop, below the menu bar.
        var first = -1
        var last = -1
        var lit = 0
        for y in 40..<height where lum(x, y) > 40 {
            if first < 0 { first = y }
            last = y
            lit += 1
        }
        // Edges (letters, icons) in the band of the launcher.
        var edges = 0
        if first >= 0 {
            for y in stride(from: first, through: last, by: 2) {
                for xx in stride(from: max(0, x - 375), to: min(width - 3, x + 375), by: 1)
                where abs(lum(xx, y) - lum(xx + 2, y)) > 60 {
                    edges += 1
                }
            }
        }
        let ticks = info.first?[.displayTime] as? UInt64 ?? 0
        let t = Scan.seconds(ticks)
        let row = String(format: "%.3f top %d bottom %d lit %d edges %d", t, first, last, lit, edges)
        lock.withLock { rows.append(row) }
    }

    static func seconds(_ ticks: UInt64) -> Double {
        var base = mach_timebase_info_data_t()
        mach_timebase_info(&base)
        return Double(ticks) * Double(base.numer) / Double(base.denom) / 1_000_000_000
    }
}

extension Checks {
    @Suite struct FirstShowProbe {
        @Test("probe: the first show after start", arguments: [5.0, 5.01, 5.02, 5.03])
        func firstShow(_ delay: Double) async throws {
            try await withHako { hako in
                let started = Recording.now()
                let scan = try await Scan.start()
                var sizes: [String] = []
                var last = ""
                func note() {
                    let f = Launcher.anyWindow(of: hako)?.frame
                    let shown = Launcher.window(of: hako) != nil
                    let s = f.map { "\($0.minX) \($0.minY) \($0.width)x\($0.height) shown \(shown)" } ?? "none"
                    if s != last {
                        sizes.append(String(format: "%.3f ", Recording.now()) + s)
                        last = s
                    }
                }
                while Recording.now() - started < delay {
                    note()
                    try await Task.sleep(for: .milliseconds(10))
                }
                let pressed = Recording.now()
                try await Keyboard.optionSpace()
                while Recording.now() - pressed < 3 {
                    note()
                    try await Task.sleep(for: .milliseconds(5))
                }
                let rows = await scan.stop()
                say("PROBE delay \(delay) started \(started) pressed \(pressed)")
                for s in sizes { say("PROBE size \(s)") }
                var previous = ""
                for r in rows {
                    let rest = r.split(separator: " ", maxSplits: 1).last.map(String.init) ?? ""
                    if rest != previous { say("PROBE frame \(r)") }
                    previous = rest
                }
                try await Keyboard.press(.escape)
            }
        }
    }
}
