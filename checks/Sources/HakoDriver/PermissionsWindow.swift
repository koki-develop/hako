import ApplicationServices

/// The window with the permissions something needs.
public enum PermissionsWindow: OrdinaryWindow {
    public static let title = "macOS の許可を設定"
    public static let label = "permissions"

    public static func isWhole(_ hako: Hako) -> Bool {
        !switches(in: hako).isEmpty
    }

    /// Whether the switch of each permission is on, from the top.
    public static func switches(in hako: Hako) -> [Bool] {
        guard let window = window(of: hako) else { return [] }
        return ["AXCheckBox", "AXSwitch"].flatMap { all($0, in: window) }
            .map { Accessibility.attribute($0, "AXValue") as? Int == 1 }
    }
}
