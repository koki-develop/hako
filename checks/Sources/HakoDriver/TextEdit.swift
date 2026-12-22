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

    /// What the document holds, or nil while there is none to read.
    public static func text() -> String? {
        let running = NSRunningApplication.runningApplications(withBundleIdentifier: identifier)
        guard let app = running.first(where: { !$0.isTerminated }) else { return nil }
        let element = AXUIElementCreateApplication(app.processIdentifier)
        return Accessibility.find("AXTextArea", in: element)
            .flatMap { Accessibility.attribute($0, "AXValue") as? String }
    }

    /// Waits until the document holds the text.
    public static func wait(toHold text: String, in hako: Hako, _ what: String) async throws {
        try await HakoDriver.wait(
            for: what, in: hako,
            seen: self.text().map { "TextEdit has \"\($0)\"" } ?? "TextEdit has no document"
        ) {
            self.text() == text
        }
    }
}
