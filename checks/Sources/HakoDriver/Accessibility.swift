import ApplicationServices
import Foundation

/// What assistive technology reads of the launcher.
public struct LauncherView: CustomStringConvertible {
    /// What the input holds.
    public let input: String
    /// What the input says while it is empty, which tells the screens apart.
    public let placeholder: String
    /// The names in the rows the page has drawn.
    public let names: [String]
    /// How many of them are in the list from top to bottom.
    public let whole: Int
    /// The name in the first of those.
    public let first: String
    /// The name in the selected row, or nothing when there is none.
    public let selected: String
    /// Whether the selected row is in the list from top to bottom.
    public let selectedWhole: Bool
    /// Whether the input points at the selected row, and at nothing else. The
    /// keyboard stays in the input, so this is how VoiceOver finds the row.
    public let pointsAtSelected: Bool
    /// Whether the input says that its list is open.
    public let expanded: Bool

    /// How many rows the page has drawn.
    public var drawn: Int { names.count }

    public var description: String {
        "input=\(input) placeholder=\(placeholder) drawn=\(drawn) names=\(names) whole=\(whole) first=\(first) selected=\(selected)"
            + " selected_whole=\(selectedWhole ? 1 : 0)"
            + " points_at_selected=\(pointsAtSelected ? 1 : 0) expanded=\(expanded ? 1 : 0)"
    }
}

public enum Accessibility {
    /// What the launcher shows, or nil while the page is not there to read: the
    /// first time anything asks, WebKit has not made it yet. Another `panel` of Hako
    /// that shows the same, the clipboard history over the launcher, is read the same way.
    public static func view(of hako: Hako, panel: String = Launcher.panel) -> LauncherView? {
        guard let launcher = read(hako, panel) else { return nil }
        let whole = launcher.rows.filter(launcher.isWhole)
        let selected = launcher.rows.first(where: isSelected)
        let pointedAt = attribute(launcher.input, "AXSelectedChildren") as? [AXUIElement] ?? []
        return LauncherView(
            input: attribute(launcher.input, "AXValue") as? String ?? "",
            placeholder: attribute(launcher.input, "AXPlaceholderValue") as? String ?? "",
            names: launcher.rows.map(name),
            whole: whole.count,
            first: whole.first.map(name) ?? "",
            selected: selected.map(name) ?? "",
            selectedWhole: selected.map(launcher.isWhole) ?? false,
            pointsAtSelected: selected.map { pointedAt == [$0] } ?? false,
            expanded: attribute(launcher.input, "AXExpanded") as? Bool ?? false)
    }

    /// The middle of the row with the name, in points from the top left of the
    /// screens.
    public static func middle(
        ofRow named: String, in hako: Hako, panel: String = Launcher.panel
    ) -> CGPoint? {
        guard let frame = frame(ofRow: named, in: hako, panel: panel) else { return nil }
        return CGPoint(x: frame.midX, y: frame.midY)
    }

    /// Where the row with the name is, in points from the top left of the
    /// screens.
    public static func frame(
        ofRow named: String, in hako: Hako, panel: String = Launcher.panel
    ) -> CGRect? {
        guard let launcher = read(hako, panel),
            let row = launcher.rows.first(where: { name($0) == named })
        else { return nil }
        return frame(row)
    }

    /// Where the input is, in points from the top left of the screens.
    public static func inputFrame(in hako: Hako) -> CGRect? {
        read(hako, Launcher.panel).map { frame($0.input) }
    }

    /// A point in the list's padding, left of the first row in the window: the
    /// rows start 8 points in from the edge of the window.
    public static func padding(in hako: Hako) -> CGPoint? {
        guard let launcher = read(hako, Launcher.panel),
            let row = launcher.rows.first(where: launcher.isWhole)
        else { return nil }
        return CGPoint(x: launcher.bounds.minX + 4, y: frame(row).midY)
    }

    /// The texts the launcher draws, each by itself. The title of its page is none.
    public static func texts(in hako: Hako) -> [String] {
        func texts(_ element: AXUIElement) -> [String] {
            if attribute(element, "AXRole") as? String == "AXStaticText" {
                return [attribute(element, "AXValue") as? String ?? ""]
            }
            return children(element).flatMap(texts)
        }
        return window(of: hako).map(texts) ?? []
    }

    /// What the list of actions says, one action to an element, or the question in its
    /// place. Nil while neither is open, and while nothing typed there is found.
    public static func actions(in hako: Hako, panel: String = Launcher.panel) -> [String]? {
        window(of: hako, panel).flatMap(listOfActions).map { $0.map(name) }
    }

    /// The input over the list of actions: its name, what it holds and where it is.
    public static func actionsInput(
        in hako: Hako, panel: String = Launcher.panel
    ) -> (name: String, text: String, frame: CGRect)? {
        window(of: hako, panel).flatMap(actionsDialog)
            .flatMap { find("AXComboBox", in: $0) }
            .map { input in
                let names = ["AXTitle", "AXDescription"].lazy
                    .compactMap { attribute(input, $0) as? String }
                return (
                    names.first { !$0.isEmpty } ?? "",
                    attribute(input, "AXValue") as? String ?? "", frame(input)
                )
            }
    }

    private static func listOfActions(_ window: AXUIElement) -> [AXUIElement]? {
        let list = actionsDialog(window).flatMap { find("AXList", in: $0) }
        guard let rows = (list ?? find("AXMenu", in: window)).map(children), !rows.isEmpty
        else { return nil }
        return rows
    }

    /// The actions are a dialog with an input, and the choice of a hotkey is one without.
    private static func actionsDialog(_ window: AXUIElement) -> AXUIElement? {
        find(dialog, as: "AXSubrole", in: window)
            .flatMap { find("AXComboBox", in: $0) == nil ? nil : $0 }
    }

    private static let dialog = "AXApplicationDialog"

    /// What the launcher says while the hotkey of an item is chosen, or nil while
    /// none is. Its texts are put together without the spaces in them.
    public static func hotkeyChoice(in hako: Hako) -> String? {
        window(of: hako).flatMap { find(dialog, as: "AXSubrole", in: $0) }
            .flatMap { find("AXComboBox", in: $0) == nil ? $0 : nil }
            .map { words($0).joined().filter { $0 != " " } }
    }

    /// The words in the launcher, from the top, whichever screen it shows.
    public static func words(in hako: Hako) -> [String] {
        window(of: hako).map(words) ?? []
    }

    private static func words(_ element: AXUIElement) -> [String] {
        if attribute(element, "AXRole") as? String == "AXStaticText" {
            return [attribute(element, "AXValue") as? String ?? ""]
        }
        return children(element).flatMap(words)
    }

    /// Where the launcher itself is, in points from the top left of the screens: the
    /// window without what shows below the launcher. It ends with the keys at its bottom.
    public static func body(of hako: Hako) -> CGRect? {
        guard let window = window(of: hako) else { return nil }
        var body = frame(window)
        if let footer = footer(in: window) { body.size.height = footer.maxY - body.minY }
        return body
    }

    /// Where the actions are, with the input over them, or what has their place.
    public static func actionsFrame(in hako: Hako) -> CGRect? {
        window(of: hako)
            .flatMap { find(dialog, as: "AXSubrole", in: $0) ?? find("AXMenu", in: $0) }
            .map { frame($0) }
    }

    /// Where an action is.
    public static func frame(
        ofAction named: String, in hako: Hako, panel: String = Launcher.panel
    ) -> CGRect? {
        window(of: hako, panel).flatMap(listOfActions)
            .flatMap { $0.first { name($0).hasPrefix(named) } }.map { frame($0) }
    }

    /// Where the buttons are, by what they say: the one that goes back, where there is
    /// one, and the keys at the bottom from the left.
    public static func keys(
        in hako: Hako, panel: String = Launcher.panel
    ) -> [(name: String, frame: CGRect)] {
        guard let window = window(of: hako, panel) else { return [] }
        return keys(window).map { (name: name($0), frame: frame($0)) }
    }

    /// The buttons of the launcher. The one that opens the actions says that it does.
    private static func keys(_ element: AXUIElement) -> [AXUIElement] {
        switch attribute(element, "AXRole") as? String {
        case "AXButton", "AXPopUpButton", "AXMenuButton": [element]
        // What is open has buttons of its own.
        case "AXMenu": []
        default:
            attribute(element, "AXSubrole") as? String == dialog
                ? [] : children(element).flatMap(keys)
        }
    }

    /// The bottom of the launcher, by a button under the input, which is in the middle of
    /// it. The one that goes back is beside the input, and can be the only one.
    private static func footer(in window: AXUIElement) -> CGRect? {
        let input = find("AXComboBox", in: window).map { frame($0).maxY } ?? -.infinity
        guard let key = keys(window).map({ frame($0) }).last(where: { $0.minY >= input })
        else { return nil }
        return CGRect(
            x: key.minX, y: key.midY - Launcher.footerHeight / 2, width: key.width,
            height: Launcher.footerHeight)
    }

    private struct Read {
        let input: AXUIElement
        let rows: [AXUIElement]
        let bounds: CGRect
        let top: CGFloat
        let bottom: CGFloat

        func isWhole(_ row: AXUIElement) -> Bool {
            let frame = Accessibility.frame(row)
            return frame.minY >= top - 0.5 && frame.maxY <= bottom + 0.5
        }
    }

    /// The window of the launcher, or of another panel of Hako.
    static func window(of hako: Hako, _ label: String = Launcher.panel) -> AXUIElement? {
        children(AXUIElementCreateApplication(hako.pid)).first {
            attribute($0, "AXIdentifier") as? String == label
        }
    }

    private static func read(_ hako: Hako, _ panel: String) -> Read? {
        guard
            let window = window(of: hako, panel),
            let input = find("AXComboBox", in: window)
        else { return nil }
        return Read(
            input: input,
            rows: rows(in: window),
            bounds: frame(window),
            top: frame(input).maxY,
            bottom: footer(in: window)?.minY ?? frame(window).maxY)
    }

    /// The rows of the list, which the actions over it are none of.
    private static func rows(in window: AXUIElement) -> [AXUIElement] {
        guard let list = find("AXList", in: window) else { return [] }
        let ofActions = actionsDialog(window).flatMap { find("AXList", in: $0) }
        return list == ofActions ? [] : children(list)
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

    static func find(
        _ role: String, as kind: String = "AXRole", in element: AXUIElement, depth: Int = 0
    ) -> AXUIElement? {
        if attribute(element, kind) as? String == role { return element }
        if depth == 20 { return nil }
        for child in children(element) {
            if let found = find(role, as: kind, in: child, depth: depth + 1) { return found }
        }
        return nil
    }

    /// A row holds the icon and the name, and the name may be read on the row or
    /// only on the text inside it.
    static func name(_ row: AXUIElement) -> String {
        for key in ["AXTitle", "AXValue", "AXDescription"] {
            if let words = attribute(row, key) as? String, !words.isEmpty { return words }
        }
        return children(row).lazy.map(name).first { !$0.isEmpty } ?? ""
    }

    static func isSelected(_ row: AXUIElement) -> Bool {
        attribute(row, "AXSelected") as? Bool == true
    }
}
