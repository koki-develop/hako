// A probe, not for merge: whether a hot key of Carbon gets Control+Command+Space before the
// "Emoji & Symbols" item of the app in front, and whether the viewer of macOS shows all the same.
import AppKit
import Carbon.HIToolbox

setvbuf(stdout, nil, _IOLBF, 0)
var got = 0

/// The windows on the screen that are not of the app in front: the viewer is one of them.
func windows() -> [String] {
  let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  return list.compactMap { window in
    let owner = window[kCGWindowOwnerName as String] as? String ?? "?"
    let layer = window[kCGWindowLayer as String] as? Int ?? 0
    let bounds = window[kCGWindowBounds as String] as? [String: Any] ?? [:]
    return "\(owner)/\(layer)/\(bounds["Width"] ?? 0)x\(bounds["Height"] ?? 0)"
  }.sorted()
}

func press(_ key: CGKeyCode, _ flags: CGEventFlags) {
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down)
    event?.flags = flags
    event?.post(tap: .cghidEventTap)
    usleep(60_000)
  }
}

func wait(_ seconds: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds)) }

let registers = CommandLine.arguments.contains("register")
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
if registers {
  var type = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
  InstallEventHandler(GetApplicationEventTarget(), { _, _, _ in got += 1; return noErr }, 1, &type, nil, nil)
  var key: EventHotKeyRef?
  let status = RegisterEventHotKey(
    UInt32(kVK_Space), UInt32(controlKey | cmdKey), EventHotKeyID(signature: 0x686b_6f21, id: 1),
    GetApplicationEventTarget(), 0, &key)
  print("registered: \(status)")
}
app.finishLaunching()
wait(0.5)
let front = NSWorkspace.shared.frontmostApplication?.localizedName ?? "?"
let before = windows()
press(CGKeyCode(kVK_Space), [.maskControl, .maskCommand])
// Events of a hot key come through the queue of the app.
let until = Date(timeIntervalSinceNow: 2.5)
while Date() < until {
  if let event = app.nextEvent(matching: .any, until: Date(timeIntervalSinceNow: 0.1), inMode: .default, dequeue: true) {
    app.sendEvent(event)
  }
}
let new = windows().filter { !before.contains($0) }
print("front \(front), \(registers ? "registered" : "not registered"): got \(got), new windows \(new)")
press(CGKeyCode(kVK_Escape), [])
wait(0.8)
