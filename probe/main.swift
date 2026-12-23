// A probe, not for merge (DEV-418): makes images, and drives the pointer.
import AppKit
import ImageIO
import UniformTypeIdentifiers

let args = Array(CommandLine.arguments.dropFirst())
func n(_ i: Int) -> Int { Int(args[i])! }
func load(_ path: String) -> CGImage {
  CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil)!, 0, nil)!
}
func save(_ image: CGImage, _ path: String) {
  let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, UTType.png.identifier as CFString, 1, nil)!
  CGImageDestinationAddImage(d, image, nil)
  CGImageDestinationFinalize(d)
}
func context(_ w: Int, _ h: Int) -> CGContext {
  CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
}
switch args[0] {
case "count": print(NSPasteboard.general.changeCount)
case "text":
  let (w, h) = (n(1), n(2)), c = context(w, h)
  c.setFillColor(.white); c.fill(CGRect(x: 0, y: 0, width: w, height: h))
  NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: false)
  let words = "設定の画面を開いて項目を選びます。The quick brown fox jumps over the lazy dog 0123456789. コピーした画像を履歴に残します。 "
  let size = Double(w) / 48
  let text = NSAttributedString(string: String(repeating: words, count: h / 12), attributes: [.font: NSFont.systemFont(ofSize: size), .foregroundColor: NSColor.black])
  text.draw(with: NSRect(x: 40, y: 0, width: w - 80, height: h), options: [.usesLineFragmentOrigin])
  save(c.makeImage()!, args[3])
case "tile":
  let (w, h) = (n(1), n(2)), c = context(w, h), picture = load(args[3])
  let scale = Double(w) / Double(picture.width), each = Double(picture.height) * scale
  var y = 0.0
  while y < Double(h) { c.draw(picture, in: CGRect(x: 0, y: y, width: Double(w), height: each)); y += each }
  save(c.makeImage()!, args[4])
case "crop": save(load(args[1]).cropping(to: CGRect(x: 0, y: 0, width: n(2), height: n(3)))!, args[4])
case "rightclick":
  let at = CGPoint(x: n(1), y: n(2))
  for t in [CGEventType.mouseMoved, .rightMouseDown, .rightMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: at, mouseButton: .right)!.post(tap: .cghidEventTap)
    usleep(120_000)
  }
default: fatalError()
}
