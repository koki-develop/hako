// A probe, not for merge (DEV-408). film <x> <y> <w> <h> <seconds> <out>: every
// frame of that part of the screen that changed: its time (Double, seconds
// since 1970), then its grey pixels. The first line says the size.
import AppKit
import ScreenCaptureKit

let a = CommandLine.arguments
let rect = CGRect(x: Double(a[1])!, y: Double(a[2])!, width: Double(a[3])!, height: Double(a[4])!)
let scale = Int(NSScreen.main!.backingScaleFactor)
final class Out: NSObject, SCStreamOutput {
  var data = Data("\(Int(rect.width) * scale) \(Int(rect.height) * scale)\n".utf8)
  func stream(_ s: SCStream, didOutputSampleBuffer b: CMSampleBuffer, of t: SCStreamOutputType) {
    guard
      let i = CMSampleBufferGetSampleAttachmentsArray(b, createIfNecessary: false)
        as? [[SCStreamFrameInfo: Any]],
      let st = i.first?[.status] as? Int, SCFrameStatus(rawValue: st) == .complete,
      let p = CMSampleBufferGetImageBuffer(b), let ticks = i.first?[.displayTime] as? UInt64
    else { return }
    var tb = mach_timebase_info_data_t()
    mach_timebase_info(&tb)
    let ago = Double(mach_absolute_time()) - Double(ticks)
    var time = Date().timeIntervalSince1970 - ago * Double(tb.numer) / Double(tb.denom) / 1e9
    data.append(Data(bytes: &time, count: 8))
    CVPixelBufferLockBaseAddress(p, .readOnly)
    let base = CVPixelBufferGetBaseAddress(p)!.assumingMemoryBound(to: UInt8.self)
    let row = CVPixelBufferGetBytesPerRow(p)
    for y in 0..<CVPixelBufferGetHeight(p) {
      for x in 0..<CVPixelBufferGetWidth(p) { data.append(base[y * row + x * 4 + 1]) }
    }
    CVPixelBufferUnlockBaseAddress(p, .readOnly)
  }
}
let out = Out()
let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
let c = SCStreamConfiguration()
c.sourceRect = rect
c.width = Int(rect.width) * scale
c.height = Int(rect.height) * scale
c.minimumFrameInterval = CMTime(value: 1, timescale: 120)
c.showsCursor = false
c.pixelFormat = kCVPixelFormatType_32BGRA
let s = SCStream(
  filter: SCContentFilter(display: content.displays[0], excludingWindows: []), configuration: c,
  delegate: nil)
try s.addStreamOutput(out, type: .screen, sampleHandlerQueue: DispatchQueue(label: "film"))
try await s.startCapture()
try await Task.sleep(for: .seconds(Double(a[5])!))
try await s.stopCapture()
try out.data.write(to: URL(fileURLWithPath: a[6]))
