import AppKit
import ApplicationServices
import Foundation
import HakoDriver
import Testing

/// PROBE, not for merge: whether what a window shows is gone for a moment after all of it
/// was there, with macOS opening windows with motion.
extension Checks {
    @Suite struct Probe {
        static let look = MacLook(.dark, .white, reduceMotion: false)

        /// Which access Hako asks macOS for when it puts an app on the clipboard again:
        /// `probe/ext.d` traces it, and what the test process does last is known to ask.
        @Test("an app copied again")
        func appCopied() async throws {
            let apps = FileManager.default.homeDirectoryForCurrentUser
                .appending(path: "Applications")
            try FileManager.default.createDirectory(at: apps, withIntermediateDirectories: true)
            let app = apps.appending(path: "ProbeCopied.app")
            try? FileManager.default.removeItem(at: app)
            try run("/bin/cp", ["-R", "/System/Applications/Chess.app", app.path])
            defer { try? FileManager.default.removeItem(at: app) }
            let to = FileManager.default.temporaryDirectory
                .appending(path: "probe-\(UUID().uuidString)")
            try FileManager.default.createDirectory(at: to, withIntermediateDirectories: true)
            try await withHistory { hako in
                mark("the test process copies the app")
                try await copy { [app as NSURL] }
                mark("something else is copied")
                try await copy("text-copied")
                try run("/usr/bin/open", [to.path])
                try await wait(for: "the Finder shows the folder") { Desktop.finderWindows() > 0 }
                try Desktop.activateFinder()
                try await wait(for: "the Finder is in front") { Desktop.isInFront("Finder") }
                try await openHistory(hako, count: 2)
                try await Keyboard.press(.down)
                try await pause(.seconds(1))
                mark("Command+Enter copies the app again")
                try await Keyboard.chord(.enter, .maskCommand)
                try await pause(.seconds(3))
                try await openHistory(hako, count: 2)
                mark("Enter pastes the app in the Finder")
                try await Keyboard.press(.enter)
                try await pause(.seconds(8))
                let there = try FileManager.default.contentsOfDirectory(atPath: to.path)
                mark("the folder has \(there)")
                mark("the test process opens the app by its URL")
                NSWorkspace.shared.open(app)
                try await pause(.seconds(4))
                _ = try? run("/usr/bin/pkill", ["-x", "Chess"])
            }
        }

        @Test("the welcome as it is", arguments: 1...24)
        func first(_ round: Int) async throws {
            try await welcome(round, way: 0, busy: round % 2 == 0)
        }

        @Test("the welcome let go when it is seen", arguments: 1...24)
        func seen(_ round: Int) async throws {
            try await welcome(round, way: 1, busy: round % 2 == 0)
        }

        @Test("the welcome looked at", arguments: 1...24)
        func looked(_ round: Int) async throws {
            try await welcome(round, way: 2, busy: round % 2 == 0)
        }

        /// Short of memory, with the window shown 3 s after its page has drawn: let go when
        /// it shows as today (4), and when it is seen (5).
        @Test("the welcome short of memory", arguments: 1...40)
        func short(_ round: Int) async throws {
            if round == 1 { try await squeeze() }
            try await welcome(round, way: 4 + round % 2, busy: false)
        }

        /// Short of memory, with nothing put off: as it is (0), and let go when seen (1).
        @Test("the welcome short of memory at once", arguments: 1...60)
        func shortAtOnce(_ round: Int) async throws {
            if round == 1 { try await squeeze() }
            try await welcome(round, way: round % 2, busy: false)
        }

        func welcome(_ round: Int, way: Int, busy: Bool) async throws {
            let name = "welcome \(round) way\(way) \(busy ? "busy" : "idle")"
            var hogs: [Process] = []
            defer { for hog in hogs { hog.terminate() } }
            var from = 0.0
            do {
                let looks = try await ShowLook.film { film in
                    var frame = CGRect.zero
                    try await withHako(
                        japanese + ["-HakoProbe", "\(way)"], first: true, look: Self.look,
                        start: .opened,
                        before: {
                            if busy { hogs = try fill() }
                            from = Frame.now()
                        }
                    ) { hako in
                        try await WelcomeWindow.waitInFront(hako, "the window shows")
                        try await pause(.seconds(way >= 2 ? 6 : 2), while: "the window settles")
                        frame = try WelcomeWindow.frame(of: hako)
                        try await film.end(showing: frame)
                    }
                    return frame
                }.filter { $0.time >= from }
                tell(looks, name)
            } catch {
                notMeasured(name, error)
            }
        }

        /// How an app gets on the clipboard, which of the ways ask macOS for access to write
        /// to it, and whether an app in the sandbox and the Finder get it then.
        @Test("the ways to copy")
        func ways() async throws {
            let apps = FileManager.default.homeDirectoryForCurrentUser
                .appending(path: "Applications")
            try FileManager.default.createDirectory(at: apps, withIntermediateDirectories: true)
            let app = apps.appending(path: "ProbeCopied.app")
            try? FileManager.default.removeItem(at: app)
            try run("/bin/cp", ["-R", "/System/Applications/Chess.app", app.path])
            let text = apps.appending(path: "ProbeCopied.txt")
            try Data("probe".utf8).write(to: text)
            defer {
                try? FileManager.default.removeItem(at: app)
                try? FileManager.default.removeItem(at: text)
            }
            let reader = try sandboxedReader()
            let board = NSPasteboard.general
            let lazily = Lazily()
            let putters: [(String, (URL) -> Bool)] = [
                ("a url", { board.writeObjects([$0 as NSURL]) }),
                ("carbon", { carbon([("public.file-url", Data($0.absoluteString.utf8))]) }),
                (
                    "lazy",
                    {
                        lazily.place = $0
                        let item = NSPasteboardItem()
                        return item.setDataProvider(lazily, forTypes: [.fileURL])
                            && board.writeObjects([item])
                    }
                ),
                (
                    "public url",
                    {
                        let item = NSPasteboardItem()
                        return item.setString($0.absoluteString, forType: .URL)
                            && board.writeObjects([item])
                    }
                ),
                (
                    "private name",
                    {
                        let item = NSPasteboardItem()
                        return item.setString(
                            $0.absoluteString, forType: NSPasteboard.PasteboardType("me.koki.place")
                        )
                            && board.writeObjects([item])
                    }
                ),
                (
                    "text",
                    {
                        let item = NSPasteboardItem()
                        return item.setString($0.absoluteString, forType: .string)
                            && board.writeObjects([item])
                    }
                ),
            ]
            for (name, put) in putters {
                for file in [app, text] {
                    let what = file.pathExtension
                    try await pause(.milliseconds(700))
                    mark("way [\(name)] \(what) put")
                    board.clearContents()
                    let done = put(file)
                    try await pause(.milliseconds(700))
                    let types = board.pasteboardItems?.first?.types.map(\.rawValue) ?? []
                    mark("way [\(name)] \(what) done \(done) types \(types)")
                    try await pause(.milliseconds(700))
                    mark("way [\(name)] \(what) the reader in the sandbox")
                    say("READ [\(name)] \(what) \(output(reader, []))")
                    let to = FileManager.default.temporaryDirectory
                        .appending(path: "probe-\(UUID().uuidString)")
                    try FileManager.default.createDirectory(
                        at: to, withIntermediateDirectories: true)
                    try run("/usr/bin/open", [to.path])
                    try await wait(for: "the Finder shows the folder") {
                        Desktop.finderWindows() > 0
                    }
                    try Desktop.activateFinder()
                    try await wait(for: "the Finder is in front") { Desktop.isInFront("Finder") }
                    mark("way [\(name)] \(what) the Finder")
                    try await Keyboard.chord(.v, .maskCommand)
                    try await pause(.seconds(3))
                    let there = try FileManager.default.contentsOfDirectory(atPath: to.path)
                    say("FINDER [\(name)] \(what) \(there)")
                    try Desktop.closeFinderWindows()
                }
            }
        }

        @Test("the settings", arguments: 1...8)
        func settings(_ round: Int) async throws {
            let busy = round % 2 == 0
            var hogs: [Process] = []
            defer { for hog in hogs { hog.terminate() } }
            try await withHako(["--login"] + japanese, look: Self.look) { hako in
                try await Record.waitStarted(hako)
                if busy { hogs = try fill() }
                for turn in 1...10 {
                    let name = "settings \(round).\(turn) \(busy ? "busy" : "idle")"
                    do {
                        let looks = try await ShowLook.film { _ in
                            try await MenuBar.choose("設定…", in: hako)
                            try await SettingsWindow.waitInFront(hako, "the settings open")
                            try await pause(.milliseconds(1200), while: "the settings settle")
                            return try SettingsWindow.frame(of: hako)
                        }
                        tell(looks, name)
                    } catch {
                        notMeasured(name, error)
                    }
                    if !SettingsWindow.windows(of: hako).isEmpty {
                        try SettingsWindow.close(hako)
                        try await SettingsWindow.waitClosed(hako, "the settings close")
                    }
                }
            }
        }
    }
}

/// Takes most of the memory for good, with what cannot be made smaller.
private func squeeze() async throws {
    let hog = Process()
    hog.executableURL = URL(fileURLWithPath: "/usr/bin/env")
    hog.arguments = [
        "python3", "-c",
        "import os,time\nb=[os.urandom(1<<20) for _ in range(5200)]\nwhile True:\n  [x[0] for x in b]; time.sleep(1)",
    ]
    hog.standardOutput = FileHandle.nullDevice
    hog.standardError = FileHandle.nullDevice
    try hog.run()
    try await pause(.seconds(45), while: "the memory fills")
}

/// Takes all processors, twice over.
private func fill() throws -> [Process] {
    try (0..<(2 * ProcessInfo.processInfo.activeProcessorCount)).map { _ in
        let hog = Process()
        hog.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
        hog.standardOutput = FileHandle.nullDevice
        try hog.run()
        return hog
    }
}

private final class Lazily: NSObject, NSPasteboardItemDataProvider, @unchecked Sendable {
    var place: URL?
    func pasteboard(
        _ pasteboard: NSPasteboard?, item: NSPasteboardItem,
        provideDataForType type: NSPasteboard.PasteboardType
    ) {
        say("LAZY asked for \(type.rawValue)")
        if let place { item.setString(place.absoluteString, forType: type) }
    }
}

private func carbon(_ forms: [(String, Data)]) -> Bool {
    var made: Pasteboard?
    guard PasteboardCreate("com.apple.pasteboard.clipboard" as CFString, &made) == noErr,
        let board = made, PasteboardClear(board) == noErr
    else { return false }
    _ = PasteboardSynchronize(board)
    return forms.allSatisfy { form, data in
        PasteboardPutItemFlavor(
            board, UnsafeMutableRawPointer(bitPattern: 1)!, form as CFString, data as CFData,
            PasteboardFlavorFlags(rawValue: 0)) == noErr
    }
}

/// A small app in the sandbox that says what it gets of the clipboard.
private func sandboxedReader() throws -> String {
    let at = FileManager.default.temporaryDirectory.appending(path: "ProbeReader.app")
    try? FileManager.default.removeItem(at: at)
    let inside = at.appending(path: "Contents/MacOS")
    try FileManager.default.createDirectory(at: inside, withIntermediateDirectories: true)
    let source = at.deletingLastPathComponent().appending(path: "probe-reader.swift")
    try Data(
        """
        import AppKit
        let urls = NSPasteboard.general.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
        for url in urls {
            var isFolder: ObjCBool = false
            let there = FileManager.default.fileExists(atPath: url.path, isDirectory: &isFolder)
            let inner = isFolder.boolValue ? url.appending(path: "Contents/Info.plist") : url
            let read = (try? Data(contentsOf: inner))?.count ?? -1
            let other = (try? Data(contentsOf: URL(fileURLWithPath: "/Users/runner/.bash_profile")))?.count ?? -1
            print("home", NSHomeDirectory().suffix(40), url.lastPathComponent, "there", there, "read", read, "another file", other)
        }
        if urls.isEmpty { print("nothing", NSPasteboard.general.types ?? []) }
        """.utf8
    ).write(to: source)
    try Data(
        """
        <?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
        <key>CFBundleIdentifier</key><string>me.koki.probe-reader</string>
        <key>CFBundleExecutable</key><string>reader</string>
        <key>CFBundlePackageType</key><string>APPL</string></dict></plist>
        """.utf8
    ).write(to: at.appending(path: "Contents/Info.plist"))
    let rights = at.deletingLastPathComponent().appending(path: "probe-reader.entitlements")
    try Data(
        """
        <?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
        <key>com.apple.security.app-sandbox</key><true/></dict></plist>
        """.utf8
    ).write(to: rights)
    let made = inside.appending(path: "reader").path
    try run("/usr/bin/xcrun", ["swiftc", source.path, "-o", made])
    try run("/usr/bin/codesign", ["-s", "-", "--entitlements", rights.path, at.path])
    return made
}

private func output(_ tool: String, _ arguments: [String]) -> String {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: tool)
    process.arguments = arguments
    let pipe = Pipe()
    process.standardOutput = pipe
    process.standardError = pipe
    guard (try? process.run()) != nil else { return "did not run" }
    let data = pipe.fileHandleForReading.readDataToEndOfFile()
    process.waitUntilExit()
    return String(decoding: data, as: UTF8.self).replacing("\n", with: " / ")
        + " exit \(process.terminationStatus)"
}

private func tell(_ unsorted: [ShowLook], _ name: String) {
    let looks = unsorted.sorted { $0.time < $1.time }
    guard let settled = looks.last, settled.edges > 0 else {
        say("PROBE \(name) NOT MEASURED no frame")
        return
    }
    let shown = looks.filter(\.shown)
    let whole = shown.firstIndex { Double($0.edges) >= 0.8 * Double(settled.edges) }
    let gone = whole.map { at in
        shown[at...].filter { Double($0.edges) < 0.5 * Double(settled.edges) }
    }
    let start = shown.first?.time ?? 0
    let list = shown.prefix(40).map {
        String(format: "%.3f:%d/%d", $0.time - start, $0.edges, $0.grey)
    }.joined(separator: " ")
    let verdict = (gone ?? []).isEmpty ? "ok" : "GONE \(gone!.count)"
    let firstWhole = whole.map { $0 == 0 ? "first" : "at \($0)" } ?? "never"
    say("PROBE \(name) \(verdict) whole \(firstWhole) of \(shown.count) edges \(settled.edges)")
    let unix = Date().timeIntervalSince1970 - Frame.now()
    say(String(format: "PROBE \(name) from %.3f", start + unix))
    say("PROBE \(name) \(list)")
    let text = (try? Record.text()) ?? ""
    let waited = text.split(separator: "\n").last { $0.contains("after the window was asked for") }
    if let waited { say("PROBE \(name) \(waited.suffix(90))") }
}

private func notMeasured(_ name: String, _ error: any Error) {
    let what = String("\(error)".prefix(300))
    say("PROBE \(name) NOT MEASURED \(what)")
}

private func mark(_ what: String) {
    say("MARK \(String(format: "%.3f", Date().timeIntervalSince1970)) \(what)")
}
