import CoreGraphics
import Foundation

/// What the screen and Hako looked like when a check failed, as files for CI to
/// keep.
public enum Evidence {
    /// Writes the evidence to a new folder and returns its files.
    public static func collect(_ hako: Hako?) -> [URL] {
        let folder = FileManager.default.temporaryDirectory
            .appending(path: "hako-evidence-\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var files: [URL] = []
        let screen = folder.appending(path: "screen.png")
        if (try? Screen.shootAll(to: screen)) != nil {
            files.append(screen)
        }
        let windows = folder.appending(path: "windows.txt")
        let alerts = (try? Desktop.alerts()) ?? "could not be read"
        let listed = onScreenWindows() + "\nwhat macOS shows for itself:\n\(alerts)\n"
        // Into the log too, for who can read that and not the files.
        say("--- the windows on the screen, front to back:\n\(listed)---")
        say("in front: \((try? Desktop.frontmostApp()) ?? "could not be read")")
        if (try? listed.write(to: windows, atomically: true, encoding: .utf8)) != nil {
            files.append(windows)
        }
        if let record = try? Record.file(), FileManager.default.fileExists(atPath: record.path) {
            let copy = folder.appending(path: "hako.log")
            if (try? FileManager.default.copyItem(at: record, to: copy)) != nil {
                files.append(copy)
            }
        }
        if let hako {
            let copy = folder.appending(path: "hako-stderr.txt")
            if (try? FileManager.default.copyItem(at: hako.standardError, to: copy)) != nil {
                files.append(copy)
            }
            if let sample = sample(hako, in: folder) {
                files.append(sample)
            }
        }
        return files
    }

    /// What Hako does in two seconds, by thread. What its main thread does is printed too:
    /// an agent's session can read the log, and not the files.
    @discardableResult
    static func sample(_ hako: Hako, in folder: URL) -> URL? {
        guard hako.isRunning else { return nil }
        let file = folder.appending(path: "hako-sample.txt")
        do {
            try run(
                "/usr/bin/sudo", ["/usr/bin/sample", "\(hako.pid)", "2", "-file", file.path])
            let text = try String(contentsOf: file, encoding: .utf8)
            // Each thread begins with how often it was seen and "Thread_" and its number.
            let threads = text.split(separator: "\n").split { $0.contains(" Thread_") }
            say("--- the main thread of Hako:")
            say(threads.dropFirst().first?.joined(separator: "\n") ?? "(none)")
            say("---")
            return file
        } catch {
            say("could not see what Hako does: \(error)")
            return nil
        }
    }

    /// The windows on the screen, front to back: layer, app, title and frame.
    public static func onScreenWindows() -> String {
        ScreenWindow.onScreen().map {
            "layer \($0.layer)\t\($0.owner) (\($0.pid))\t\"\($0.title)\"\t\($0.frame)"
        }.joined(separator: "\n") + "\n"
    }
}
