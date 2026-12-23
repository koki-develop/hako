import CoreGraphics

/// The menus Hako opens, such as the one of a right click.
public enum Menu {
    public static func isOpen(in hako: Hako) -> Bool {
        let layer = Int(CGWindowLevelForKey(.popUpMenuWindow))
        return ScreenWindow.onScreen().contains { $0.pid == hako.pid && $0.layer == layer }
    }
}
