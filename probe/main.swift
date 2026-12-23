// A probe, not for merge. It makes the panel of the launcher as Hako does (a borderless
// panel that does not activate, the material, a see-through page on it), and grows the panel for
// the actions while the material stays as tall as the launcher.
import AppKit
import CoreMedia
import CoreVideo
import ScreenCaptureKit
import WebKit

let args = Array(CommandLine.arguments.dropFirst())
setvbuf(stdout, nil, _IOLBF, 0)

let WIDTH = 750.0
let CLOSED = 145.0
let MENU = 204.0
// 8 between the two, and room for the shadow the page draws.
let OPEN = CLOSED + 8 + MENU + 45
let LEFT = 137.0
let TOP = 170.0

@MainActor func pump(_ seconds: Double) {
  let end = Date().addingTimeInterval(seconds)
  while Date() < end {
    RunLoop.main.run(mode: .default, before: min(end, Date().addingTimeInterval(0.01)))
    while let event = NSApp.nextEvent(matching: .any, until: nil, inMode: .default, dequeue: true) {
      NSApp.sendEvent(event)
    }
  }
}

func now() -> Double { ProcessInfo.processInfo.systemUptime }

// ---- The window behind, in a process of its own. It says each click it gets.
final class Behind: NSView {
  override func draw(_ dirty: NSRect) {
    let light = args.count > 1 && args[1] == "light"
    NSColor(white: light ? 0.86 : 0.45, alpha: 1).setFill()
    bounds.fill()
    NSColor(white: light ? 0.78 : 0.38, alpha: 1).setFill()
    for x in stride(from: 0.0, to: bounds.width, by: 64) {
      NSRect(x: x, y: 0, width: 32, height: bounds.height).fill()
    }
  }
  override func mouseDown(with event: NSEvent) {
    print("BEHIND got a click at \(Int(event.locationInWindow.x))")
  }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

@MainActor func behind() {
  let app = NSApplication.shared
  app.setActivationPolicy(.regular)
  let window = NSWindow(
    contentRect: NSScreen.main!.frame, styleMask: .borderless, backing: .buffered, defer: false)
  window.contentView = Behind()
  window.makeKeyAndOrderFront(nil)
  app.activate(ignoringOtherApps: true)
  DispatchQueue.main.asyncAfter(deadline: .now() + 38) { exit(0) }
  app.run()
}

// ---- The panel.
final class KeyPanel: NSPanel {
  override var canBecomeKey: Bool { true }
  override var canBecomeMain: Bool { false }
}

@MainActor final class Hears: NSObject, WKScriptMessageHandler {
  var heard: [String] = []
  func userContentController(_ c: WKUserContentController, didReceive message: WKScriptMessage) {
    heard.append("\(message.body)")
  }
}

func page(_ shadow: String) -> String {
  """
  <!doctype html><meta charset=utf8><style>
  :root{color-scheme:light dark;font-family:-apple-system}
  html,body{margin:0;height:100%;overflow:hidden;background:transparent;-webkit-user-select:none}
  .l{height:145px;box-sizing:border-box}
  .s{height:60px;line-height:60px;padding:0 20px;font-size:22px}
  .h{border-top:1px solid color-mix(in srgb,CanvasText 12%,transparent);padding:6px 8px 0}
  .r{height:40px;line-height:40px;border-radius:8px;padding:0 12px;font-size:15px;background:color-mix(in srgb,CanvasText 20%,transparent)}
  .f{height:38px;line-height:38px;text-align:right;padding:0 16px;font-size:12px}
  .m{display:none;position:absolute;right:8px;top:153px;width:268px;height:204px;padding:6px;box-sizing:border-box;border-radius:13px;font-size:14px;
   background:light-dark(rgb(250 250 251/97%),rgb(44 46 50/97%));
   box-shadow:0 0 0 .5px light-dark(rgb(0 0 0/20%),rgb(255 255 255/22%))\(shadow == "page" ? ",0 10px 30px rgb(0 0 0/28%)" : "")}
  .m div{height:34px;line-height:34px;padding:0 10px;border-radius:7px}
  .m div:first-child{background:color-mix(in srgb,CanvasText 16%,transparent)}
  body.o .m{display:block}
  </style><body><div class=l><div class=s>rex</div><div class=h><div class=r>Rex</div></div><div class=f>開く ↵　アクション ⌘K</div></div>
  <div class=m><div>開く</div><div>終了</div><div>強制終了</div><div>ホットキーを設定…</div><div>アンインストール…</div></div>
  <script>
  const say=t=>webkit.messageHandlers.say.postMessage(t);
  addEventListener('mousedown',e=>say('PAGE got a click at '+Math.round(e.clientX)+','+Math.round(e.clientY)+(e.target.closest('.m')?' in the actions':'')));
  addEventListener('keydown',e=>say('PAGE got the key '+e.key));
  </script>
  """
}

/// The frames of the screen as it shows them, to see what flickers between two states.
final class Frames: NSObject, SCStreamOutput {
  // A place under the launcher away from the actions, one in the launcher, and one in the actions.
  let places = [("under", 200, 430), ("launcher", 400, 290), ("launcher's corner", 139, 312), ("actions", 700, 480)]
  var seen: [(Double, [Int])] = []
  var stream: SCStream?
  func start() async throws {
    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
    let c = SCStreamConfiguration()
    c.width = content.displays[0].width
    c.height = content.displays[0].height
    c.minimumFrameInterval = CMTime(value: 1, timescale: 120)
    c.pixelFormat = kCVPixelFormatType_32BGRA
    c.showsCursor = false
    let s = SCStream(filter: SCContentFilter(display: content.displays[0], excludingWindows: []), configuration: c, delegate: nil)
    try s.addStreamOutput(self, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
    try await s.startCapture()
    stream = s
  }
  func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
    guard let buffer = CMSampleBufferGetImageBuffer(sample) else { return }
    CVPixelBufferLockBaseAddress(buffer, .readOnly)
    defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
    guard let base = CVPixelBufferGetBaseAddress(buffer) else { return }
    let p = base.assumingMemoryBound(to: UInt8.self)
    let row = CVPixelBufferGetBytesPerRow(buffer)
    let values = places.map { Int(p[$0.2 * row + $0.1 * 4 + 1]) }
    DispatchQueue.main.async { self.seen.append((now(), values)) }
  }
}

@MainActor final class Ready { var now = false }

@MainActor func shot(_ path: String) {
  let p = Process()
  p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
  p.arguments = ["-x", "-R", "\(Int(LEFT) - 60),\(Int(TOP) - 40),\(Int(WIDTH) + 120),480", path]
  try? p.run()
  while p.isRunning { pump(0.02) }
}

@MainActor func click(_ x: Double, _ y: Double) {
  let at = CGPoint(x: x, y: y)
  for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
    pump(0.06)
  }
  pump(0.4)
}

@MainActor func launcher(_ how: String, _ shadow: String, _ out: String) {
  let light = out.contains("/light")
  let back = Process()
  back.executableURL = URL(fileURLWithPath: CommandLine.arguments[0])
  back.arguments = ["behind", light ? "light" : "dark"]
  try! back.run()

  let app = NSApplication.shared
  app.setActivationPolicy(.accessory)
  app.finishLaunching()
  pump(1.5)

  let screen = NSScreen.screens[0].frame.height
  func frame(_ height: Double) -> NSRect {
    NSRect(x: LEFT, y: screen - TOP - height, width: WIDTH, height: height)
  }
  let panel = KeyPanel(
    contentRect: frame(CLOSED), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
  panel.level = .floating
  panel.isOpaque = false
  panel.backgroundColor = .clear
  panel.hasShadow = true
  panel.hidesOnDeactivate = false
  panel.animationBehavior = .none
  let content = NSView(frame: NSRect(x: 0, y: 0, width: WIDTH, height: CLOSED))
  content.wantsLayer = true
  panel.contentView = content

  // What clips the material: as tall as the launcher and at the top, whatever the panel does.
  let clip = NSView(frame: content.bounds)
  clip.wantsLayer = true
  clip.layer!.cornerRadius = 16
  clip.layer!.masksToBounds = true
  clip.autoresizingMask = [.width, .minYMargin]
  content.addSubview(clip)
  if how == "glass", #available(macOS 26, *) {
    let glass = NSGlassEffectView(frame: clip.bounds)
    glass.cornerRadius = 16
    glass.tintColor = NSColor(white: light ? 1 : 0, alpha: 0.85)
    glass.autoresizingMask = [.width, .height]
    clip.addSubview(glass)
  } else {
    let effect = NSVisualEffectView(frame: clip.bounds)
    effect.material = .hudWindow
    effect.state = .active
    effect.blendingMode = .behindWindow
    effect.autoresizingMask = [.width, .height]
    clip.addSubview(effect)
  }
  let hears = Hears()
  let configuration = WKWebViewConfiguration()
  configuration.userContentController.add(hears, name: "say")
  let web = WKWebView(frame: content.bounds, configuration: configuration)
  web.setValue(false, forKey: "drawsBackground")
  web.autoresizingMask = [.width, .height]
  content.addSubview(web)
  web.loadHTMLString(page(shadow), baseURL: nil)
  pump(1)
  panel.makeKeyAndOrderFront(nil)
  panel.makeFirstResponder(web)
  panel.invalidateShadow()
  pump(0.8)
  print("key window: \(panel.isKeyWindow), front app: \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "none")")
  shot(out + "-1-closed.png")

  func redraw() {
    panel.invalidateShadow()
    DispatchQueue.main.async { panel.invalidateShadow() }
  }
  func open() {
    panel.setFrame(frame(OPEN), display: true)
    web.evaluateJavaScript("document.body.classList.add('o')")
    redraw()
  }
  func close() {
    web.evaluateJavaScript("document.body.classList.remove('o')")
    panel.setFrame(frame(CLOSED), display: true)
    redraw()
  }
  // The system draws the shadow of the actions only once they are there.
  func settle() { pump(0.25); redraw(); pump(0.5) }

  open(); settle()
  print("material while open: \(clip.frame), page: \(web.frame), key: \(panel.isKeyWindow)")
  shot(out + "-2-open.png")
  close(); settle()
  shot(out + "-3-closed-again.png")

  // Every frame while it opens and closes.
  let frames = Frames()
  let ready = Ready()
  Task { @MainActor in
    do { try await frames.start() } catch { print("no frames: \(error)") }
    ready.now = true
  }
  while !ready.now { pump(0.05) }
  pump(0.6)
  for turn in 1...4 {
    for (name, act) in [("open", open), ("close", close)] {
      frames.seen = []
      let start = now()
      act()
      pump(0.45)
      var last: [Int] = []
      var told: [String] = []
      for (time, values) in frames.seen where values != last {
        told.append("\(Int((time - start) * 1000))ms \(values)")
        last = values
      }
      print("\(turn) \(name): " + told.joined(separator: " | "))
    }
  }

  // Who gets a click. The keyboard first, as a click can take it.
  if shadow == "page" {
    open(); settle()
    func who(_ name: String, _ x: Double, _ y: Double) {
      hears.heard = []
      print("click \(name)")
      click(x, y)
      print("  page heard: \(hears.heard), key: \(panel.isKeyWindow)")
    }
    who("in the actions", LEFT + 600, TOP + 153 + 60)
    who("in the launcher", LEFT + 300, TOP + 30)
    who("in the gap between the two", LEFT + 600, TOP + 149)
    who("in the clear place beside the actions", LEFT + 120, TOP + 260)
    panel.makeKeyAndOrderFront(nil)
    close(); settle()
    who("in the same place, closed", LEFT + 120, TOP + 260)
  }
  back.terminate()
  exit(0)
}

MainActor.assumeIsolated {
  switch args.first {
  case "behind": behind()
  case "launcher": launcher(args[1], args[2], args[3])
  default: fatalError("no such case")
  }
}
