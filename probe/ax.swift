// Prints what assistive technology can read of a process's windows.
import ApplicationServices
import Foundation

let pid = pid_t(CommandLine.arguments[1])!
print("trusted:", AXIsProcessTrusted())

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: AnyObject?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func text(_ element: AXUIElement, _ name: String) -> String {
    guard let value = attribute(element, name) else { return "" }
    return String("\(value)".prefix(40))
}

func dump(_ element: AXUIElement, _ depth: Int) {
    if depth > 14 { return }
    var position = CGPoint.zero
    var size = CGSize.zero
    if let value = attribute(element, "AXPosition") { AXValueGetValue(value as! AXValue, .cgPoint, &position) }
    if let value = attribute(element, "AXSize") { AXValueGetValue(value as! AXValue, .cgSize, &size) }
    print(
        String(repeating: "  ", count: depth)
            + "\(text(element, "AXRole")) \(text(element, "AXSubrole")) title=\(text(element, "AXTitle"))"
            + " desc=\(text(element, "AXDescription")) value=\(text(element, "AXValue"))"
            + " selected=\(text(element, "AXSelected"))"
            + " frame=\(Int(position.x)),\(Int(position.y)) \(Int(size.width))x\(Int(size.height))")
    if let children = attribute(element, "AXChildren") as? [AXUIElement] {
        for child in children { dump(child, depth + 1) }
    }
}

let app = AXUIElementCreateApplication(pid)
var names: CFArray?
AXUIElementCopyAttributeNames(app, &names)
print("app attributes:", names ?? "none")
dump(app, 0)
