import ApplicationServices
import Foundation

/// What assistive technology reads of the launcher.
public struct LauncherView: CustomStringConvertible {
    /// What the input holds.
    public let input: String
    /// How many rows the page has drawn.
    public let drawn: Int
    /// How many of them are in the window from top to bottom.
    public let whole: Int
    /// The name in the first of those.
    public let first: String
    /// The name in the selected row, or nothing when it is not drawn.
    public let selected: String
    /// Whether the selected row is in the window from top to bottom.
    public let selectedWhole: Bool

    public var description: String {
        "input=\(input) drawn=\(drawn) whole=\(whole) first=\(first) selected=\(selected)"
            + " selected_whole=\(selectedWhole ? 1 : 0)"
    }
}

public enum Accessibility {
    /// What the launcher shows, or nil while the page is not there to read: the
    /// first time anything asks, WebKit has not made it yet.
    public static func view(of hako: Hako) -> LauncherView? {
        guard let launcher = read(hako) else { return nil }
        let whole = launcher.rows.filter(launcher.isWhole)
        let selected = launcher.rows.first(where: isSelected)
        return LauncherView(
            input: attribute(launcher.input, "AXValue") as? String ?? "",
            drawn: launcher.rows.count,
            whole: whole.count,
            first: whole.first.map(name) ?? "",
            selected: selected.map(name) ?? "",
            selectedWhole: selected.map(launcher.isWhole) ?? false)
    }

    public static func place(windowOf pid: pid_t, _ frame: CGRect) -> String {
        let app = AXUIElementCreateApplication(pid)
        guard
            let window = children(app).first(where: {
                attribute($0, "AXRole") as? String == "AXWindow"
            })
        else { return "no window" }
        var origin = frame.origin
        var size = frame.size
        let moved = AXUIElementSetAttributeValue(
            window, "AXPosition" as CFString, AXValueCreate(.cgPoint, &origin)!)
        let sized = AXUIElementSetAttributeValue(
            window, "AXSize" as CFString, AXValueCreate(.cgSize, &size)!)
        return "\(moved.rawValue) \(sized.rawValue)"
    }

    public static func fullScreen(windowOf pid: pid_t, _ on: Bool) -> String {
        let app = AXUIElementCreateApplication(pid)
        guard
            let window = children(app).first(where: {
                attribute($0, "AXRole") as? String == "AXWindow"
            })
        else { return "no window" }
        let set = AXUIElementSetAttributeValue(
            window, "AXFullScreen" as CFString, (on ? kCFBooleanTrue : kCFBooleanFalse)!)
        return "\(set.rawValue)"
    }

    public static func areaText(of pid: pid_t) -> String {
        let app = AXUIElementCreateApplication(pid)
        for window in children(app) {
            if let area = find("AXTextArea", in: window) {
                return attribute(area, "AXValue") as? String ?? "?"
            }
        }
        return "-"
    }

    public static func otherText(in hako: Hako) -> String { areaText(of: hako.pid) }

    /// The middle of the row with the name, in points from the top left of the
    /// screens.
    public static func middle(ofRow named: String, in hako: Hako) -> CGPoint? {
        guard let frame = frame(ofRow: named, in: hako) else { return nil }
        return CGPoint(x: frame.midX, y: frame.midY)
    }

    /// Where the row with the name is, in points from the top left of the
    /// screens.
    public static func frame(ofRow named: String, in hako: Hako) -> CGRect? {
        guard let launcher = read(hako),
            let row = launcher.rows.first(where: { name($0) == named })
        else { return nil }
        return frame(row)
    }

    /// Where the input is, in points from the top left of the screens.
    public static func inputFrame(in hako: Hako) -> CGRect? {
        read(hako).map { frame($0.input) }
    }

    /// A point in the list's padding, left of the first row in the window: the
    /// rows start 8 points in from the edge of the window.
    public static func padding(in hako: Hako) -> CGPoint? {
        guard let launcher = read(hako), let row = launcher.rows.first(where: launcher.isWhole)
        else { return nil }
        return CGPoint(x: launcher.bounds.minX + 4, y: frame(row).midY)
    }

    private struct Read {
        let input: AXUIElement
        let rows: [AXUIElement]
        let bounds: CGRect
        let top: CGFloat

        func isWhole(_ row: AXUIElement) -> Bool {
            let frame = Accessibility.frame(row)
            return frame.minY >= top - 0.5 && frame.maxY <= bounds.maxY + 0.5
        }
    }

    private static func read(_ hako: Hako) -> Read? {
        let app = AXUIElementCreateApplication(hako.pid)
        guard let window = children(app).first(where: { find("AXTextField", in: $0) != nil }),
            let input = find("AXTextField", in: window)
        else { return nil }
        return Read(
            input: input,
            rows: find("AXList", in: window).map(children) ?? [],
            bounds: frame(window),
            top: frame(input).maxY)
    }

    static func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
        var value: AnyObject?
        return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success
            ? value : nil
    }

    static func children(_ element: AXUIElement) -> [AXUIElement] {
        attribute(element, "AXChildren") as? [AXUIElement] ?? []
    }

    static func frame(_ element: AXUIElement) -> CGRect {
        var position = CGPoint.zero
        var size = CGSize.zero
        if let value = attribute(element, "AXPosition") {
            AXValueGetValue(value as! AXValue, .cgPoint, &position)
        }
        if let value = attribute(element, "AXSize") {
            AXValueGetValue(value as! AXValue, .cgSize, &size)
        }
        return CGRect(origin: position, size: size)
    }

    private static func find(_ role: String, in element: AXUIElement, depth: Int = 0)
        -> AXUIElement?
    {
        if attribute(element, "AXRole") as? String == role { return element }
        if depth == 20 { return nil }
        for child in children(element) {
            if let found = find(role, in: child, depth: depth + 1) { return found }
        }
        return nil
    }

    /// A row holds the icon and the name, and the name may be read on the row or
    /// only on the text inside it.
    private static func name(_ row: AXUIElement) -> String {
        for key in ["AXTitle", "AXValue", "AXDescription"] {
            if let words = attribute(row, key) as? String, !words.isEmpty { return words }
        }
        return children(row).lazy.map(name).first { !$0.isEmpty } ?? ""
    }

    private static func isSelected(_ row: AXUIElement) -> Bool {
        attribute(row, "AXSelected") as? Bool == true
    }
}
