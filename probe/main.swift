// Which question to ImageIO tells an image that is cut off from a whole one.
import AppKit
import ImageIO

func noise(_ w: Int, _ h: Int) -> CGImage {
    let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    let p = c.data!.assumingMemoryBound(to: UInt8.self)
    var x: UInt32 = 7
    for i in 0..<(w * h * 4) { x = x &* 1664525 &+ 1013904223; p[i] = w > 100 ? UInt8(x >> 24) : UInt8((i / 40) % 256) }
    return c.makeImage()!
}
func made(_ i: CGImage, _ form: String) -> Data? {
    let d = NSMutableData()
    guard let to = CGImageDestinationCreateWithData(d, form as CFString, 1, nil) else { return nil }
    CGImageDestinationAddImage(to, i, nil)
    return CGImageDestinationFinalize(to) ? d as Data : nil
}
func asked(_ s: CGImageSource) -> String {
    "\(CGImageSourceGetStatus(s).rawValue)/\(CGImageSourceGetCount(s) > 0 ? CGImageSourceGetStatusAtIndex(s, 0).rawValue : 99)"
}
func incremental(_ d: Data, _ final: Bool) -> CGImageSource {
    let s = CGImageSourceCreateIncremental(nil)
    CGImageSourceUpdateData(s, d as CFData, final)
    return s
}
func look(_ name: String, _ d: Data) {
    var out = [String]()
    if let s = CGImageSourceCreateWithData(d as CFData, nil) {
        out.append("data=\(asked(s))")
        _ = CGImageSourceCopyPropertiesAtIndex(s, 0, nil)
        out.append("props=\(asked(s))")
        let i = CGImageSourceCreateImageAtIndex(s, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
        let bytes = i?.dataProvider?.data
        out.append("decoded=\(asked(s)) image=\(i != nil) bytes=\(bytes.map { CFDataGetLength($0) } ?? -1)")
        let t = CGImageSourceCreateThumbnailAtIndex(s, 0, [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: 900] as CFDictionary)
        out.append("small=\(t != nil)")
    } else { out.append("no source") }
    for final in [true, false] {
        let s = incremental(d, final)
        out.append("inc-\(final)=\(asked(s))")
        let i = CGImageSourceCreateImageAtIndex(s, 0, nil)
        _ = i?.dataProvider?.data
        out.append("then=\(asked(s))")
    }
    print(name.padding(toLength: 34, withPad: " ", startingAt: 0), out.joined(separator: " "))
}
print(ProcessInfo.processInfo.operatingSystemVersionString, "0 complete, -1 incomplete, -2 reading header, -3 unknown, -4 invalid, -5 unexpected EOF")
for (w, h) in [(20, 40), (1500, 1000)] {
    let image = noise(w, h)
    for form in ["public.png", "public.jpeg", "com.compuserve.gif", "public.heic", "public.tiff"] {
        guard let d = made(image, form) else { print("cannot make", form); continue }
        look("\(form) \(w) whole", d)
        for cut in [d.count / 10, d.count / 2, d.count * 9 / 10, d.count - 20, d.count - 12, d.count - 2, d.count - 1] where cut > 0 {
            look("\(form) \(w) \(cut)/\(d.count)", d.prefix(cut))
        }
        look("\(form) \(w) with 5 more", d + Data([1, 2, 3, 4, 5]))
    }
}
