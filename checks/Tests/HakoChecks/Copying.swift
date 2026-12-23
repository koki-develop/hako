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
        @Test("files, folders, pictures and apps copied in the Finder are found again")
        func finder() async throws {
            try await withTidyDesktop {
                let folder = try makeFolder()
                let files = ["one.txt", "見積が.txt", "three.png"]
                let folders = ["a folder", "an app.app"]
                for name in files {
                    try image().write(to: folder.appending(path: name))
                }
                for name in folders {
                    try FileManager.default.createDirectory(
                        at: folder.appending(path: name), withIntermediateDirectories: false)
                }
                let copy = try await copyInFinder(all: files.count + folders.count, of: folder)
                try check(copy.end == "whole", "it is read whole, not \(copy)")
                try check(copy.text == nil && copy.images.isEmpty, "it is only files, not \(copy)")
                try check(
                    try places(copy.files.map(\.url)) == places(files + folders, in: folder),
                    "the files are where they are, not \(copy.files.map(\.url))")
                let marks = NSPasteboard.general.types?.map(\.rawValue) ?? []
                try check(
                    marks.contains("com.apple.finder.noderef"),
                    "the Finder marks what it copies, not with \(marks)")

                try FileManager.default.moveItem(
                    at: folder.appending(path: "one.txt"), to: folder.appending(path: "moved.txt"))
                let found = try await ReadCopy.find(copy.files)
                let now = ["moved.txt"] + files.dropFirst() + folders
                try check(
                    try places(found) == places(now, in: folder),
                    "the files are found where they are now, not \(found)")
            }
        }

        @Test("a thousand files copied in the Finder are read in time")
        func manyFiles() async throws {
            try await withTidyDesktop {
                let folder = try makeFolder()
                for number in 1...1000 {
                    try Data().write(to: folder.appending(path: "\(number).txt"))
                }
                let copy = try await copyInFinder(all: 1000, of: folder)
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

/// The paths of what is at the URLs, the same however they are written.
private func places(_ urls: [String]) throws -> Set<String> {
    try Set(
        urls.map { url in
            try check(!url.hasPrefix("file:///.file/"), "it is a number and no place: \(url)")
            return place(try #require(URL(string: url)))
        })
}

private func places(_ names: [String], in folder: URL) -> Set<String> {
    Set(names.map { place(folder.appending(path: $0)) })
}

private func place(_ file: URL) -> String {
    file.resolvingSymlinksInPath().path.precomposedStringWithCanonicalMapping
}

/// Copies all that is in the folder in the Finder, and reads it.
private func copyInFinder(all count: Int, of folder: URL) async throws -> ReadCopy {
    try run("/usr/bin/open", [folder.path])
    try await wait(for: "the Finder shows the folder with the files") {
        Desktop.finderWindows() > 0
    }
    try Desktop.activateFinder()
    try await wait(for: "the Finder is in front") {
        try Desktop.frontmostApp() == "Finder"
    }
    return try await ReadCopy.after("a copy of \(count) files in the Finder") {
        let clock = ContinuousClock()
        let end = clock.now + patience
        // The Finder selects only what it has listed so far, at first nothing. It
        // is not asked again before it has copied, or the next copy would come
        // while one is read.
        repeat {
            let before = NSPasteboard.general.changeCount
            repeat {
                try check(clock.now < end, "the Finder never copied all \(count) files")
                try await Keyboard.press(.a, .maskCommand)
            } while try !Desktop.hasSelectionInFinder()
            try await Keyboard.press(.c, .maskCommand)
            try await wait(for: "the Finder copies") {
                NSPasteboard.general.changeCount != before
            }
            try await pause(.seconds(1), while: "the Finder copies all of it")
        } while NSPasteboard.general.pasteboardItems?.count != count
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
