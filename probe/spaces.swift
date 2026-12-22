// A probe, not for merge (DEV-411): the spaces the windows of apps are in.
import AppKit

typealias Conn = @convention(c) () -> Int32
typealias Active = @convention(c) (Int32) -> UInt64
typealias Spaces = @convention(c) (Int32, Int32, CFArray) -> CFArray?
let lib = dlopen(nil, RTLD_NOW)
let conn = unsafeBitCast(dlsym(lib, "CGSMainConnectionID"), to: Conn.self)
let active = unsafeBitCast(dlsym(lib, "CGSGetActiveSpace"), to: Active.self)
let spaces = unsafeBitCast(dlsym(lib, "CGSCopySpacesForWindows"), to: Spaces.self)
let list = CGWindowListCopyWindowInfo(.optionAll, kCGNullWindowID) as! [[String: Any]]
var said = ["active \(active(conn()))"]
for window in list {
    let owner = window[kCGWindowOwnerName as String] as? String ?? "?"
    guard ["Hako", "TextEdit", "Finder", "Calculator", "Accessibility"].contains(owner) else { continue }
    let id = window[kCGWindowNumber as String] as! Int
    let bounds = window[kCGWindowBounds as String] as! [String: Any]
    let on = window[kCGWindowIsOnscreen as String] as? Bool ?? false
    let mine = spaces(conn(), 7, [id] as CFArray).map { "\($0)" } ?? "nil"
    said.append(
        "\(owner)#\(id) layer \(window[kCGWindowLayer as String] ?? "?") on \(on) \(bounds["Width"] ?? 0)x\(bounds["Height"] ?? 0) spaces \(mine.filter { !$0.isWhitespace })")
}
print(said.joined(separator: " | "))
