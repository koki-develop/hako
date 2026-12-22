import CoreGraphics
import Foundation

/// A window as the window server lists it, of whichever app.
public struct ScreenWindow {
    public let id: CGWindowID
    public let pid: pid_t
    /// The name of the app the window is of.
    public let owner: String
    /// What it says in its title bar, where macOS tells.
    public let title: String
    /// Which windows it is in front of: those of apps are on 0, and one on a
    /// higher layer is in front of them all.
    public let layer: Int
    public let alpha: Double
    /// In points from the top left of the screens.
    public let frame: CGRect

    /// The windows on the screen, front to back. A window in a space that is not
    /// showing is not on the screen.
    public static func onScreen() -> [ScreenWindow] {
        list([.optionOnScreenOnly])
    }

    /// Every window, on the screen or not.
    public static func all() -> [ScreenWindow] {
        list([.optionAll])
    }

    private static func list(_ options: CGWindowListOption) -> [ScreenWindow] {
        let windows =
            CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] ?? []
        return windows.compactMap(ScreenWindow.init)
    }

    private init?(_ window: [String: Any]) {
        guard let id = window[kCGWindowNumber as String] as? NSNumber,
            let pid = window[kCGWindowOwnerPID as String] as? NSNumber,
            let layer = window[kCGWindowLayer as String] as? NSNumber,
            let bounds = window[kCGWindowBounds as String] as? NSDictionary,
            let frame = CGRect(dictionaryRepresentation: bounds as CFDictionary)
        else { return nil }
        self.id = id.uint32Value
        self.pid = pid.int32Value
        self.owner = window[kCGWindowOwnerName as String] as? String ?? "?"
        self.title = window[kCGWindowName as String] as? String ?? ""
        self.layer = layer.intValue
        self.alpha = (window[kCGWindowAlpha as String] as? NSNumber)?.doubleValue ?? 1
        self.frame = frame
    }
}
