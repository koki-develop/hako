import AppKit
import Foundation

/// What was tried on a Mac (to be removed).
public enum Trial {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var lines: [String] = []
    nonisolated(unsafe) static var stills: [Still] = []

    static func note(_ line: String) { lock.withLock { lines.append(line) } }

    public static func start() {
        lock.withLock { lines = [] }
        stills = []
    }

    public static func trace(from: Double) -> String {
        lock.withLock {
            lines.filter { line in
                let words = line.split { $0 == " " || $0 == "\n" }
                return words.count > 1 && (Double(words[1]) ?? 0) >= from
            }.joined(separator: "\n")
        }
    }

    /// The frames that came after the end but say they were shown before it, how late
    /// the frames before the end came at most, and whether their times go back.
    public static func late(from: Double, to: Double) -> String {
        let events = lock.withLock { lines }.compactMap { line -> (Double, Double)? in
            let words = line.split(separator: " ")
            guard words.first == "arrived", words.count > 5, words[5] == "0",
                let arrived = Double(words[1]), let shown = Double(words[3])
            else { return nil }
            return (arrived, shown)
        }
        let early = events.filter { $0.0 > to && $0.1 < to }
        let before = events.filter { $0.0 <= to && $0.1 >= from }
        let back = zip(events, events.dropFirst()).filter { $0.1.1 < $0.0.1 }.count
        let last = before.last.map { to - $0.0 } ?? -1
        return "early \(early) most late \(before.map { $0.0 - $0.1 }.max() ?? -1)"
            + " last came \(last) before the end, went back \(back) times"
    }

    /// Watches the windows on the screen, and notes each time they change.
    public static func watchWindows(for seconds: Double) async throws {
        var last = ""
        let end = ScreenStream.now() + seconds
        while ScreenStream.now() < end {
            let now = ScreenWindow.onScreen().filter { $0.layer > -1000 }.map {
                "\($0.layer)|\($0.owner)|\($0.title)|\($0.alpha)|\($0.frame)"
            }.joined(separator: "\n    ")
            if now != last {
                note(String(format: "windows %.3f\n    ", ScreenStream.now()) + now)
                last = now
            }
            try await pause(.milliseconds(40))
        }
    }

    /// The last frames of the film before `to` and the first after it, whole.
    public static func lastStills(before to: Double) -> [(String, String)] {
        let sorted = stills.sorted { $0.time < $1.time }
        let before = sorted.filter { $0.time < to }.suffix(3)
        let after = sorted.filter { $0.time >= to }.prefix(1)
        return (Array(before) + Array(after)).map { still in
            let (width, height) = (still.width / 2, still.height / 2)
            var pixels = [UInt8](repeating: 0, count: width * height)
            for y in 0..<height {
                for x in 0..<width {
                    pixels[y * width + x] = still.pixels[y * 2 * still.width + x * 2] & 0xF0
                }
            }
            return (
                String(format: "still %.3f", still.time),
                encoded(GreyPicture(width: width, height: height, pixels: pixels))
            )
        }
    }

    static func encoded(_ picture: GreyPicture) -> String {
        let file = FileManager.default.temporaryDirectory
            .appending(path: "trial-\(UUID().uuidString).png")
        try? picture.write(to: file)
        return (try? Data(contentsOf: file).base64EncodedString()) ?? ""
    }

    /// The screen as another tool sees it now, small.
    public static func screen() -> String {
        let file = FileManager.default.temporaryDirectory
            .appending(path: "trial-\(UUID().uuidString).png")
        let small = file.deletingPathExtension().appendingPathExtension("jpg")
        try? Screen.shootAll(to: file)
        _ = try? run(
            "/usr/bin/sips",
            ["-Z", "640", "-s", "format", "jpeg", file.path, "--out", small.path])
        return (try? Data(contentsOf: small).base64EncodedString()) ?? ""
    }

    public static func sayPicture(_ name: String, _ data: String) {
        say("PICTURE \(name)")
        var rest = Substring(data)
        while !rest.isEmpty {
            say("P64 " + rest.prefix(3000))
            rest = rest.dropFirst(3000)
        }
        say("PICTURE END")
    }
}
