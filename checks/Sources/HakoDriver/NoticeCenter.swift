import AppKit
import ApplicationServices
import Foundation

/// The notices that macOS shows at the top right, and what it asks about them there.
public enum NoticeCenter {
    private static let agent = "com.apple.notificationcenterui"
    private static var domain: String { "gui/\(getuid())" }

    /// Has macOS show notices while the body runs. The runners have that off, and macOS
    /// refuses all notices then. After it they are off again, so that none is over what
    /// another check does.
    public static func on(_ body: () async throws -> Void) async throws {
        try HakoApp.requireCI()
        guard app() == nil else { return try await body() }
        defer {
            _ = try? run("/bin/launchctl", ["bootout", "\(domain)/\(agent).agent"])
            _ = try? run("/bin/launchctl", ["disable", "\(domain)/\(agent).agent"])
        }
        try run("/bin/launchctl", ["enable", "\(domain)/\(agent).agent"])
        try run(
            "/bin/launchctl",
            ["bootstrap", domain, "/System/Library/LaunchAgents/\(agent).plist"])
        try await wait(for: "macOS can show notices", timeout: .seconds(20)) { app() != nil }
        try await body()
    }

    /// Opens the list of all notices, which a notice stays in once it is out of sight, or
    /// closes it.
    public static func toggleList() async throws {
        let wasOpen = isListOpen()
        // The clock.
        let display = CGDisplayBounds(CGMainDisplayID())
        try await Pointer.click(at: CGPoint(x: display.maxX - 30, y: display.minY + 12))
        try await wait(
            for: "the list of the notices \(wasOpen ? "closes" : "opens")", seen: "\(texts())"
        ) { isListOpen() != wasOpen }
    }

    private static func isListOpen() -> Bool {
        elements().contains {
            Accessibility.attribute($0, "AXIdentifier") as? String == "widget-editor-button"
        }
    }

    /// Whether something there says the words.
    public static func says(_ words: String) -> Bool { !saying(words).isEmpty }

    /// Presses the notice with the words once it is where it stays: it slides in. macOS shows
    /// notices of its own too, such as one of what can run in the background, and each new one
    /// pushes the others down. So the pointer goes there first, and what is under it by then
    /// says whether to press or to go after the notice.
    public static func press(_ words: String, in hako: Hako) async throws {
        let clock = ContinuousClock()
        let end = clock.now + patience
        while true {
            var last: CGRect?
            try await wait(
                for: "the notice is still", in: hako, timeout: end - clock.now,
                every: .milliseconds(200), seen: "\(texts())"
            ) {
                let now = frame(saying: words)
                defer { last = now }
                return now != nil && now == last
            }
            guard let last else { continue }
            let point = CGPoint(x: last.midX, y: last.midY)
            try await Pointer.move(to: point)
            if isAt(point, words) {
                try await Pointer.hold(at: point) {}
                return
            }
            say("the notice went elsewhere: \(texts())")
        }
    }

    /// Whether a press at the point goes to the notice with the words. What is there is
    /// asked last, as reading all the notices takes a while.
    private static func isAt(_ point: CGPoint, _ words: String) -> Bool {
        let notice = saying(words)
        guard let app = app() else { return false }
        var found: AXUIElement?
        AXUIElementCopyElementAtPosition(app, Float(point.x), Float(point.y), &found)
        guard let found else { return false }
        return notice.contains { CFEqual($0, found) }
    }

    /// Where the text with the words is, in points from the top left of the screens.
    private static func frame(saying words: String) -> CGRect? {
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
        (try? Desktop.processes(of: agent))?.first.map(AXUIElementCreateApplication)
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
