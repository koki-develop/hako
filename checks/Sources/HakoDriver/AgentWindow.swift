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

    /// Whether the process is the one in front, as macOS keeps it for every app.
    /// System Events never names one without a Dock icon.
    public func isInFront() throws -> Bool {
        let tool = "/usr/bin/lsappinfo"
        let front = try run(tool, ["front"])
        return try run(tool, ["info", "-only", "pid", front])
            .hasSuffix("=\(process.processIdentifier)")
    }

    public func close() {
        process.terminate()
    }
}
