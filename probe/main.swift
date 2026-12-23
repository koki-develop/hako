// A probe, not for merge (DEV-416): presses Command+A and Command+C, after a
// click on the middle of the screen when it is asked to, and says what is
// copied then.
import AppKit

let args = Array(CommandLine.arguments.dropFirst())
setvbuf(stdout, nil, _IOLBF, 0)
let source = CGEventSource(stateID: .hidSystemState)

func press(_ key: CGKeyCode) {
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)
    event?.flags = .maskCommand
    event?.post(tap: .cghidEventTap)
    usleep(30_000)
  }
}

let before = NSPasteboard.general.changeCount
if args.contains("click") {
  let at = CGPoint(x: 512, y: 500)
  for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?
      .post(tap: .cghidEventTap)
    usleep(50_000)
  }
  usleep(700_000)
}
press(0)
usleep(1_000_000)
press(8)
usleep(2_000_000)
let after = NSPasteboard.general.changeCount
print("\(args): count \(before) -> \(after)")
let front = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "none"
print("in front: \(front)")
if after != before {
  for item in NSPasteboard.general.pasteboardItems ?? [] {
    for type in item.types {
      print("  \(type.rawValue): \(item.data(forType: type)?.count ?? -1) bytes")
    }
    print("  text: \(item.string(forType: .string) ?? "none")")
  }
}
