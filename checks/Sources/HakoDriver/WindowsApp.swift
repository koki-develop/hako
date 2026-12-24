import AppKit
import ApplicationServices

/// An app with a Dock icon and windows of one colour each, which hold the text that is
/// typed in them.
public final class WindowsApp {
    public enum Colour: String, CaseIterable, Sendable {
        case red, green, blue

        /// The title of its window, which is no part of a word Hako records.
        public var title: String { "\(rawValue)-window" }

        /// Each part from 0 to 1.
        var parts: (red: Double, green: Double, blue: Double) {
            switch self {
            case .red: (1, 0, 0)
            case .green: (0, 1, 0)
            case .blue: (0, 0, 1)
            }
        }

        /// A picture of the window went through the colours of the display, so near
        /// enough counts.
        func isNear(_ seen: (Double, Double, Double)) -> Bool {
            abs(seen.0 - parts.red) < 0.35 && abs(seen.1 - parts.green) < 0.35
                && abs(seen.2 - parts.blue) < 0.35
        }
    }

    private let process = Process()
    private var app: AXUIElement { AXUIElementCreateApplication(process.processIdentifier) }

    /// Starts the app, and opens the windows one after another, so the last is in front.
    public init(_ colours: [Colour]) throws {
        let windows = colours.map { colour in
            let (red, green, blue) = colour.parts
            return "open('\(colour.title)', \(red), \(green), \(blue));"
        }
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = [
            "-l", "JavaScript", "-e",
            """
            ObjC.import("AppKit");
            const app = $.NSApplication.sharedApplication;
            app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
            const opened = [];
            function open(title, red, green, blue) {
                const frame = $.NSMakeRect(100 + 60 * opened.length, 150, 640, 400);
                const style = $.NSWindowStyleMaskTitled | $.NSWindowStyleMaskClosable
                    | $.NSWindowStyleMaskMiniaturizable | $.NSWindowStyleMaskResizable;
                const shown = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
                    frame, style, $.NSBackingStoreBuffered, false);
                const text = $.NSTextView.alloc.initWithFrame($.NSMakeRect(0, 0, 640, 400));
                text.autoresizingMask = $.NSViewWidthSizable | $.NSViewHeightSizable;
                text.backgroundColor =
                    $.NSColor.colorWithSRGBRedGreenBlueAlpha(red, green, blue, 1);
                shown.title = title;
                shown.collectionBehavior = $.NSWindowCollectionBehaviorFullScreenPrimary;
                shown.contentView = text;
                shown.makeFirstResponder(text);
                shown.makeKeyAndOrderFront(null);
                opened.push(shown);
            }
            \(windows.joined(separator: "\n"))
            app.run;
            """,
        ]
        try process.run()
    }

    /// Brings the window to the front, as a click on it does.
    public func activate(_ colour: Colour) async throws {
        try await HakoDriver.wait(for: "the \(colour) window is there") {
            window(colour) != nil
        }
        AXUIElementSetAttributeValue(app, "AXFrontmost" as CFString, kCFBooleanTrue)
        AXUIElementPerformAction(try found(colour), kAXRaiseAction as CFString)
        try await waitKeyboard(on: colour)
    }

    /// Puts the window in the Dock.
    public func dock(_ colour: Colour) async throws {
        try set("AXMinimized", of: colour)
        try await HakoDriver.wait(
            for: "the \(colour) window is in the Dock", seen: Evidence.onScreenWindows()
        ) {
            onScreen(colour) == nil
        }
    }

    /// Puts the window in full screen, which is a desktop of its own.
    public func fillScreen(_ colour: Colour) async throws {
        try set("AXFullScreen", of: colour)
        let display = CGDisplayBounds(CGMainDisplayID())
        try await HakoDriver.wait(
            for: "the \(colour) window is in full screen", seen: Evidence.onScreenWindows()
        ) {
            onScreen(colour)?.frame == display
        }
        // The window has its new size before macOS is done sliding it in.
        try await pause(.seconds(2))
    }

    /// Waits until what is typed goes to the window.
    public func waitKeyboard(on colour: Colour, in hako: Hako? = nil) async throws {
        try await HakoDriver.wait(
            for: "the \(colour) window has the keyboard", in: hako,
            seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")\n"
                + Evidence.onScreenWindows()
        ) {
            Accessibility.attribute(app, "AXFrontmost") as? Bool == true
                && title(Accessibility.attribute(app, "AXFocusedWindow")) == colour.title
                && onScreen(colour) != nil
        }
    }

    /// Waits until the window has the keyboard, types the text and waits until the window
    /// holds it, or what it is to hold with what was typed before.
    public func type(
        _ text: String, into colour: Colour, holding whole: String? = nil, in hako: Hako? = nil
    ) async throws {
        try await waitKeyboard(on: colour, in: hako)
        try await Keyboard.type(text)
        try await wait(colour, toHold: whole ?? text, in: hako)
    }

    public func wait(_ colour: Colour, toHold text: String, in hako: Hako? = nil) async throws {
        try await HakoDriver.wait(
            for: "the \(colour) window holds \"\(text)\"", in: hako,
            seen: "it holds \(self.text(colour) ?? "nothing to read")"
        ) {
            self.text(colour) == text
        }
    }

    public func quit() {
        process.terminate()
    }

    private func text(_ colour: Colour) -> String? {
        window(colour).flatMap { Accessibility.find("AXTextArea", in: $0) }
            .flatMap { Accessibility.attribute($0, "AXValue") as? String }
    }

    private func onScreen(_ colour: Colour) -> ScreenWindow? {
        ScreenWindow.onScreen().first {
            $0.pid == process.processIdentifier && $0.title == colour.title
        }
    }

    private func title(_ window: AnyObject?) -> String? {
        window.flatMap { Accessibility.attribute($0 as! AXUIElement, "AXTitle") as? String }
    }

    /// The window, while it is on the desktop that shows or in the Dock.
    private func window(_ colour: Colour) -> AXUIElement? {
        let windows = Accessibility.attribute(app, "AXWindows") as? [AXUIElement] ?? []
        return windows.first { title($0) == colour.title }
    }

    private func found(_ colour: Colour) throws -> AXUIElement {
        guard let window = window(colour) else {
            throw CheckFailure("the \(colour) window is not there")
        }
        return window
    }

    private func set(_ name: String, of colour: Colour) throws {
        let result = AXUIElementSetAttributeValue(
            try found(colour), name as CFString, kCFBooleanTrue)
        try check(
            result == .success, "the \(colour) window takes no \(name) (\(result.rawValue))")
    }
}
