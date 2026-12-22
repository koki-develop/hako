// A probe, not for merge (DEV-404): a click, then the keys that choose the first item of the menu.
import AppKit
let p = CGPoint(x: Double(CommandLine.arguments[1])!, y: Double(CommandLine.arguments[2])!)
func post(_ e: CGEvent?) { e!.post(tap: .cghidEventTap); usleep(200_000) }
for t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { post(CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)) }
sleep(2)
for k in [CGKeyCode(125), 125, 36] { for d in [true, false] { post(CGEvent(keyboardEventSource: nil, virtualKey: k, keyDown: d)) } }
