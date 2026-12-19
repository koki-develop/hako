// Prints x y width height of the launcher window of a process, in points.
import CoreGraphics
import Foundation

let pid = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for window in windows {
    guard let owner = window[kCGWindowOwnerPID as String] as? NSNumber, owner.intValue == pid,
          let b = window[kCGWindowBounds as String] as? [String: Any],
          let width = b["Width"] as? NSNumber, width.doubleValue >= 700 else { continue }
    print((b["X"] as! NSNumber).intValue, (b["Y"] as! NSNumber).intValue, width.intValue, (b["Height"] as! NSNumber).intValue)
    break
}
