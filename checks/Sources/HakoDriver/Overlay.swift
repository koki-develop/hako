import CoreGraphics
import Foundation

/// A window as macOS shows over the work at hand, such as the candidates of an
/// input method: over every app, of a process that is no app with a Dock icon,
/// and it never takes the keyboard.
public final class Overlay {
    private let process = Process()

    /// Shows the window at the frame, in points from the top left of the main
    /// display.
    public init(at frame: CGRect) throws {
        let height = CGDisplayBounds(CGMainDisplayID()).height
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = [
            "-l", "JavaScript", "-e",
            """
            ObjC.import("AppKit");
            const app = $.NSApplication.sharedApplication;
            app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
            const panel = $.NSPanel.alloc.initWithContentRectStyleMaskBackingDefer(
                $.NSMakeRect(\(frame.minX), \(height - frame.maxY), \(frame.width), \(frame.height)),
                $.NSWindowStyleMaskNonactivatingPanel, $.NSBackingStoreBuffered, false);
            panel.level = $.NSPopUpMenuWindowLevel;
            panel.hidesOnDeactivate = false;
            panel.backgroundColor = $.NSColor.systemBlueColor;
            panel.orderFrontRegardless;
            app.run;
            """,
        ]
        try process.run()
    }

    /// Whether the window is on the screen.
    public func isShowing() -> Bool {
        let windows =
            CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]
            ?? []
        return windows.contains {
            ($0[kCGWindowOwnerPID as String] as? NSNumber)?.int32Value == process.processIdentifier
        }
    }

    public func close() {
        process.terminate()
    }
}
