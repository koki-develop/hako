import ApplicationServices
import Foundation

/// What assistive technology reads of the launcher.
public struct LauncherView: CustomStringConvertible {
    /// What the input holds.
    public let input: String
    /// The names in the rows the page has drawn.
    public let names: [String]
    /// How many of them are in the window from top to bottom.
    public let whole: Int
    /// The name in the first of those.
    public let first: String
    /// The name in the selected row, or nothing when it is not drawn.
    public let selected: String
    /// Whether the selected row is in the window from top to bottom.
    public let selectedWhole: Bool

    /// How many rows the page has drawn.
    public var drawn: Int { names.count }

    public var description: String {
        "input=\(input) drawn=\(drawn) names=\(names) whole=\(whole) first=\(first) selected=\(selected)"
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
            names: launcher.rows.map(name),
            whole: whole.count,
            first: whole.first.map(name) ?? "",
            selected: selected.map(name) ?? "",
            selectedWhole: selected.map(launcher.isWhole) ?? false)
    }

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

    /// PROBE: everything macOS says of the input, and what has the focus.
    public static func dump(_ hako: Hako) -> String {
        guard let launcher = read(hako) else { return "nothing to read" }
        var names: CFArray?
        AXUIElementCopyAttributeNames(launcher.input, &names)
        var lines: [String] = []
        for key in (names as? [String] ?? []).sorted() {
            let value = attribute(launcher.input, key)
            if let elements = value as? [AXUIElement] {
                lines.append(
                    "  \(key) = [\(elements.prefix(4).map(brief).joined(separator: ", "))]")
            } else if let value, CFGetTypeID(value) == AXUIElementGetTypeID() {
                lines.append("  \(key) = \(brief(value as! AXUIElement))")
            } else if let value {
                lines.append("  \(key) = \(String(describing: value).prefix(120))")
            }
        }
        let focused = attribute(AXUIElementCreateSystemWide(), "AXFocusedUIElement")
        let app = attribute(
            AXUIElementCreateApplication(hako.pid), "AXFocusedUIElement")
        lines.append("  system focus = \(focused.map { brief($0 as! AXUIElement) } ?? "none")")
        lines.append("  hako focus = \(app.map { brief($0 as! AXUIElement) } ?? "none")")
        return lines.joined(separator: "\n")
    }

    private static func brief(_ element: AXUIElement) -> String {
        "\(attribute(element, "AXRole") as? String ?? "?"):\(name(element))"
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
        guard
            let window = children(app).first(where: {
                attribute($0, "AXIdentifier") as? String == "launcher"
            }),
            let input = find("AXComboBox", in: window) ?? find("AXTextField", in: window)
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

    static func find(_ role: String, in element: AXUIElement, depth: Int = 0)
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
