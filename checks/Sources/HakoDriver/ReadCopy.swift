import AppKit
import Foundation

/// What the Hako under check reads of a copy, in the process it starts for that:
/// its executable, which reads the clipboard and says what it read in messages
/// (`src-tauri/src/features/clipboard/message.rs`).
public struct ReadCopy {
    /// The first item's forms by their names, of a copy that is text or files.
    public private(set) var forms: [String: Data] = [:]
    /// The image of each item, of a copy that is images.
    public private(set) var images: [Image] = []
    /// The URL and the bookmark of each file, of a copy that is files.
    public private(set) var files: [File] = []
    /// How reading ended, or nil when the process ended before it was done.
    public private(set) var end: String?
    /// How long the process took.
    public private(set) var time: Duration = .zero

    public struct Image: Equatable {
        /// The name of its form.
        public let form: String
        /// In pixels, as Hako says it is.
        public let width: Int
        public let height: Int
        public let data: Data
    }

    public struct File {
        /// As it is, as a URL of Foundation is another once it has a number in the
        /// place of the path.
        public let url: String
        fileprivate var bookmark = Data()
    }

    public var text: String? {
        forms["public.utf8-plain-text"].map { String(decoding: $0, as: UTF8.self) }
    }

    /// Does what copies something, and reads it as Hako does once it sees that
    /// the count of the clipboard changed.
    public static func after(_ what: String, _ copy: () async throws -> Void) async throws
        -> ReadCopy
    {
        let before = NSPasteboard.general.changeCount
        try await copy()
        let clock = ContinuousClock()
        let end = clock.now + patience
        while NSPasteboard.general.changeCount == before {
            try check(clock.now < end, "\(what): nothing was copied")
            try await pause(.milliseconds(20), while: what)
        }
        let read = try await read(NSPasteboard.general.changeCount)
        say("\(what): read \(read)")
        return read
    }

    /// Reads the copy with the count.
    private static func read(_ count: Int) async throws -> ReadCopy {
        try await run(["--read-clipboard", String(count)], given: Data())
    }

    /// The URL of where each of the files is now, as Hako finds them by what it
    /// remembered.
    public static func find(_ files: [File]) async throws -> [String] {
        var asked = Data()
        for (item, file) in files.enumerated() {
            let length = file.bookmark.count
            asked += Data(
                #"{"content":{"item":\#(item),"form":"\#(bookmarkForm)","length":\#(length)}}"#.utf8
            )
            asked += Data("\n".utf8) + file.bookmark
        }
        asked += Data("{\"ended\":\"whole\"}\n".utf8)
        let found = try await run(["--find-copied-files"], given: asked)
        try check(found.end == "whole", "Hako looks for all of the files, not \(found)")
        return found.files.map(\.url)
    }

    /// Runs Hako's executable for what it is told on standard input. The process
    /// is to end by itself, and one that does not is ended here, so that a check
    /// says so.
    private static func run(_ arguments: [String], given: Data) async throws -> ReadCopy {
        let name = "hako-read-\(UUID().uuidString)"
        let asked = FileManager.default.temporaryDirectory.appending(path: "\(name)-asked")
        let sent = FileManager.default.temporaryDirectory.appending(path: name)
        try given.write(to: asked)
        try Data().write(to: sent)
        defer {
            try? FileManager.default.removeItem(at: asked)
            try? FileManager.default.removeItem(at: sent)
        }
        let process = Process()
        process.executableURL = try HakoApp.executable()
        process.arguments = arguments
        process.standardInput = try FileHandle(forReadingFrom: asked)
        process.standardOutput = try FileHandle(forWritingTo: sent)
        let clock = ContinuousClock()
        let started = clock.now
        try process.run()
        defer { if process.isRunning { kill(process.processIdentifier, SIGKILL) } }
        while process.isRunning {
            try check(
                clock.now < started + patience,
                "Hako with \(arguments[0]) still runs after \(patience)")
            try await pause(.milliseconds(20), while: "Hako with \(arguments[0]) ends")
        }
        var copy = ReadCopy()
        copy.time = clock.now - started
        copy.take(try Data(contentsOf: sent))
        return copy
    }

    private struct Message: Decodable {
        struct Content: Decodable {
            let item: Int
            let form: String
            let length: Int
        }
        struct Image: Decodable {
            struct About: Decodable {
                let form: String
                let width: Int
                let height: Int
            }
            let about: About
            let length: Int
        }
        let content: Content?
        let image: Image?
        let ended: String?
    }

    private mutating func take(_ sent: Data) {
        var rest = sent[...]
        while let newline = rest.firstIndex(of: UInt8(ascii: "\n")) {
            guard
                let message = try? JSONDecoder().decode(
                    Message.self, from: Data(rest[..<newline]))
            else { return }
            rest = rest[(newline + 1)...]
            if let content = message.content {
                let data = Data(rest.prefix(content.length))
                if content.item == 0 {
                    forms[content.form] = data
                }
                if content.form == "public.file-url" {
                    files.append(File(url: String(decoding: data, as: UTF8.self)))
                }
                if content.form == bookmarkForm {
                    files[files.count - 1].bookmark = data
                }
                rest = rest.dropFirst(content.length)
            }
            if let image = message.image {
                images.append(
                    Image(
                        form: image.about.form, width: image.about.width,
                        height: image.about.height, data: Data(rest.prefix(image.length))))
                rest = rest.dropFirst(image.length)
            }
            end = message.ended ?? end
        }
    }
}

/// The form Hako gives the bookmark of a file.
private let bookmarkForm = "me.koki.hako.bookmark"

extension ReadCopy: CustomStringConvertible {
    public var description: String {
        let sizes = forms.sorted { $0.key < $1.key }.map { "\($0.key) (\($0.value.count) bytes)" }
        let pictures = images.map {
            "\($0.form) of \($0.width)x\($0.height) (\($0.data.count) bytes)"
        }
        return
            "\(sizes), images: \(pictures), \(files.count) files, ended: \(end ?? "by macOS"), in \(time)"
    }
}
