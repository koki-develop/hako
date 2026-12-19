// A probe, not for merge: records, frame by frame, how many dark and light
// pixels one box of the screen has, with the wall-clock time each frame came.
// usage: capture <seconds> <x> <y> <width> <height>   (points, top-left origin)
import AppKit
import CoreMedia
import ScreenCaptureKit

let args = CommandLine.arguments.dropFirst().map { Double($0)! }
let (seconds, bx, by, bw, bh) = (args[0], Int(args[1]), Int(args[2]), Int(args[3]), Int(args[4]))

func log(_ s: String) {
    let t = String(format: "%.3f", Date().timeIntervalSince1970)
    print("\(t) \(s)"); fflush(stdout)
}

final class Output: NSObject, SCStreamOutput, SCStreamDelegate {
    var frames = 0
    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let raw = attachments.first?[.status] as? Int,
              SCFrameStatus(rawValue: raw) == .complete,
              let buffer = CMSampleBufferGetImageBuffer(sample) else { return }
        frames += 1
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        let w = CVPixelBufferGetWidth(buffer), h = CVPixelBufferGetHeight(buffer)
        let row = CVPixelBufferGetBytesPerRow(buffer)
        let base = CVPixelBufferGetBaseAddress(buffer)!.assumingMemoryBound(to: UInt8.self)
        var dark = 0, light = 0, sum = 0, n = 0
        for y in max(by, 0)..<min(by + bh, h) {
            for x in max(bx, 0)..<min(bx + bw, w) {
                let p = base + y * row + x * 4
                let lum = (Int(p[2]) * 299 + Int(p[1]) * 587 + Int(p[0]) * 114) / 1000
                sum += lum; n += 1
                if lum < 90 { dark += 1 } else if lum > 200 { light += 1 }
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer, .readOnly)
        log("frame \(frames) dark=\(dark) light=\(light) mean=\(n > 0 ? sum / n : -1)")
    }
    func stream(_ stream: SCStream, didStopWithError error: Error) { log("stopped \(error)") }
}

let output = Output()
var stream: SCStream?
Task {
    do {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
        guard let display = content.displays.first else { log("no display"); exit(1) }
        let config = SCStreamConfiguration()
        config.width = display.width
        config.height = display.height
        config.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        config.pixelFormat = kCVPixelFormatType_32BGRA
        config.queueDepth = 8
        config.showsCursor = false
        let s = SCStream(filter: SCContentFilter(display: display, excludingWindows: []), configuration: config, delegate: output)
        try s.addStreamOutput(output, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
        try await s.startCapture()
        stream = s
        log("capturing \(display.width)x\(display.height) box \(bx),\(by) \(bw)x\(bh)")
    } catch {
        log("capture failed \(error)")
        exit(1)
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { exit(0) }
RunLoop.main.run()
