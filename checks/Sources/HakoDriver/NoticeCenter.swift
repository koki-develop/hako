import AppKit
import ApplicationServices
import Foundation

/// The notices that macOS shows at the top right, and what it asks about them there.
public enum NoticeCenter {
    private static let agent = "com.apple.notificationcenterui"
    private static var domain: String { "gui/\(getuid())" }

    /// The runners have it off, and macOS refuses all notices then.
    public static func start() async throws {
        try run("/bin/launchctl", ["enable", "\(domain)/\(agent).agent"])
        // It fails when it runs already.
        _ = try? run(
            "/bin/launchctl",
            ["bootstrap", domain, "/System/Library/LaunchAgents/\(agent).plist"])
        try await wait(for: "macOS can show notices", timeout: .seconds(20)) { app() != nil }
    }

    /// As it was, so that no notice is over what another check does.
    public static func stop() throws {
        _ = try? run("/bin/launchctl", ["bootout", "\(domain)/\(agent).agent"])
        try run("/bin/launchctl", ["disable", "\(domain)/\(agent).agent"])
    }

    /// Whether something there says the words.
    public static func says(_ words: String) -> Bool { !saying(words).isEmpty }

    /// Where the text with the words is, in points from the top left of the screens.
    public static func frame(saying words: String) -> CGRect? {
        let texts = saying(words).filter {
            Accessibility.attribute($0, "AXRole") as? String == "AXStaticText"
        }
        return texts.first.map(Accessibility.frame)
    }

    /// Lets the app with the name show notices, which macOS asks in a notice.
    public static func allow(_ name: String) throws {
        // Its title, on a Mac in English. "Don’t Allow" has another name before the end.
        for notice in saying("“\(name)” Notifications") {
            var actions: CFArray?
            AXUIElementCopyActionNames(notice, &actions)
            let allow = (actions as? [String])?.first { $0.hasPrefix("Name:Allow\n") }
            guard let allow else { continue }
            try check(
                AXUIElementPerformAction(notice, allow as CFString) == .success,
                "macOS lets \(name) show notices")
            return
        }
        throw CheckFailure("macOS does not ask about the notices of \(name): \(texts())")
    }

    /// All that it says, for when a check fails.
    public static func texts() -> [String] {
        elements().compactMap { Accessibility.attribute($0, "AXValue") as? String }
    }

    private static func app() -> AXUIElement? {
        NSRunningApplication.runningApplications(withBundleIdentifier: agent)
            .first.map { AXUIElementCreateApplication($0.processIdentifier) }
    }

    private static func saying(_ words: String) -> [AXUIElement] {
        elements().filter { element in
            ["AXValue", "AXDescription"].contains {
                (Accessibility.attribute(element, $0) as? String)?.contains(words) == true
            }
        }
    }

    private static func elements() -> [AXUIElement] {
        func all(_ element: AXUIElement, _ depth: Int) -> [AXUIElement] {
            let children = depth < 14 ? Accessibility.children(element) : []
            return [element] + children.flatMap { all($0, depth + 1) }
        }
        return app().map { all($0, 0) } ?? []
    }
}
