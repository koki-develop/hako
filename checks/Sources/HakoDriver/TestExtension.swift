import Foundation

/// An extension in the folder Hako reads them from. What it lists says what was typed.
public final class TestExtension {
    public static let name = "npm"
    public static let title = "npm パッケージを検索"
    /// What the script says when it fails, which it does for "fails".
    public static let failure = "つながりません"

    private let folder = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: ".hako/extensions/\(name)")
    /// Where the script of the action with nothing to show leaves what it was started with.
    private let marker = FileManager.default.temporaryDirectory
        .appending(path: "hako-extension-\(UUID().uuidString)")
    /// What the script of its list makes when it is run.
    private let traceOfRun = FileManager.default.temporaryDirectory
        .appending(path: "hako-extension-run-\(UUID().uuidString)")
    private let file = FileManager.default.temporaryDirectory
        .appending(path: "\(name).hakoext")

    public init() throws {
        try HakoApp.requireCI()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try write(
            "extension.json",
            """
            { "name": "\(Self.name)", "title": "\(Self.title)", "icon": "icon.svg", "run": "search.sh" }
            """)
        // A square of the test colour.
        try write(
            "icon.svg",
            """
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 56 56" fill="none" stroke="#fff" stroke-width="2.8" stroke-linejoin="round" stroke-linecap="round"><rect x="3" y="3" width="50" height="50" rx="13" fill="#6e6e73" stroke="none"/><path d="M28 13.5l13 7v15l-13 7-13-7v-15zM15.4 20.8L28 27.6l12.6-6.8M28 27.6v14.6M21.5 17l12.8 7"/></svg>
            """)
        // Nothing answers at the address, so no page is asked for outside this Mac.
        try write(
            "search.sh",
            """
            #!/bin/sh
            : > '\(traceOfRun.path)'
            [ -n "$1" ] || exit 0
            if [ "$1" = fails ]; then echo '\(Self.failure)' >&2; exit 1; fi
            cat <<JSON
            { "type": "list", "rows": [
              { "title": "$1 one", "subtitle": "first", "detail": "1", "actions": [
                { "name": "開く", "open": "http://127.0.0.1:9/$1" },
                { "name": "コピー", "copy": "$1 copied" },
                { "name": "書く", "run": ["./write.sh", "$1"] },
                { "name": "あとで書く", "run": ["./write.sh", "$1", "5"] }
              ] },
              { "title": "$1 two", "actions": [{ "name": "次へ", "run": ["./next.sh", "$1"] }] }
            ] }
            JSON
            """)
        try write(
            "next.sh",
            """
            #!/bin/sh
            printf '{ "type": "list", "rows": [{ "title": "next of %s" }] }' "$1"
            """)
        try write(
            "write.sh",
            """
            #!/bin/sh
            sleep "${2:-0}"
            printf %s "$1" > '\(marker.path)'
            """)
    }

    private func write(_ name: String, _ text: String) throws {
        let file = folder.appending(path: name)
        try Data(text.utf8).write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: file.path)
    }

    /// What its last action was started with, once it ran.
    public func written() -> String? {
        try? String(contentsOf: marker, encoding: .utf8)
    }

    /// Whether the script of its list was run.
    public func hasRun() -> Bool {
        FileManager.default.fileExists(atPath: traceOfRun.path)
    }

    /// Has it in a file alone, as 「圧縮」 in the Finder makes one, and not in the folder.
    public func pack() throws -> URL {
        try run(
            "/usr/bin/ditto",
            ["-c", "-k", "--sequesterRsrc", "--keepParent", folder.path, file.path])
        try FileManager.default.removeItem(at: folder)
        return file
    }

    /// Whether it is where Hako reads it from.
    public func isThere() -> Bool {
        FileManager.default.fileExists(atPath: folder.path)
    }

    public func remove() {
        for file in [folder, marker, traceOfRun, file] {
            try? FileManager.default.removeItem(at: file)
        }
    }
}
