// A probe, not for merge: records what the middle of the screen shows, frame by
// frame, with the wall-clock time each frame arrived: M magenta, W white, O else.
import AppKit
import CoreMedia
import ScreenCaptureKit

func log(_ s: String) {
    let t = String(format: "%.3f", Date().timeIntervalSince1970)
    print("\(t) \(s)"); fflush(stdout)
}

final class Output: NSObject, SCStreamOutput, SCStreamDelegate {
    var last = ""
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
        var m = 0, wh = 0, n = 0
        for y in stride(from: h / 2 - 50, to: h / 2 + 50, by: 5) {
            for x in stride(from: w / 2 - 50, to: w / 2 + 50, by: 5) {
                let p = base + y * row + x * 4
                let b = Int(p[0]), g = Int(p[1]), r = Int(p[2])
                n += 1
                if r > 200 && b > 200 && g < 60 { m += 1 } else if r > 230 && g > 230 && b > 230 { wh += 1 }
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer, .readOnly)
        let c = m * 2 > n ? "M" : (wh * 2 > n ? "W" : "O")
        log("frame \(frames) \(c)")
        last = c
    }
    func stream(_ stream: SCStream, didStopWithError error: Error) { log("stopped \(error)") }
}

let output = Output()
var stream: SCStream?
Task {
    do {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
        guard let display = content.displays.first else { log("no display"); exit(1) }
        let filter = SCContentFilter(display: display, excludingWindows: [])
        let config = SCStreamConfiguration()
        config.width = display.width
        config.height = display.height
        config.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        config.pixelFormat = kCVPixelFormatType_32BGRA
        config.queueDepth = 8
        config.showsCursor = false
        let s = SCStream(filter: filter, configuration: config, delegate: output)
        try s.addStreamOutput(output, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
        try await s.startCapture()
        stream = s
        log("capturing \(display.width)x\(display.height)")
    } catch {
        log("capture failed \(error)")
        exit(1)
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + Double(CommandLine.arguments[1])!) { log("capture end"); exit(0) }
RunLoop.main.run()
