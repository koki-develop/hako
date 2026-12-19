// Reads a screen recording and prints, run by run, what the middle of the
// screen shows: M magenta, W white, O anything else.
import AVFoundation
import CoreImage

let url = URL(fileURLWithPath: CommandLine.arguments[1])
let asset = AVURLAsset(url: url)
let track = asset.tracks(withMediaType: .video)[0]
print("size \(track.naturalSize) fps \(track.nominalFrameRate)")
let reader = try! AVAssetReader(asset: asset)
let output = AVAssetReaderTrackOutput(track: track, outputSettings: [
    kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA])
reader.add(output)
reader.startReading()
var runs: [(String, Int, Double)] = []
while let sample = output.copyNextSampleBuffer() {
    guard let buffer = CMSampleBufferGetImageBuffer(sample) else { continue }
    let t = CMSampleBufferGetPresentationTimeStamp(sample).seconds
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
    if let last = runs.last, last.0 == c { runs[runs.count - 1].1 += 1 } else { runs.append((c, 1, t)) }
}
print("status \(reader.status.rawValue) \(String(describing: reader.error))")
for r in runs { print(String(format: "%@ x%d at %.3f", r.0, r.1, r.2)) }
