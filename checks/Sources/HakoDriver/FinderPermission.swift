import Foundation

/// The permission to have the Finder do things, as macOS keeps it for Hako. It is
/// changed in the record of macOS itself, as nobody is there to press a button, and
/// which is thrown away with the Mac of CI.
public enum FinderPermission {
    private static let service = "kTCCServiceAppleEvents"

    public static func give() throws {
        try write(allowed: true)
    }

    /// Says no, as the user does to the question of macOS.
    public static func deny() throws {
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
                + " (service, client, client_type, auth_value, auth_reason, auth_version,"
                + " indirect_object_identifier_type, indirect_object_identifier, flags)"
                + " values ('\(service)', '\(try HakoApp.identifier())', 0,"
                + " \(allowed ? 2 : 0), 4, 1,"
                + " 0, 'com.apple.finder', 0)")
    }

    private static func change(_ statement: String) throws {
        try HakoApp.requireCI()
        // macOS 27 keeps it in a folder of its own.
        let script = """
            for d in "$HOME/Library/Application Support/com.apple.TCC/TCC.db" $(sudo find /private/var/containers/Data/ProtectedSystem -maxdepth 7 -name TCC.db 2>/dev/null | tr ' ' '?'); do
              [ -e "$d" ] || d=$(sudo sh -c "ls $d" 2>/dev/null) || continue
              sudo sqlite3 -cmd ".timeout 5000" "$d" "$1" || true
            done
            sudo killall tccd || true
            """
        try run("/bin/bash", ["-c", script, "x", statement])
    }
}
