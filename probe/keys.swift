// An app with a text that writes down each ⌘J it gets.
import AppKit

final class Text: NSTextView {
  override func performKeyEquivalent(with event: NSEvent) -> Bool {
    if event.charactersIgnoringModifiers?.lowercased() == "j" {
      let line =
        "\(Date().timeIntervalSince1970 * 1000) command \(event.modifierFlags.contains(.command)) repeat \(event.isARepeat)\n"
      let file = FileHandle(forWritingAtPath: CommandLine.arguments[1])!
      file.seekToEndOfFile()
      file.write(Data(line.utf8))
      return true
    }
    return super.performKeyEquivalent(with: event)
  }
}
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(
  contentRect: NSRect(x: 100, y: 300, width: 500, height: 300), styleMask: [.titled],
  backing: .buffered, defer: false)
let text = Text(frame: NSRect(x: 0, y: 0, width: 500, height: 300))
window.contentView = text
window.title = "keys"
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(text)
app.activate(ignoringOtherApps: true)
app.run()
