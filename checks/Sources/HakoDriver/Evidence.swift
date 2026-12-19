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
        }
        return files
    }

    /// The windows on the screen, front to back: layer, app, title and frame.
    public static func onScreenWindows() -> String {
        let windows =
            CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]
            ?? []
        return windows.map { window in
            let layer = (window[kCGWindowLayer as String] as? NSNumber)?.intValue ?? 0
            let owner = window[kCGWindowOwnerName as String] as? String ?? "?"
            let pid = (window[kCGWindowOwnerPID as String] as? NSNumber)?.intValue ?? 0
            let title = window[kCGWindowName as String] as? String ?? ""
            let frame =
                (window[kCGWindowBounds as String] as? NSDictionary)
                .flatMap { CGRect(dictionaryRepresentation: $0 as CFDictionary) } ?? .zero
            return "layer \(layer)\t\(owner) (\(pid))\t\"\(title)\"\t\(frame)"
        }.joined(separator: "\n") + "\n"
    }
}
