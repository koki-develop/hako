// A probe, not for merge (DEV-404): the icons for the menu bar, in the menu bar.
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
var items: [NSStatusItem] = []
for path in CommandLine.arguments.dropFirst() {
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    let image = NSImage(contentsOfFile: path)!
    image.size = NSSize(width: 22, height: 22)
    image.isTemplate = true
    item.button!.image = image
    items.append(item)
}
app.run()
