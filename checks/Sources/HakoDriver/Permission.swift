import ApplicationServices
import Foundation

/// The permission to control other apps, as macOS keeps it for Hako. It is changed
/// in the record of macOS itself, which only a Mac of CI lets anyone do, and which
/// is thrown away with it.
public enum Permission {
    private static let record = "/Library/Application Support/com.apple.TCC/TCC.db"
    private static let service = "kTCCServiceAccessibility"

    public static func give() throws {
        try write(allowed: true)
    }

    /// Turns it off, as its switch in System Settings does.
    public static func turnOff() throws {
        try write(allowed: false)
    }

    /// Takes Hako off the list, as on a Mac new to it.
    public static func forget() throws {
        try HakoApp.requireCI()
        try run(
            "/usr/bin/sudo",
            [
                "/usr/bin/sqlite3", record,
                "delete from access where service = '\(service)'"
                    + " and client = '\(try HakoApp.identifier())'",
            ])
    }

    /// What macOS keeps for Hako.
    public static func rows() throws -> String {
        try HakoApp.requireCI()
        return try run(
            "/usr/bin/sudo",
            [
                "/usr/bin/sqlite3", record,
                "select client, client_type, auth_value, auth_reason, hex(csreq), flags"
                    + " from access where service = '\(service)' and client like '%hako%'",
            ])
    }

    /// Whether macOS keeps that it is given.
    public static func isGiven() throws -> Bool {
        try rows().contains("|0|2|")
    }

    /// Lets System Settings change the permission without a password.
    public static func letSettingsChangeIt() throws {
        try HakoApp.requireCI()
        for right in ["", ".security", ".accessibility"] {
            try run(
                "/usr/bin/sudo",
                [
                    "/usr/bin/security", "authorizationdb", "write",
                    "system.preferences\(right)", "allow",
                ])
        }
    }

    private static func write(allowed: Bool) throws {
        try HakoApp.requireCI()
        let identifier = try HakoApp.identifier()
        try run(
            "/usr/bin/sudo",
            [
                "/usr/bin/sqlite3", record,
                "insert or replace into access"
                    + " (service, client, client_type, auth_value, auth_reason, auth_version, flags)"
                    + " values ('\(service)', '\(identifier)', 0, \(allowed ? 2 : 0), 4, 1, 0)",
            ])
    }
}

/// The window with the permissions of macOS alone.
public enum PermissionsWindow: OrdinaryWindow {
    public static let title = "macOS の許可を設定"
    public static let label = "permissions"

    public static func isWhole(_ hako: Hako) -> Bool {
        !switches(of: hako).isEmpty
    }

    /// Presses the first switch as assistive technology does.
    public static func pressSwitch(of hako: Hako) throws {
        guard let window = window(of: hako),
            let first = ["AXCheckBox", "AXSwitch"].flatMap({ all($0, in: window) }).first
        else { throw CheckFailure("there is no switch") }
        try check(
            AXUIElementPerformAction(first, kAXPressAction as CFString) == .success,
            "the switch was not pressed")
    }

    /// Whether each switch is on, from the top.
    public static func switches(of hako: Hako) -> [Bool] {
        guard let window = window(of: hako) else { return [] }
        return ["AXCheckBox", "AXSwitch"].flatMap { all($0, in: window) }
            .map { (Accessibility.attribute($0, "AXValue") as? Int ?? 0) == 1 }
    }
}

/// The steps to a permission, beside System Settings.
public enum StepsWindow {
    public static func window(of hako: Hako) -> ScreenWindow? {
        ScreenWindow.onScreen().first { $0.pid == hako.pid && $0.title == "Hako の許可" }
    }
}
