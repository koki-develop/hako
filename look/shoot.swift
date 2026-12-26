import AppKit
import WebKit

// Draws each page at 2x in light and dark with the fonts of the Mac.
let app = NSApplication.shared
app.setActivationPolicy(.accessory)

@MainActor func shoot(_ file: URL, dark: Bool) async throws {
  let parts = file.lastPathComponent.split(separator: ".")
  let width = Double(parts[2])!
  let height = Double(parts[3])!
  let view = WKWebView(frame: NSRect(x: 0, y: 0, width: width * 2, height: height * 2))
  let window = NSWindow(
    contentRect: view.frame, styleMask: [.borderless], backing: .buffered, defer: false)
  window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
  window.contentView = view
  window.orderBack(nil)
  let html = """
    <!doctype html><style>:root{color-scheme:light dark}body{margin:0;overflow:hidden}
    iframe{border:0;width:\(width)px;height:\(height)px;transform:scale(2);transform-origin:0 0}</style>
    <iframe src="\(file.lastPathComponent)"></iframe>
    """
  let outer = file.deletingLastPathComponent().appendingPathComponent("outer.html")
  try html.write(to: outer, atomically: true, encoding: .utf8)
  view.loadFileURL(outer, allowingReadAccessTo: file.deletingLastPathComponent())
  try await Task.sleep(for: .seconds(1.5))
  let config = WKSnapshotConfiguration()
  config.snapshotWidth = NSNumber(value: width * 2 / Double(window.backingScaleFactor))
  let image = try await view.takeSnapshot(configuration: config)
  let bitmap = NSBitmapImageRep(data: image.tiffRepresentation!)!
  let data = bitmap.representation(using: .jpeg, properties: [.compressionFactor: 0.9])!
  let name = "\(parts[0]).\(parts[1]).\(dark ? "dark" : "light")"
  print("PIC \(name) \(bitmap.pixelsWide)x\(bitmap.pixelsHigh)")
  let text = Array(data.base64EncodedString().utf8)
  for start in stride(from: 0, to: text.count, by: 8000) {
    print("B64 \(name) \(String(decoding: text[start..<min(start + 8000, text.count)], as: UTF8.self))")
  }
  window.orderOut(nil)
}

Task { @MainActor in
  do {
    let folder = URL(fileURLWithPath: CommandLine.arguments[1])
    let files = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
      .filter { $0.lastPathComponent.split(separator: ".").count == 5 }
      .sorted { $0.path < $1.path }
    for file in files { for dark in [false, true] { try await shoot(file, dark: dark) } }
    exit(0)
  } catch {
    print("FAILED \(error)")
    exit(1)
  }
}
app.run()
