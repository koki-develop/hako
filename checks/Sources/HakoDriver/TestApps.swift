import CoreServices
import Foundation

/// Apps in ~/Applications whose only job is to leave a file behind when opened,
/// so that the checks know which one Hako opened.
public final class TestApps {
    /// Where the apps leave their files.
    private let markers: URL
    private var bundles: [URL] = []
    /// The apps that run until they are stopped.
    private var staying: [String] = []
    /// The app that each helper is inside.
    private var helped: [String: String] = [:]
    /// Where in the home folder the apps are that are not in ~/Applications.
    private var elsewhere: [String: String] = [:]

    public init() throws {
        markers = FileManager.default.temporaryDirectory
            .appending(path: "hako-opened-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: markers, withIntermediateDirectories: true)
    }

    /// Where the app with the name goes: into the one it helps, if it is a helper.
    private func place(of name: String) -> URL {
        if let helped = helped[name] {
            return place(of: helped).appending(path: "Contents/Library/LoginItems/\(name).app")
        }
        return FileManager.default.homeDirectoryForCurrentUser
            .appending(path: elsewhere[name] ?? "Applications/\(name).app")
    }

    /// The thirty apps of a list longer than the launcher shows at once. They
    /// have the same score for "hakocheck", so the shorter-then-alphabetical
    /// order lists them from 01 to 30. The first has an icon of the test colour
    /// and the others have none.
    public static func thirty() throws -> TestApps {
        let apps = try TestApps()
        for number in 1...30 {
            try apps.make(String(format: "HakoCheck%02d", number), icon: number == 1)
        }
        return apps
    }

    /// Makes an app. With `icon`, its icon is a square of the test colour, and
    /// without it the app has no icon of its own. One that `stays` runs until it is
    /// stopped.
    public func make(
        _ name: String, icon: Bool = false, identifier: String? = nil, stays: Bool = false
    ) throws {
        let bundle = place(of: name)
        bundles.append(bundle)
        let contents = bundle.appending(path: "Contents")
        try FileManager.default.createDirectory(
            at: contents.appending(path: "MacOS"), withIntermediateDirectories: true)
        var iconKey = ""
        if icon {
            let iconset = markers.appending(path: "\(name).iconset")
            let resources = contents.appending(path: "Resources")
            try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
            try FileManager.default.createDirectory(
                at: resources, withIntermediateDirectories: true)
            for points in [16, 32, 128, 256, 512] {
                try Screen.paintMagenta(
                    side: points, to: iconset.appending(path: "icon_\(points)x\(points).png"))
                try Screen.paintMagenta(
                    side: points * 2, to: iconset.appending(path: "icon_\(points)x\(points)@2x.png")
                )
            }
            try run(
                "/usr/bin/iconutil",
                ["-c", "icns", iconset.path, "-o", resources.appending(path: "icon.icns").path])
            iconKey = "\t<key>CFBundleIconFile</key>\n\t<string>icon</string>\n"
        }
        let plist = """
            <?xml version="1.0" encoding="UTF-8"?>
            <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" \
            "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
            <plist version="1.0">
            <dict>
            \t<key>CFBundleExecutable</key>
            \t<string>run</string>
            \t<key>CFBundleIdentifier</key>
            \t<string>\(identifier ?? "com.example.\(name)")</string>
            \t<key>CFBundleName</key>
            \t<string>\(name)</string>
            \t<key>CFBundlePackageType</key>
            \t<string>APPL</string>
            \(iconKey)</dict>
            </plist>

            """
        try plist.write(
            to: contents.appending(path: "Info.plist"), atomically: true, encoding: .utf8)
        let executable = contents.appending(path: "MacOS/run")
        let marker = markers.appending(path: "opened-\(name)")
        if stays { staying.append(name) }
        try "#!/bin/sh\necho $$ >\"\(marker.path)\"\n\(stays ? "exec sleep 600\n" : "")".write(
            to: executable, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes(
            [.posixPermissions: 0o755], ofItemAtPath: executable.path)
    }

    /// Makes an app that runs until it is asked to quit, as the apps of people do. One that
    /// `asks` has a question first, as an app with something unsaved has, and Enter
    /// answers it. A helper goes inside an app that was made before, and one with a `place`
    /// there in the home folder.
    public func makeOneThatQuits(
        _ name: String, identifier: String, asks: Bool = false, helping app: String? = nil,
        at place: String? = nil
    ) throws {
        helped[name] = app
        elsewhere[name] = place
        let bundle = self.place(of: name)
        bundles.append(bundle)
        staying.append(name)
        try FileManager.default.createDirectory(
            at: bundle.deletingLastPathComponent(), withIntermediateDirectories: true)
        let marker = markers.appending(path: "opened-\(name)")
        try run(
            "/usr/bin/osacompile",
            [
                "-s", "-o", bundle.path, "-e",
                "do shell script \"echo $PPID >'\(marker.path)'\"",
            ]
                + (asks
                    ? [
                        "-e", "on quit",
                        "-e", "display dialog \"Save?\" buttons {\"Quit\"} default button 1",
                        "-e", "continue quit",
                        "-e", "end quit",
                    ] : []))
        let plist = bundle.appending(path: "Contents/Info.plist").path
        for (key, value) in ["CFBundleIdentifier": identifier, "CFBundleName": name] {
            try run("/usr/bin/plutil", ["-replace", key, "-string", value, plist])
        }
        for signed in [bundle] + (app.map { [self.place(of: $0)] } ?? []) {
            try run("/usr/bin/codesign", ["--force", "--sign", "-", signed.path])
        }
    }

    /// Has macOS know the app now, as it does soon after a person installed one: it
    /// takes its time to see a new one here by itself.
    public func register(_ name: String) throws {
        let status = LSRegisterURL(place(of: name) as CFURL, true)
        try check(status == noErr, "macOS knows \(name) (\(status))")
    }

    /// Puts a copy of the Hako under check among the apps, as if it were
    /// installed there. macOS finds it by its identifier from then on, which it does
    /// not with the one in the disk image.
    public func installHako() throws {
        let bundle = place(of: "Hako")
        try FileManager.default.createDirectory(
            at: bundle.deletingLastPathComponent(), withIntermediateDirectories: true)
        bundles.append(bundle)
        try FileManager.default.copyItem(at: try HakoApp.bundle().bundleURL, to: bundle)
        try register("Hako")
    }

    /// Opens an app without Hako, behind the app in front or as that, and waits until it
    /// runs.
    /// Always as a new one: macOS may take an app that runs with the same identifier
    /// for it otherwise.
    public func start(_ name: String, inFront: Bool = false) async throws {
        try run("/usr/bin/open", (inFront ? ["-n"] : ["-n", "-g"]) + [place(of: name).path])
        try await wait(for: "\(name) runs") { isRunning(name) }
    }

    /// Whether the app that was opened last under the name still runs.
    public func isRunning(_ name: String) -> Bool {
        process(of: name).map(Desktop.isAlive) ?? false
    }

    private func process(of name: String) -> pid_t? {
        let marker = markers.appending(path: "opened-\(name)")
        let text = try? String(contentsOf: marker, encoding: .utf8)
        return text.flatMap { pid_t($0.trimmingCharacters(in: .whitespacesAndNewlines)) }
    }

    /// Whether the app is where it was made.
    public func isThere(_ name: String) -> Bool {
        FileManager.default.fileExists(atPath: place(of: name).path)
    }

    /// Removes one app, as if it were deleted while Hako listed it.
    public func remove(_ name: String) throws {
        try FileManager.default.removeItem(at: place(of: name))
    }

    /// The names of the apps that were opened, in order, as "HakoCheck02 HakoCheck30".
    public func opened() -> String {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: markers.path)) ?? []
        return names.filter { $0.hasPrefix("opened-") }.map { String($0.dropFirst(7)) }.sorted()
            .joined(separator: " ")
    }

    /// Waits until the apps that were opened are these.
    public func waitOpened(_ expected: String, _ what: String) async throws {
        try await wait(for: what, seen: "opened: \(self.opened())") { opened() == expected }
    }

    public func removeAll() {
        for name in staying where isRunning(name) {
            if let process = process(of: name) { kill(process, SIGKILL) }
        }
        for bundle in bundles {
            try? FileManager.default.removeItem(at: bundle)
        }
        try? FileManager.default.removeItem(at: markers)
    }
}
