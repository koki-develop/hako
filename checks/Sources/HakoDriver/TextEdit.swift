import AppKit
import ApplicationServices
import Foundation

/// TextEdit as the app a person was typing in: what is typed lands in its
/// document only while it has the keyboard.
public enum TextEdit {
    private static let identifier = "com.apple.TextEdit"

    /// Opens an empty document, which takes the keyboard.
    public static func openEmptyDocument() throws {
        let file = FileManager.default.temporaryDirectory
            .appending(path: "hako-typed-\(UUID().uuidString).txt")
        try Data().write(to: file)
        try run("/usr/bin/open", ["-b", identifier, file.path])
    }

    /// Opens an empty document, and types in it once it is there and in front.
    public static func typeInEmptyDocument(_ text: String) async throws {
        try openEmptyDocument()
        try await wait(toHold: "", "TextEdit has an empty document")
        try await waitInFront()
        try await Keyboard.type(text)
        try await wait(toHold: text, "TextEdit has the keyboard")
    }

    /// Opens a document with styles, and waits until it is there and in front. One
    /// that gets an image has to be made for that: TextEdit cannot save an image in
    /// another, asks about it when it quits, and stays there for the checks after.
    public static func openDocument(
        rtf: String, holding text: String, forImages: Bool = false
    ) async throws {
        let name = "hako-styled-\(UUID().uuidString)"
        let folder = FileManager.default.temporaryDirectory
        let file = folder.appending(path: forImages ? "\(name).rtfd" : "\(name).rtf")
        if forImages {
            try FileManager.default.createDirectory(at: file, withIntermediateDirectories: false)
        }
        try Data(rtf.utf8).write(to: forImages ? file.appending(path: "TXT.rtf") : file)
        try run("/usr/bin/open", ["-b", identifier, file.path])
        try await wait(toHold: text, "TextEdit has the document with styles")
        try await waitInFront()
    }

    /// Brings TextEdit to the front as it is, without opening anything.
    public static func activate() throws {
        try osascript("tell application \"TextEdit\" to activate")
    }

    /// Waits until TextEdit is in front with a window on the screen. It stays there
    /// while the launcher shows over it, unless Hako was opened and is in front
    /// itself.
    public static func waitInFront(in hako: Hako? = nil) async throws {
        try await HakoDriver.wait(
            for: "TextEdit is in front", in: hako,
            seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")"
        ) {
            guard isOnScreen(), let pid = try process() else { return false }
            return (try? Desktop.isInFront(pid)) == true
        }
    }

    /// Waits until TextEdit is in front and asks about a document that is not saved,
    /// as keys go there only then.
    public static func waitToAskInFront(in hako: Hako? = nil) async throws {
        try await waitInFront(in: hako)
        try await HakoDriver.wait(for: "TextEdit asks about what is not saved", in: hako) {
            app().flatMap { Accessibility.find("AXSheet", in: $0) } != nil
        }
    }

    /// The process of TextEdit, or nil while it does not run.
    public static func process() throws -> pid_t? {
        try Desktop.processes(of: identifier).first
    }

    public static func quit() throws {
        try Desktop.quit(identifier)
    }

    /// What the document holds, or nil while there is none to read.
    public static func text() -> String? {
        app().flatMap { Accessibility.find("AXTextArea", in: $0) }
            .flatMap { Accessibility.attribute($0, "AXValue") as? String }
    }

    /// Selects the text in the document.
    public static func select(_ part: String) throws {
        guard let area = app().flatMap({ Accessibility.find("AXTextArea", in: $0) }),
            let whole = text()
        else { throw CheckFailure("TextEdit has no text") }
        let found = (whole as NSString).range(of: part)
        var range = CFRange(location: found.location, length: found.length)
        guard let value = AXValueCreate(.cfRange, &range) else {
            throw CheckFailure("no range")
        }
        try set("AXSelectedTextRange", of: area, to: value)
    }

    /// Where the window of the document is, in points from the top left of the
    /// screens.
    public static func frame() throws -> CGRect {
        Accessibility.frame(try window())
    }

    /// Moves the window of the document there, and makes it as large.
    public static func place(_ frame: CGRect) async throws {
        try await HakoDriver.wait(for: "TextEdit has a window") { (try? Self.window()) != nil }
        let window = try window()
        var origin = frame.origin
        var size = frame.size
        guard let position = AXValueCreate(.cgPoint, &origin),
            let extent = AXValueCreate(.cgSize, &size)
        else { throw CheckFailure("the frame \(frame) is not one to give a window") }
        try set("AXPosition", of: window, to: position)
        try set("AXSize", of: window, to: extent)
    }

    /// Puts the document in full screen, or takes it out, and waits until the
    /// window has done so.
    public static func setFullScreen(_ on: Bool, in hako: Hako) async throws {
        try set("AXFullScreen", of: try window(), to: on as CFBoolean)
        let display = CGDisplayBounds(CGMainDisplayID())
        try await HakoDriver.wait(
            for: "TextEdit is \(on ? "in" : "out of") full screen", in: hako,
            seen: "its window is at \((try? frame()) ?? .null) and on the screen: \(isOnScreen())"
        ) {
            // While macOS slides the window, there may be none to read.
            guard let place = try? frame() else { return false }
            return isOnScreen() && (place == display) == on
        }
        // The window has its new size before macOS is done sliding it in.
        try await pause(.seconds(2))
    }

    /// Whether the window of the document is on the screen, and not in a space
    /// that is not showing.
    public static func isOnScreen() -> Bool {
        ScreenWindow.onScreen().contains { $0.owner == "TextEdit" && $0.layer == 0 }
    }

    private static func app() -> AXUIElement? {
        (try? process()).map(AXUIElementCreateApplication)
    }

    private static func window() throws -> AXUIElement {
        guard let window = app().flatMap({ Accessibility.find("AXWindow", in: $0) }) else {
            throw CheckFailure("TextEdit has no window")
        }
        return window
    }

    private static func set(_ name: String, of window: AXUIElement, to value: CFTypeRef) throws {
        let result = AXUIElementSetAttributeValue(window, name as CFString, value)
        try check(result == .success, "TextEdit's window takes no \(name) (\(result.rawValue))")
    }

    /// Waits until the document holds the text.
    public static func wait(toHold text: String, in hako: Hako? = nil, _ what: String)
        async throws
    {
        try await HakoDriver.wait(
            for: what, in: hako,
            seen: self.text().map { "TextEdit has \"\($0)\"" } ?? "TextEdit has no document"
        ) {
            self.text() == text
        }
    }
}
