// A probe, not for merge (DEV-418): what apps put on the pasteboard when a
// picture is copied, and what it costs to keep it.
import AppKit
import CryptoKit
import ImageIO
import UniformTypeIdentifiers
import WebKit

setvbuf(stdout, nil, _IOLBF, 0)
let args = Array(CommandLine.arguments.dropFirst())
let general = NSPasteboard.general
func clock<T>(_ work: () throws -> T) rethrows -> (T, Double) {
  let start = DispatchTime.now().uptimeNanoseconds
  let value = try work()
  return (value, Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6)
}
func f(_ v: Double) -> String { String(format: "%.1f", v) }
func mb(_ n: Int) -> String { String(format: "%.2f MB", Double(n) / 1e6) }
func peak(_ who: Int32 = RUSAGE_SELF) -> String {
  var u = rusage(); getrusage(who, &u)
  return String(format: "%.0f MB", Double(u.ru_maxrss) / 1e6)
}
func describe(_ data: Data) -> String {
  guard let s = CGImageSourceCreateWithData(data as CFData, nil),
    let p = CGImageSourceCopyPropertiesAtIndex(s, 0, nil) as? [CFString: Any]
  else { return "not a picture" }
  let tiff = p[kCGImagePropertyTIFFDictionary] as? [CFString: Any]
  return "\(CGImageSourceGetType(s) as String? ?? "?") \(p[kCGImagePropertyPixelWidth] ?? 0)x\(p[kCGImagePropertyPixelHeight] ?? 0) dpi \(p[kCGImagePropertyDPIWidth] ?? "-") depth \(p[kCGImagePropertyDepth] ?? "-") alpha \(p[kCGImagePropertyHasAlpha] ?? "-") profile \(p[kCGImagePropertyProfileName] ?? "-") compression \(tiff?[kCGImagePropertyTIFFCompression] ?? "-") frames \(CGImageSourceGetCount(s))"
}
func encode(_ image: CGImage, _ type: UTType, _ props: [CFString: Any] = [:]) -> Data {
  let out = NSMutableData()
  let d = CGImageDestinationCreateWithData(out as CFMutableData, type.identifier as CFString, 1, nil)!
  CGImageDestinationAddImage(d, image, props as CFDictionary)
  CGImageDestinationFinalize(d)
  return out as Data
}
// The way Apple's forum thread 769659 ends up with: the picture and its properties apart.
func toPNG(_ data: Data) -> Data {
  let s = CGImageSourceCreateWithData(data as CFData, nil)!
  let p = CGImageSourceCopyPropertiesAtIndex(s, 0, nil) as? [CFString: Any] ?? [:]
  return encode(CGImageSourceCreateImageAtIndex(s, 0, nil)!, .png, p)
}
func small(_ data: Data, _ side: Int) -> CGImage {
  let s = CGImageSourceCreateWithData(data as CFData, nil)!
  return CGImageSourceCreateThumbnailAtIndex(
    s, 0,
    [
      kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
      kCGImageSourceThumbnailMaxPixelSize: side,
    ] as CFDictionary)!
}
func file(_ i: Int) -> Data { try! Data(contentsOf: URL(fileURLWithPath: args[i])) }

switch args[0] {
case "dump":
  let wanted = ["public.png", "public.tiff", "public.jpeg", "public.heic", "com.compuserve.gif", "public.html", "public.utf8-plain-text", "public.file-url", "com.apple.flat-rtfd"]
  print("  count \(general.changeCount), all types: \(general.types?.map(\.rawValue) ?? [])")
  for (n, item) in (general.pasteboardItems ?? []).enumerated() {
    print("  item \(n) types: \(item.types.map(\.rawValue))")
    for t in wanted where item.types.contains(.init(t)) {
      let (d, took) = clock { item.data(forType: .init(t)) }
      guard let d else { print("  item \(n) \(t): nil in \(f(took)) ms"); continue }
      var more = ""
      if t.contains("text") || t.contains("html") || t.contains("url") { more = String(decoding: d.prefix(160), as: UTF8.self).debugDescription } else if !t.contains("rtfd") { more = describe(d) }
      print("  item \(n) \(t): \(mb(d.count)) (\(d.count)) in \(f(took)) ms \(more)")
    }
  }
  let items = Set((general.pasteboardItems ?? []).flatMap(\.types))
  for t in ["public.png", "public.tiff", "public.jpeg"] where general.types?.contains(.init(t)) == true && !items.contains(.init(t)) {
    let (d, took) = clock { general.data(forType: .init(t)) }
    print("  not of an item, \(t): \(d.map { "\(mb($0.count)) \(describe($0))" } ?? "nil") in \(f(took)) ms")
  }
  print("  peak of the reader \(peak())")
case "write":  // <how> <file>
  general.clearContents()
  let data = file(2)
  switch args[1] {
  case "png", "tiff", "jpeg", "heic", "gif":
    let t = args[1] == "gif" ? "com.compuserve.gif" : "public.\(args[1])"
    general.setData(data, forType: .init(t))
  case "nsimage": general.writeObjects([NSImage(data: data)!])
  case "nsimages": general.writeObjects([NSImage(data: data)!, NSImage(data: data)!])
  case "url": general.writeObjects([URL(fileURLWithPath: args[2]) as NSURL])
  default: fatalError()
  }
  // Stays, in case something is made only when it is asked for.
  RunLoop.main.run(until: Date().addingTimeInterval(6))
  print("  peak of the writer (\(args[1])) \(peak())")
case "rtfd":  // <picture> <out.rtfd> <words before it>
  let wrap = FileWrapper(regularFileWithContents: file(1)); wrap.preferredFilename = "a.png"
  let all = NSMutableAttributedString(string: args[3]); all.append(NSAttributedString(attachment: NSTextAttachment(fileWrapper: wrap)))
  try! all.rtfdFileWrapper(from: NSRange(location: 0, length: all.length), documentAttributes: [:])!.write(to: URL(fileURLWithPath: args[2]), options: [], originalContentsURL: nil)
case "rightclick":
  let at = CGPoint(x: Double(args[1])!, y: Double(args[2])!)
  for t in [CGEventType.mouseMoved, .rightMouseDown, .rightMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: at, mouseButton: .right)!.post(tap: .cghidEventTap)
    usleep(120_000)
  }
case "tile":  // <w> <h> <out.png> <in>...
  let (w, h) = (Int(args[1])!, Int(args[2])!)
  let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.displayP3)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  var (x, y, i) = (0, 0, 4)
  while y < h {
    let s = CGImageSourceCreateWithData(file(i) as CFData, nil)!
    let p = CGImageSourceCreateImageAtIndex(s, 0, nil)!
    c.draw(p, in: CGRect(x: x, y: y, width: p.width, height: p.height))
    x += p.width; i = i + 1 == args.count ? 4 : i + 1
    if x >= w { x = 0; y += p.height }
  }
  try! encode(c.makeImage()!, .png, [kCGImagePropertyDPIWidth: 144, kCGImagePropertyDPIHeight: 144]).write(to: URL(fileURLWithPath: args[3]))
case "cost":  // <picture>
  let png = file(1)
  print("  \(args[1]): \(mb(png.count)) \(describe(png))")
  let whole = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithData(png as CFData, nil)!, 0, nil)!
  let (tiff, t1) = clock { encode(whole, .tiff, [kCGImagePropertyDPIWidth: 144, kCGImagePropertyDPIHeight: 144]) }
  print("  as TIFF \(mb(tiff.count)), made in \(f(t1)) ms")
  let (back, t2) = clock { toPNG(tiff) }
  print("  TIFF to PNG \(f(t2)) ms, \(mb(back.count)), \(describe(back))")
  for side in [80, 900, 1200] {
    let (a, ta) = clock { small(png, side) }
    let (_, tb) = clock { small(tiff, side) }
    var line = "  \(side) px (\(a.width)x\(a.height)): from PNG \(f(ta)) ms, from TIFF \(f(tb)) ms;"
    for t in [UTType.png, .jpeg, .heic] {
      let (d, tc) = clock { encode(a, t, [kCGImageDestinationLossyCompressionQuality: 0.8]) }
      line += " \(t.identifier) \(d.count / 1000) KB in \(f(tc)) ms;"
    }
    print(line)
  }
  let (_, ts) = clock { SHA256.hash(data: png) }
  let (_, tt) = clock { SHA256.hash(data: tiff) }
  print("  SHA-256: PNG \(f(ts)) ms, TIFF \(f(tt)) ms")
  let key = SymmetricKey(size: .bits256)
  let (box, tg) = clock { try! AES.GCM.seal(png, using: key) }
  let (_, to) = clock { try! AES.GCM.open(box, using: key) }
  print("  AES-GCM: seal \(f(tg)) ms, open \(f(to)) ms")
case "one":  // <how> <file>: one step alone, for its peak of memory
  let d = file(2)
  switch args[1] {
  case "nothing": break
  case "png": _ = toPNG(d)
  case "small": _ = encode(small(d, 900), .png)
  default: fatalError()
  }
  print("  peak of \(args[1]) \(peak())")
case "child":  // reads what is copied, sends the picture and the small one
  let t = args[1]
  let (d, took) = clock { general.data(forType: .init(t)) }
  guard let d else { FileHandle.standardError.write("  child: no \(t)\n".data(using: .utf8)!); exit(1) }
  let (keep, conv) = clock { t == "public.tiff" ? toPNG(d) : d }
  let (s, tsmall) = clock { encode(small(keep, 900), .png) }
  var n = UInt64(keep.count)
  FileHandle.standardOutput.write(Data(bytes: &n, count: 8))
  let (_, sent) = clock { FileHandle.standardOutput.write(keep); FileHandle.standardOutput.write(s) }
  FileHandle.standardError.write("  child: read \(t) \(mb(d.count)) in \(f(took)) ms, to PNG \(f(conv)) ms, small \(f(tsmall)) ms, sent \(f(sent)) ms, peak \(peak())\n".data(using: .utf8)!)
case "parent":
  let folder = FileManager.default.temporaryDirectory
  let before = peak()
  let (_, all) = clock {
    let p = Process(), pipe = Pipe()
    p.executableURL = URL(fileURLWithPath: CommandLine.arguments[0]); p.arguments = ["child", args[1]]
    p.standardOutput = pipe
    try! p.run()
    let got = pipe.fileHandleForReading.readDataToEndOfFile()
    p.waitUntilExit()
    guard got.count > 8 else { return }
    let n = Int(got.prefix(8).withUnsafeBytes { $0.loadUnaligned(as: UInt64.self) })
    let (_, h) = clock { SHA256.hash(data: got[8..<8 + n]) }
    for (name, part) in [("original", got[8..<8 + n]), ("preview", got[(8 + n)...])] {
      let (_, w) = clock {
        let sealed = try! AES.GCM.seal(part, using: SymmetricKey(size: .bits256)).combined!
        let fd = open(folder.appendingPathComponent(UUID().uuidString).path, O_CREAT | O_WRONLY | O_EXCL, 0o600)
        sealed.withUnsafeBytes { b in var o = 0; while o < b.count { o += write(fd, b.baseAddress! + o, b.count - o) } }
        _ = fcntl(fd, F_FULLFSYNC); close(fd)
      }
      print("  parent: \(name) \(mb(part.count)) sealed and on the disk in \(f(w)) ms")
    }
    print("  parent: hash \(f(h)) ms")
  }
  print("  parent: from the start of the child to the end \(f(all)) ms, peak \(before) before, \(peak()) after")
case "web":  // <html>: how long WebKit takes to have the pictures of a page ready
  let app = NSApplication.shared; app.setActivationPolicy(.accessory)
  let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 750, height: 395), styleMask: [.titled], backing: .buffered, defer: false)
  let view = WKWebView(frame: w.contentView!.bounds); w.contentView!.addSubview(view); w.orderFrontRegardless()
  let url = URL(fileURLWithPath: args[1])
  view.loadHTMLString("<p>", baseURL: nil)
  Task { @MainActor in
    try? await Task.sleep(for: .seconds(1.5))
    func mem() -> String {
      let p = Process(), o = Pipe(); p.executableURL = URL(fileURLWithPath: "/bin/sh")
      p.arguments = ["-c", "for i in $(pgrep -f WebKit.WebContent); do sudo -n footprint -p $i 2>/dev/null | grep -m1 -i footprint; done | sort -u | tail -3 | tr '\\n' ' '"]; p.standardOutput = o; try? p.run()
      return String(decoding: o.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    }
    let m0 = mem()
    view.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
    try? await Task.sleep(for: .seconds(2.5))
    let r = try? await view.callAsyncJavaScript(
      "const u = window.pics; const t = performance.now(); document.body.innerHTML = u.map(x => `<img src='${x}' style='\(args[2])'>`).join(''); await Promise.all([...document.images].map(i => i.decode())); await new Promise(q => requestAnimationFrame(() => requestAnimationFrame(q))); return performance.now() - t", contentWorld: .page)
    print("  \(args[1]): drawn after \(r.map { "\($0)" } ?? "nothing") ms; memory before: \(m0) after: \(mem())")
    exit(0)
  }
  app.run()
default: fatalError()
}
