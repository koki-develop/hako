import CoreGraphics
let e = CGEvent(keyboardEventSource: nil, virtualKey: 0x3F, keyDown: true)!
e.type = .flagsChanged
e.post(tap: .cghidEventTap)
