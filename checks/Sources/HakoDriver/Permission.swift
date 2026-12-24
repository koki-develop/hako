import ApplicationServices
import Foundation

/// The permission to control other apps, as macOS keeps it for Hako. It is changed
/// in the record of macOS itself, as System Settings asks for a password on the
/// Macs of CI. Nobody but such a Mac lets that be done, and it is thrown away.
///
/// It counts for a Hako that macOS opened (`Start.opened`). One the checks start
/// by its executable has what the checks themselves are allowed.
public enum Permission {
    private static let record = "/Library/Application Support/com.apple.TCC/TCC.db"
    static let service = "kTCCServiceAccessibility"

    public static func give() throws {
        try write(allowed: true)
    }

    /// Turns it off, as its switch in System Settings does.
    public static func turnOff() throws {
        try write(allowed: false)
    }

    /// Takes Hako off the list, as on a Mac new to it.
    public static func forget() throws {
        try change(
            "delete from access where service = '\(service)'"
                + " and client = '\(try HakoApp.identifier())'")
    }

    private static func write(allowed: Bool) throws {
        try change(
            "insert or replace into access"
                + " (service, client, client_type, auth_value, auth_reason, auth_version, flags)"
                + " values ('\(service)', '\(try HakoApp.identifier())', 0, \(allowed ? 2 : 0),"
                + " 4, 1, 0)")
    }

    private static func change(_ statement: String) throws {
        try HakoApp.requireCI()
        try read(statement)
    }

    @discardableResult
    static func read(_ statement: String) throws -> String {
        try run("/usr/bin/sudo", ["/usr/bin/sqlite3", "-cmd", ".timeout 5000", record, statement])
    }
}

/// The window with the permissions of macOS that something needs.
public enum PermissionsWindow: OrdinaryWindow {
    public static let title = "macOS の許可を設定"
    public static let label = "permissions"

    public static func isWhole(_ hako: Hako) -> Bool {
        !switches(of: hako).isEmpty
    }

    /// Gives the permission to control other apps while its switch shows alone, and
    /// waits until the switch turns on.
    public static func giveControl(_ hako: Hako) async throws {
        let start = Date.now
        try Permission.give()
        try await wait(
            for: "the switch turns on", in: hako,
            seen: "switches: \(switches(of: hako))\n\(Permission.story(since: start))"
        ) { switches(of: hako) == [true] }
    }

    /// Whether each switch is on, from the top.
    public static func switches(of hako: Hako) -> [Bool] {
        guard let window = window(of: hako) else { return [] }
        return all("AXCheckBox", in: window).map {
            (Accessibility.attribute($0, "AXValue") as? NSNumber)?.boolValue ?? false
        }
    }
}
