import AppKit
import ApplicationServices

public enum ProbeTools {
    public static func settings() -> CGRect? { window().map(Accessibility.frame) }

    public static func frame() -> CGRect { settings() ?? .null }

    public static func set(_ frame: CGRect) {
        guard let window = window() else { return }
        var origin = frame.origin
        var size = frame.size
        if let position = AXValueCreate(.cgPoint, &origin),
            let extent = AXValueCreate(.cgSize, &size)
        {
            AXUIElementSetAttributeValue(window, "AXPosition" as CFString, position)
            AXUIElementSetAttributeValue(window, "AXSize" as CFString, extent)
        }
    }

    private static func window() -> AXUIElement? {
        NSRunningApplication.runningApplications(
            withBundleIdentifier: "com.apple.systempreferences"
        )
        .first
        .map { AXUIElementCreateApplication($0.processIdentifier) }
        .flatMap { Accessibility.find("AXWindow", in: $0) }
    }
}
