import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Hako reads what is copied in other apps, whichever way they copy. Nothing
    /// in Hako follows the clipboard yet, so the process that reads it is started
    /// here, as Hako would.
    @Suite struct Copying {
        @Test("text with styles copied in TextEdit is read whole, and the same each time")
        func textEdit() async throws {
            try await withTidyDesktop {
                try await TextEdit.openDocument(
                    rtf: #"{\rtf1\ansi Hako is {\b bold}}"#, holding: "Hako is bold")
                let first = try await ReadCopy.after("a copy in TextEdit", copyAll)
                try check(first.text == "Hako is bold", "the text is \(first.text ?? "not there")")
                let rtf = String(decoding: first.forms["public.rtf"] ?? Data(), as: UTF8.self)
                // Not \blue, which the colours have.
                try check(
                    rtf.contains(/\\b(?![a-z])/), "the RTF has nothing bold: \(rtf)")
                try check(first.end == "whole", "it is read whole, not \(first)")
                let second = try await ReadCopy.after("the same copy again", copyAll)
                try check(second.forms == first.forms, "the second copy differs: \(second)")
            }
        }

        /// A web app copies what it needs to paste into itself under a name of its
        /// own, which each browser keeps in one form.
        @Test("what a page copies in the browser is read with what it copies for itself")
        func browser() async throws {
            try await withTidyDesktop {
                try await Browser.open(html: pageThatCopies, ready: "Hako may copy")
                let copy = try await ReadCopy.after("a copy in the browser", copyAll)
                try check(copy.text == "from the page", "the text is \(copy.text ?? "not there")")
                let html = String(decoding: copy.forms["public.html"] ?? Data(), as: UTF8.self)
                // Safari adds the style to each tag.
                try check(
                    html.contains(/<b[ >][^<]*page<\/b>/), "the HTML is not the page's: \(html)")
                let own = copy.forms["com.apple.WebKit.custom-pasteboard-data"] ?? Data()
                try check(
                    own.range(of: Data("blocks of the page".utf8)) != nil,
                    "what the page copies for itself is not there: \(copy)")
                try check(copy.end == "whole", "it is read whole, not \(copy)")
                let second = try await ReadCopy.after("the same copy again", copyAll)
                try check(second.forms == copy.forms, "the second copy differs: \(second)")
            }
        }

        @Test("a picture of the screen that macOS copies is read as an image")
        func screenshot() async throws {
            try await withTidyDesktop {
                let copy = try await ReadCopy.after("a picture of the screen") {
                    try run("/usr/sbin/screencapture", ["-c", "-x"])
                }
                try check(copy.end == "whole", "it is read whole, not \(copy)")
                try check(copy.images.count == 1, "it is one image, not \(copy)")
                // What the clipboard has, and not what macOS makes of it.
                let copied = NSPasteboard.general.pasteboardItems?.first?
                    .data(forType: .init(copy.images[0].form))
                try check(copy.images[0].data == copied, "it is not as it was copied: \(copy)")
                let screen = try #require(CGDisplayCopyDisplayMode(CGMainDisplayID()))
                try check(
                    copy.images[0].width == screen.pixelWidth
                        && copy.images[0].height == screen.pixelHeight,
                    "it is as large as the screen, not \(copy)")
            }
        }

        /// In which form is for the browser to say: Safari gives a TIFF, and a newer
        /// one may give the image as it was.
        @Test("an image copied in the browser is read as an image")
        func imageInBrowser() async throws {
            try await withTidyDesktop {
                try await Browser.open(png: try image())
                let copy = try await ReadCopy.after("a copy of an image in the browser") {
                    try await Keyboard.press(.c, .maskCommand)
                }
                try check(copy.end == "whole", "it is read whole, not \(copy)")
                try check(copy.images.count == 1, "it is one image, not \(copy)")
                try check(
                    copy.images[0].width == 40 && copy.images[0].height == 30,
                    "it is as large as the browser shows it, not \(copy)")
            }
        }

        /// The Finder marks what it copies, and copies the names of the files as
        /// text too, and on some Macs the icon of a file as an image. It says
        /// where a file is by a number, which means nothing once the Mac restarted.
        @Test("files, folders, pictures and apps copied in the Finder are read as where they are")
        func finder() async throws {
            let folder = try makeFolder()
            let (files, folders) = (
                ["one.txt", "見積が.txt", "three.png"], ["a folder", "an app.app"]
            )
            for name in files {
                try image().write(to: folder.appending(path: name))
            }
            for name in folders {
                try FileManager.default.createDirectory(
                    at: folder.appending(path: name), withIntermediateDirectories: false)
            }
            try await withFinder(showing: folder) {
                let copy = try await ReadCopy.after("a copy in the Finder", copyAll)
                try check(copy.end == "whole", "it is read whole, not \(copy)")
                try check(copy.text == nil && copy.images.isEmpty, "it is only files, not \(copy)")
                let read = Set(copy.files.map(place))
                try check(
                    read == Set((files + folders).map { place(folder.appending(path: $0)) }),
                    "the files are where they are, not \(read)")
                let marks = NSPasteboard.general.types?.map(\.rawValue) ?? []
                try check(
                    marks.contains("com.apple.finder.noderef"),
                    "the Finder marks what it copies, not with \(marks)")
            }
        }

        @Test("a thousand files copied in the Finder are read in time")
        func manyFiles() async throws {
            let folder = try makeFolder()
            for number in 1...1000 {
                try Data().write(to: folder.appending(path: "\(number).txt"))
            }
            try await withFinder(showing: folder) {
                let copy = try await ReadCopy.after("a copy of a thousand files") {
                    // The Finder selects only those it has listed so far.
                    let clock = ContinuousClock()
                    let end = clock.now + patience
                    repeat {
                        try check(clock.now < end, "the Finder never copied all of the files")
                        try await copyAll()
                        try await pause(.seconds(1), while: "the Finder copies")
                    } while NSPasteboard.general.pasteboardItems?.count != 1000
                }
                try check(
                    copy.end == "whole" && copy.files.count == 1000,
                    "all of them are read, not \(copy)")
            }
        }

        @Test("text that comes after a while, or takes a while to make, is read whole")
        func lateAndSlow() async throws {
            try await withCopyingApp(.late(seconds: 1.5), "late") { copy in
                try check(copy.text == "late" && copy.end == "whole", "it is late, not \(copy)")
            }
            try await withCopyingApp(.slow(seconds: 1), "slow") { copy in
                try check(copy.text == "slow" && copy.end == "whole", "it is slow, not \(copy)")
                try check(copy.forms["public.html"] == Data("slow".utf8), "it has HTML: \(copy)")
            }
        }

        @Test("an app that hangs while it copies holds up nobody for more than 5 seconds")
        func hanging() async throws {
            try await withCopyingApp(.hanging, "hangs") { copy in
                try check(copy.text == "hangs", "the text is read before the app hangs: \(copy)")
                try check(copy.end == nil, "macOS ends the process, not \(copy)")
                try check(
                    copy.time > .seconds(4) && copy.time < .seconds(7),
                    "the process ends after 5 seconds, not \(copy.time)")
            }
        }

        /// Whether Hako may read what other apps copied without asking is for
        /// macOS to say, and a newer one may say something else.
        @Test("macOS always lets Hako read what other apps copied")
        func allowed() async throws {
            try await withHako(["--login"]) { hako in
                // What follows each check looks for lines that come later in the
                // start than this one.
                try await Record.wait(
                    for: "Hako has started", in: hako, lines: "the launcher's page has drawn")
                try await Record.wait(
                    for: "the record says that reading is always allowed", in: hako,
                    lines: "reading what other apps copied: AlwaysAllowed")
            }
        }
    }
}

private let pageThatCopies = """
    <meta charset="utf-8"><p>Hako</p>
    <script>
    document.addEventListener("copy", (event) => {
        event.preventDefault();
        event.clipboardData.setData("text/plain", "from the page");
        event.clipboardData.setData("text/html", "from the <b>page</b>");
        event.clipboardData.setData("application/x-hako-check", "blocks of the page");
    });
    const waiting = setInterval(() => {
        if (document.hasFocus()) {
            clearInterval(waiting);
            document.title = "Hako may copy";
        }
    }, 100);
    </script>
    """

/// A PNG of 40 by 30 pixels.
private func image() throws -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 40, pixelsHigh: 30, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)
    return try #require(bitmap?.representation(using: .png, properties: [:]))
}

private func makeFolder() throws -> URL {
    let folder = FileManager.default.temporaryDirectory
        .appending(path: "hako-files-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    return folder
}

/// The path of a file, the same however it is written.
private func place(_ file: URL) -> String {
    file.resolvingSymlinksInPath().path.precomposedStringWithCanonicalMapping
}

/// Opens the folder in the Finder, which is in front then.
private func withFinder(showing folder: URL, _ body: () async throws -> Void) async throws {
    try await withTidyDesktop {
        try run("/usr/bin/open", [folder.path])
        try await wait(for: "the Finder shows the folder with the files") {
            Desktop.finderWindows() > 0
        }
        try Desktop.activateFinder()
        try await body()
    }
}

/// Selects and copies all there is in the app in front.
private func copyAll() async throws {
    try await Keyboard.press(.a, .maskCommand)
    try await Keyboard.press(.c, .maskCommand)
}

/// Reads what an app copies that way.
private func withCopyingApp(
    _ way: CopyingApp.Way, _ text: String, _ body: (ReadCopy) throws -> Void
) async throws {
    try await withTidyDesktop {
        var app: CopyingApp?
        defer { app?.quit() }
        let copy = try await ReadCopy.after("a copy in an app that is \(way)") {
            app = try CopyingApp(way, text)
        }
        try body(copy)
    }
}
