import AppKit
import ApplicationServices

/// An app with a Dock icon and one window, whose size has the limits it is given.
public final class OneWindowApp {
    private static let title = "one-window"

    private let process = Process()
    private let hasSheet: Bool
    private var app: AXUIElement { AXUIElementCreateApplication(process.processIdentifier) }

    /// Starts the app. Its window is 500 by 300, or as large as the least it may be,
    /// and stays that large when it is `fixed`. With `sheet`, a sheet is over it.
    public init(least: CGSize = .zero, fixed: Bool = false, sheet: Bool = false) throws {
        hasSheet = sheet
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = [
            "-l", "JavaScript", "-e",
            """
            ObjC.import("AppKit");
            const app = $.NSApplication.sharedApplication;
            app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
            const style = $.NSWindowStyleMaskTitled | $.NSWindowStyleMaskClosable
                | \(fixed ? "0" : "$.NSWindowStyleMaskResizable");
            const least = $.NSMakeSize(\(least.width), \(least.height));
            const frame = $.NSMakeRect(
                150, 250, Math.max(500, least.width), Math.max(300, least.height));
            const shown = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
                frame, style, $.NSBackingStoreBuffered, false);
            shown.title = "\(Self.title)";
            shown.minSize = least;
            shown.makeKeyAndOrderFront(null);
            if (\(sheet)) {
                const sheet = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
                    $.NSMakeRect(0, 0, 200, 100), $.NSWindowStyleMaskTitled,
                    $.NSBackingStoreBuffered, false);
                shown.beginSheetCompletionHandler(sheet, null);
            }
            app.activateIgnoringOtherApps(true);
            app.run;
            """,
        ]
        try process.run()
    }

    /// Waits until the window has the keyboard.
    public func waitInFront() async throws {
        try await wait(
            for: "the app with one window is in front",
            seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")"
        ) {
            Accessibility.attribute(app, "AXFrontmost") as? Bool == true
                && focusedRole == (hasSheet ? "AXSheet" : "AXWindow")
        }
    }

    private var focusedRole: String? {
        guard let window = Accessibility.attribute(app, "AXFocusedWindow") else { return nil }
        return Accessibility.attribute(window as! AXUIElement, "AXRole") as? String
    }

    /// Where the window is, in points from the top left of the screens.
    public func frame() throws -> CGRect {
        guard let window = (Accessibility.attribute(app, "AXWindows") as? [AXUIElement])?.first
        else { throw CheckFailure("the app with one window has none") }
        return Accessibility.frame(window)
    }

    public func quit() {
        process.terminate()
    }
}
