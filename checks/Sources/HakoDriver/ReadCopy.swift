import AppKit
import Foundation

/// What the Hako under check reads of a copy, in the process it starts for that:
/// its executable, which reads the clipboard and says what it read in messages
/// (`src-tauri/src/clipboard/message.rs`).
public struct ReadCopy {
    /// The first item's forms by their names, of a copy that is text.
    public private(set) var forms: [String: Data] = [:]
    /// The image of each item, of a copy that is images.
    public private(set) var images: [Image] = []
    /// Where each file is, of a copy that is files.
    public private(set) var files: [URL] = []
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

    /// Reads the copy with the count. The process is to end by itself, and one
    /// that does not is ended here, so that a check says so.
    private static func read(_ count: Int) async throws -> ReadCopy {
        let sent = FileManager.default.temporaryDirectory
            .appending(path: "hako-read-\(UUID().uuidString)")
        try Data().write(to: sent)
        defer { try? FileManager.default.removeItem(at: sent) }
        let process = Process()
        process.executableURL = try HakoApp.executable()
        process.arguments = ["--read-clipboard", String(count)]
        process.standardOutput = try FileHandle(forWritingTo: sent)
        let clock = ContinuousClock()
        let started = clock.now
        try process.run()
        defer { if process.isRunning { kill(process.processIdentifier, SIGKILL) } }
        while process.isRunning {
            try check(
                clock.now < started + patience,
                "the process that reads a copy still runs after \(patience)")
            try await pause(.milliseconds(20), while: "the process that reads a copy ends")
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
                if content.form == "public.file-url",
                    let file = URL(string: String(decoding: data, as: UTF8.self))
                {
                    files.append(file)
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
