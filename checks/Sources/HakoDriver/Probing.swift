import AppKit
import ApplicationServices
import Foundation

/// A probe, not for merge.
public enum Probing {
    /// The frames of the run that failed, as its log has them.
    public static func looks(_ path: String) throws -> [IconLook] {
        try String(contentsOfFile: path, encoding: .utf8).split(separator: "\n").map { line in
            let part = line.split(separator: " ").compactMap { Double($0) }
            return IconLook(time: part[0], h: part[1], box: part[2], above: part[3], dot: part[4])
        }
    }

    /// Fails so many times, and then does what it should.
    public static func failing(_ times: Int) throws -> Bool {
        var left = times
        return try allowing("macOS took no picture of the screen") {
            if left > 0 {
                left -= 1
                throw CheckFailure("could not create image from display")
            }
            return true
        }
    }

    public static func stopFor(_ hako: Hako, _ seconds: Double) {
        let pid = hako.pid
        kill(pid, SIGSTOP)
        Thread.detachNewThread {
            Thread.sleep(forTimeInterval: seconds)
            kill(pid, SIGCONT)
        }
    }

    /// Takes a press on the background switch back as soon as it shows, so many
    /// times, as macOS does now and then.
    public static func takeBack(_ name: String, _ on: Bool, _ times: Int) {
        Thread.detachNewThread {
            let end = Date().addingTimeInterval(40)
            var left = times
            while left > 0, Date() < end {
                if let found = SystemSettings.backgroundSwitch(name),
                    SystemSettings.isOn(found) == on
                {
                    let done = AXUIElementPerformAction(found, kAXPressAction as CFString)
                    say("probe: took a press back (\(done.rawValue))")
                    left -= 1
                    // Turned on, macOS starts Hako, which does away with the file.
                    Thread.sleep(forTimeInterval: 2)
                    do { try clear() } catch { say("probe: not cleared: \(error)") }
                }
                Thread.sleep(forTimeInterval: 0.01)
            }
        }
    }

    /// The processes of Hako, with their arguments.
    public static func running() -> String {
        ((try? run("/usr/bin/pgrep", ["-fl", "MacOS/hako"])) ?? "none")
            .replacingOccurrences(of: "\n", with: " | ")
    }

    public static func pids() -> String {
        ((try? run("/usr/bin/pgrep", ["-x", "hako"])) ?? "none")
            .replacingOccurrences(of: "\n", with: " ")
    }

    /// Which Hako has windows on the screen, by its process.
    public static func shown() -> String {
        let all =
            CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID)
            as? [[String: Any]] ?? []
        let ours = all.filter {
            ($0[kCGWindowOwnerName as String] as? String)?.lowercased() == "hako"
        }
        return ours.map {
            "\($0[kCGWindowOwnerPID as String] ?? 0):layer \($0[kCGWindowLayer as String] ?? 0)"
        }.sorted().joined(separator: ",")
    }

    public static func end() {
        OldLoginItem.stop()
        _ = try? run("/usr/bin/pkill", ["-x", "hako"])
        try? OldLoginItem.remove()
    }

    public static var oldIsOn: Bool { OldLoginItem.status == .enabled }
    public static var oldStatus: Int { OldLoginItem.status.rawValue }

    /// Stops the Hako macOS started when the switch was turned on, and writes the
    /// file it did away with again.
    static func clear() throws {
        OldLoginItem.stop()
        _ = try? run("/usr/bin/pkill", ["-x", "hako"])
        try OldLoginItem.job(["--login"]).write(to: OldLoginItem.file)
    }

    /// Has the switch on, whatever it was before.
    public static func turnOn(_ name: String) async throws {
        try await writeFile()
        if !oldIsOn {
            try await SystemSettings.setBackground(name, true) {
                OldLoginItem.status != .requiresApproval
            }
            try await pause(.seconds(2))
            try clear()
            try await wait(for: "probe: the switch is on") { oldIsOn }
        }
    }

    public static func writeFile() async throws {
        try FileManager.default.createDirectory(
            at: OldLoginItem.file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try OldLoginItem.job(["--login"]).write(to: OldLoginItem.file)
        try await wait(for: "macOS notices the file of an older Hako") {
            [.enabled, .requiresApproval].contains(OldLoginItem.status)
        }
    }
}
