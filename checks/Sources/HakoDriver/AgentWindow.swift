import AppKit

/// A window of a process that is no app with a Dock icon.
public final class AgentWindow {
    public enum Kind {
        /// As macOS shows over the work at hand, such as the candidates of an input
        /// method: over every app, and it never takes the keyboard.
        case overlay(CGWindowLevelKey)
        /// As an app that lives in the menu bar opens: a click on it brings the
        /// process to the front.
        case ordinary
    }

    private let process = Process()

    /// Shows the window at the frame, in points from the top left of the main
    /// display.
    public init(_ kind: Kind, at frame: CGRect) throws {
        let height = CGDisplayBounds(CGMainDisplayID()).height
        let type: String
        let style: String
        let level: CGWindowLevelKey
        switch kind {
        case .overlay(let over):
            type = "NSPanel"
            style = "$.NSWindowStyleMaskNonactivatingPanel"
            level = over
        case .ordinary:
            type = "NSWindow"
            style = "$.NSWindowStyleMaskTitled"
            level = .normalWindow
        }
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = [
            "-l", "JavaScript", "-e",
            """
            ObjC.import("AppKit");
            const app = $.NSApplication.sharedApplication;
            app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
            const shown = $.\(type).alloc.initWithContentRectStyleMaskBackingDefer(
                $.NSMakeRect(\(frame.minX), \(height - frame.maxY), \(frame.width), \(frame.height)),
                \(style), $.NSBackingStoreBuffered, false);
            shown.level = \(CGWindowLevelForKey(level));
            shown.hidesOnDeactivate = false;
            shown.backgroundColor = $.NSColor.systemBlueColor;
            shown.orderFrontRegardless;
            app.run;
            """,
        ]
        try process.run()
    }

    /// Whether the window is on the screen.
    public func isShowing() -> Bool {
        ScreenWindow.onScreen().contains { $0.pid == process.processIdentifier }
    }

    /// Whether the process is the one in front. System Events never names one
    /// without a Dock icon, and AppKit tells this process only what it knew when
    /// its run loop last turned, so a new process asks.
    public func isInFront() throws -> Bool {
        let front = try run(
            "/usr/bin/osascript",
            [
                "-l", "JavaScript", "-e",
                "ObjC.import(\"AppKit\");"
                    + " $.NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier",
            ])
        return front == String(process.processIdentifier)
    }

    public func close() {
        process.terminate()
    }
}
