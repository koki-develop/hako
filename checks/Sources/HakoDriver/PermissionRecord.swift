import Foundation

/// A record of macOS with what each app may do. There is one for the whole Mac and one for
/// each user, and a tccd of its own reads each. Nobody but a Mac of CI lets them be
/// changed, and it is thrown away.
struct PermissionRecord: Sendable {
    /// Has the permissions of the whole Mac, as to control other apps and see the screen.
    static let ofMac = PermissionRecord(
        name: "the whole Mac", folder: URL(filePath: "/Library"), reader: 0
    ) {
        let script = "ObjC.import('ApplicationServices'); $.AXIsProcessTrusted()"
        return try run("/usr/bin/osascript", ["-l", "JavaScript", "-e", script]) == "true"
    }

    /// Has what the user lets an app ask of another one, as Hako does of the Finder.
    static let ofUser = PermissionRecord(
        name: "the user", folder: .homeDirectory.appending(path: "Library"), reader: getuid()
    ) {
        let script = """
            try
                tell application "System Events" to count processes
                return true
            on error number -1743
                return false
            end try
            """
        return try osascript(script) == "true"
    }

    private let name: String
    private let path: String
    /// The user its tccd runs as.
    private let reader: uid_t
    /// Whether macOS counts a permission in it that the checks themselves have, asked by a
    /// process of its own, as one keeps the answer.
    private let isCounted: @Sendable () throws -> Bool

    private init(
        name: String, folder: URL, reader: uid_t, isCounted: @escaping @Sendable () throws -> Bool
    ) {
        self.name = name
        self.path = folder.appending(path: "Application Support/com.apple.TCC/TCC.db").path
        self.reader = reader
        self.isCounted = isCounted
    }

    func change(_ statement: String) throws {
        try HakoApp.requireCI()
        try read(statement)
        try Self.tellOfChange()
        if try !isCounted() {
            try startReaderAnew()
            try Self.tellOfChange()
        }
    }

    @discardableResult
    func read(_ statement: String) throws -> String {
        try run("/usr/bin/sudo", ["/usr/bin/sqlite3", "-cmd", ".timeout 5000", path, statement])
    }

    /// macOS says so with each change of its own. What keeps an answer, as the window
    /// server does, asks again only then.
    private static func tellOfChange() throws {
        try run("/usr/bin/notifyutil", ["-p", "com.apple.tcc.access.changed"])
    }

    /// Has macOS count the permissions again. The tccd that reads the record opens it now
    /// and then. When a change is being written just then, it finds the record locked, does
    /// not open it again, and says no to every app until it is started anew.
    private func startReaderAnew() throws {
        let limit = 10.0
        let start = Date.now
        // It fails when none runs, and macOS starts one when it is asked.
        _ = try? run("/usr/bin/sudo", ["/usr/bin/pkill", "-9", "-u", "\(reader)", "-x", "tccd"])
        while try !isCounted() {
            guard Date.now.timeIntervalSince(start) < limit else {
                let failure =
                    "macOS counts no permission of \(name), not even \(limit) seconds after its tccd was started anew"
                // What tidies up after a check lets it pass, and the next checks fail of it.
                say(failure)
                throw CheckFailure(failure)
            }
            Thread.sleep(forTimeInterval: 0.1)
        }
        sayAllowed(
            "macOS counted no permission of \(name) after one was changed, until its tccd was started anew"
        )
    }
}
