import ApplicationServices
import Foundation

/// The permissions of Hako, as macOS keeps them. They are changed in the record of
/// macOS itself, as System Settings asks for a password on the Macs of CI. Nobody but
/// such a Mac lets that be done, and it is thrown away.
///
/// They count for a Hako that macOS opened (`Start.opened`). One the checks start
/// by its executable has what the checks themselves are allowed.
public enum Permission: String, CaseIterable, Sendable {
    /// To control other apps.
    case control = "kTCCServiceAccessibility"
    /// To take pictures of the screen.
    case seeScreen = "kTCCServiceScreenCapture"

    private static let record = "/Library/Application Support/com.apple.TCC/TCC.db"

    /// Twice, as macOS hears of a change of its record before the change is whole. It then
    /// can keep what it read there, and give Hako no titles of windows until the next change.
    public func give() throws {
        for _ in 0..<2 { try write(allowed: true) }
        if self == .seeScreen { try Self.askNoMore() }
    }

    /// Turns it off, as its switch in System Settings does.
    public func turnOff() throws {
        try write(allowed: false)
    }

    /// Takes Hako off the list, as on a Mac new to it.
    public func forget() throws {
        try Self.change(
            "delete from access where service = '\(rawValue)'"
                + " and client = '\(try HakoApp.identifier())'")
    }

    private func write(allowed: Bool) throws {
        try Self.change(
            "insert or replace into access"
                + " (service, client, client_type, auth_value, auth_reason, auth_version, flags)"
                + " values ('\(rawValue)', '\(try HakoApp.identifier())', 0,"
                + " \(allowed ? 2 : 0), 4, 1, 0)")
    }

    private static func change(_ statement: String) throws {
        try HakoApp.requireCI()
        try run("/usr/bin/sudo", ["/usr/bin/sqlite3", "-cmd", ".timeout 5000", record, statement])
    }

    /// Takes it from a Hako that runs, which macOS tells at once. What is changed in its
    /// record counts only for what asks anew.
    public func takeBack() throws {
        try HakoApp.requireCI()
        let service = rawValue.replacing("kTCCService", with: "")
        try run("/usr/bin/tccutil", ["reset", service, try HakoApp.identifier()])
    }

    /// macOS asks the user the first time an app takes a picture of the screen, and again
    /// now and then, whether it may go on, over whatever they do. It keeps when the app
    /// last did, under the place of the app.
    private static func askNoMore() throws {
        let kept = FileManager.default.homeDirectoryForCurrentUser.appending(
            path: "Library/Group Containers/group.com.apple.replayd/ScreenCaptureApprovals.plist")
        guard let app = realpath(try HakoApp.path(), nil) else {
            throw CheckFailure("the app is not there")
        }
        defer { free(app) }
        let place = URL(fileURLWithPath: String(cString: app), isDirectory: true)
        let now = Date().formatted(.iso8601)
        try run(
            "/usr/bin/defaults",
            [
                "write", kept.path, place.absoluteString, "-dict",
                "kScreenCaptureApprovalLastAlerted", "-date", now,
                "kScreenCaptureApprovalLastUsed", "-date", now,
            ])
        // What keeps it reads the file only as it starts, and would write over it as it is
        // asked to end.
        _ = try? run("/usr/bin/killall", ["-9", "replayd"])
    }
}

/// The window with the permissions of macOS that something needs.
public enum PermissionsWindow: OrdinaryWindow {
    public static let title = "macOS の許可を設定"
    public static let label = "permissions"

    public static func isWhole(_ hako: Hako) -> Bool {
        !switches(of: hako).isEmpty
    }

    /// Whether each switch is on, from the top.
    public static func switches(of hako: Hako) -> [Bool] {
        guard let window = window(of: hako) else { return [] }
        return all("AXCheckBox", in: window).map {
            (Accessibility.attribute($0, "AXValue") as? NSNumber)?.boolValue ?? false
        }
    }
}
