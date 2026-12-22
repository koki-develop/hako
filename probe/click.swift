// A probe, not for merge (DEV-408). click <x> <y>, or click esc.
import CoreGraphics
import Foundation

let a = CommandLine.arguments
if a[1] == "esc" {
  for down in [true, false] {
    CGEvent(keyboardEventSource: nil, virtualKey: 53, keyDown: down)?.post(tap: .cghidEventTap)
  }
} else {
  let p = CGPoint(x: Double(a[1])!, y: Double(a[2])!)
  for t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)?
      .post(tap: .cghidEventTap)
    usleep(50_000)
  }
}
usleep(200_000)
