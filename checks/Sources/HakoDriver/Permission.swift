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

    /// `asked` is whether macOS already asked about pictures of the screen, which it does
    /// with the first one otherwise.
    public func give(asked: Bool = true) throws {
        if self == .seeScreen { try Self.keep(asked: asked) }
        try write(allowed: true)
    }

    /// Whether macOS asks about the pictures now, with a button to allow them.
    public static func isAskingAboutPictures() -> Bool {
        (try? Desktop.alerts())?.contains("private window picker") ?? false
    }

    public static func waitAskingAboutPictures(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: (try? Desktop.alerts()) ?? "?") {
            isAskingAboutPictures()
        }
    }

    public static func allowPictures() throws {
        try Desktop.press("Allow")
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
        try read(statement)
        try tellOfChange()
        if try !isCounted() {
            try startReaderAnew()
            try tellOfChange()
        }
    }

    /// macOS says so with each change of its own. What keeps an answer, as the window
    /// server does, asks again only then.
    private static func tellOfChange() throws {
        try run("/usr/bin/notifyutil", ["-p", "com.apple.tcc.access.changed"])
    }

    /// Whether macOS counts the permission to control other apps that the checks
    /// themselves have, asked by a process of its own, as one keeps the answer.
    private static func isCounted() throws -> Bool {
        let script = "ObjC.import('ApplicationServices'); $.AXIsProcessTrusted()"
        return try run("/usr/bin/osascript", ["-l", "JavaScript", "-e", script]) == "true"
    }

    /// Has macOS count the permissions again. What reads the record for it opens the
    /// record now and then. When a change is being written just then, it finds the record
    /// locked, does not open it again, and says no to every app until it is started anew.
    private static func startReaderAnew() throws {
        let limit = 10.0
        let start = Date.now
        // It fails when none runs, and macOS starts one when it is asked.
        _ = try? run("/usr/bin/sudo", ["/usr/bin/pkill", "-9", "-u", "0", "-x", "tccd"])
        while try !isCounted() {
            guard Date.now.timeIntervalSince(start) < limit else {
                let failure =
                    "macOS counts no permission, not even \(limit) seconds after tccd was started anew"
                // What tidies up after a check lets it pass, and the next checks fail of it.
                say(failure)
                throw CheckFailure(failure)
            }
            Thread.sleep(forTimeInterval: 0.1)
        }
        sayAllowed("macOS counted no permission after one was changed, until tccd was started anew")
    }

    @discardableResult
    static func read(_ statement: String) throws -> String {
        try run("/usr/bin/sudo", ["/usr/bin/sqlite3", "-cmd", ".timeout 5000", record, statement])
    }

    /// macOS asks the user the first time an app takes a picture of the screen, and again
    /// now and then, whether it may go on, over whatever they do. It keeps when the app
    /// last did, under the place of the app.
    private static func keep(asked: Bool) throws {
        let kept = FileManager.default.homeDirectoryForCurrentUser.appending(
            path: "Library/Group Containers/group.com.apple.replayd/ScreenCaptureApprovals.plist")
        guard let app = realpath(try HakoApp.path(), nil) else {
            throw CheckFailure("the app is not there")
        }
        defer { free(app) }
        let place = URL(fileURLWithPath: String(cString: app), isDirectory: true)
        if asked {
            let now = Date().formatted(.iso8601)
            try run(
                "/usr/bin/defaults",
                [
                    "write", kept.path, place.absoluteString, "-dict",
                    "kScreenCaptureApprovalLastAlerted", "-date", now,
                    "kScreenCaptureApprovalLastUsed", "-date", now,
                ])
        } else {
            // It fails when there is nothing to take away.
            _ = try? run("/usr/bin/defaults", ["delete", kept.path, place.absoluteString])
        }
        // What keeps it reads the file only as it starts, and would write over it as it is
        // asked to end.
        _ = try? run("/usr/bin/killall", ["-9", "replayd"])
    }
}

/// The window with the permissions of macOS that something needs.
public enum PermissionsWindow: OrdinaryWindow {
    public static let title = "macOS の権限を設定"
    public static let label = "permissions"

    public static func isWhole(_ hako: Hako) -> Bool {
        !switches(of: hako).isEmpty
    }

    /// Gives the permission to control other apps while its switch shows alone, and
    /// waits until the switch turns on.
    public static func giveControl(_ hako: Hako) async throws {
        let start = Date.now
        try Permission.control.give()
        try await wait(
            for: "the switch turns on", in: hako,
            seen: "switches: \(switches(of: hako))\n\(Permission.control.story(since: start))"
        ) { switches(of: hako) == [true] }
    }

    /// Whether each switch is on, from the top.
    public static func switches(of hako: Hako) -> [Bool] {
        found(in: hako).map {
            (Accessibility.attribute($0, "AXValue") as? NSNumber)?.boolValue ?? false
        }
    }

    /// Clicks the first switch.
    public static func pressSwitch(in hako: Hako) async throws {
        guard let first = found(in: hako).first else {
            throw CheckFailure("\(title) has no switch")
        }
        try await click(Accessibility.frame(first))
    }

    private static func found(in hako: Hako) -> [AXUIElement] {
        window(of: hako).map { all("AXCheckBox", in: $0) } ?? []
    }
}

/// The small window beside System Settings with the steps to a permission, which is
/// in front of the windows of every app.
public enum StepsWindow {
    public static func isShown(_ hako: Hako) -> Bool {
        ScreenWindow.onScreen().contains {
            $0.pid == hako.pid && $0.layer > 0 && $0.title == "Hako の権限"
        }
    }
}
