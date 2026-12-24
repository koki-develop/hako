import AppKit
import ApplicationServices
import Foundation

/// The notices that macOS shows, and what it asks about them.
public enum NoticeCenter {
    private static func app() -> AXUIElement? {
        NSRunningApplication.runningApplications(
            withBundleIdentifier: "com.apple.notificationcenterui"
        ).first.map { AXUIElementCreateApplication($0.processIdentifier) }
    }

    /// All that assistive technology reads there.
    public static func dump() -> String {
        guard let app = app() else { return "no notification center" }
        var lines: [String] = []
        func add(_ element: AXUIElement, _ depth: Int) {
            var actions: CFArray?
            AXUIElementCopyActionNames(element, &actions)
            let words = [
                "AXRole", "AXSubrole", "AXIdentifier", "AXTitle", "AXValue", "AXDescription",
            ]
            .compactMap { name in
                (Accessibility.attribute(element, name) as? String).flatMap {
                    $0.isEmpty ? nil : "\(name.dropFirst(2))=\($0)"
                }
            }
            let names = (actions as? [String] ?? []).map {
                $0.replacingOccurrences(of: "\n", with: "|")
            }
            lines.append(
                String(repeating: "  ", count: depth) + words.joined(separator: " ")
                    + " \(Accessibility.frame(element)) \(names)")
            guard depth < 14 else { return }
            for child in Accessibility.children(element) { add(child, depth + 1) }
        }
        for window in Accessibility.children(app)
        where Accessibility.attribute(window, "AXSubrole") as? String == "AXSystemDialog" {
            add(window, 0)
        }
        return lines.joined(separator: "\n")
    }

    static func every(_ element: AXUIElement, _ depth: Int = 0) -> [AXUIElement] {
        [element]
            + (depth > 14 ? [] : Accessibility.children(element).flatMap { every($0, depth + 1) })
    }

    private static func saying(_ words: String) -> [AXUIElement] {
        guard let app = app() else { return [] }
        return every(app).filter { element in
            ["AXTitle", "AXValue", "AXDescription"].contains {
                (Accessibility.attribute(element, $0) as? String)?.contains(words) == true
            }
        }
    }

    public static func says(_ words: String) -> Bool { !saying(words).isEmpty }

    public static func frame(saying words: String) -> CGRect? {
        saying(words).map(Accessibility.frame).filter { $0.width > 0 }.min {
            $0.width * $0.height < $1.width * $1.height
        }
    }

    /// Whether an element with the words has the action whose name has `action`.
    public static func act(_ action: String, on words: String) -> String {
        for element in saying(words) {
            var names: CFArray?
            AXUIElementCopyActionNames(element, &names)
            for name in names as? [String] ?? [] where name.contains(action) {
                return "\(AXUIElementPerformAction(element, name as CFString).rawValue)"
            }
        }
        return "no such action"
    }
}
