import Foundation
import HakoDriver
import Testing

@Suite(.serialized, .timeLimit(.minutes(14)))
struct Probe {
    private var folder: URL {
        URL(fileURLWithPath: ProcessInfo.processInfo.environment["PROBE_FOLDER"] ?? "/tmp")
    }

    /// Keeps the processors busy, as a slow Mac would be.
    private func busy() throws -> [Process] {
        try (0..<ProcessInfo.processInfo.activeProcessorCount * 2).map { _ in
            let process = Process()
            process.executableURL = URL(fileURLWithPath: "/usr/bin/yes")
            process.standardOutput = FileHandle.nullDevice
            try process.run()
            return process
        }
    }

    @Test func settings() async throws {
        say("PROBE cores \(try run("/usr/sbin/sysctl", ["-n", "hw.physicalcpu_max"]))")
        let modes = [("remote", "now"), ("remote", "draw"), ("tiled", "now"), ("tiled", "draw")]
        // The first start of all is a warm-up: the page of a Hako just built is slow to load.
        for start in -1..<40 {
            let (path, mode) = modes[max(start, 0) % 4]
            let load = start >= 0 && start / 4 % 2 == 1
            do {
                try await withHako(
                    [
                        "--login", "--try=\(mode)", "-WebKit2UseRemoteLayerTreeDrawingArea",
                        path == "remote" ? "YES" : "NO",
                    ] + japanese, look: MacLook(.dark, .white)
                ) { hako in
                    try await Record.wait(
                        for: "Hako has started", in: hako, lines: "the launcher's page has drawn")
                    let processes = try load ? busy() : []
                    defer { for process in processes { process.terminate() } }
                    let film = try await Filming.start()
                    try await MenuBar.choose("設定…", in: hako)
                    try await wait(for: "the settings are on the screen", in: hako) {
                        !SettingsWindow.windows(of: hako).isEmpty
                    }
                    try await Task.sleep(for: .seconds(3))
                    let name = String(
                        format: "%@%@-%02d%@", path, mode, start, load ? "busy" : "idle")
                    let window = try SettingsWindow.frame(of: hako)
                    let looks = try await film.stopKeeping(
                        measuring: window, name: name, folder: folder)
                    let problems = FirstShowVerdict(looks).problems(of: "the settings")
                    say(
                        "PROBE \(name): \(problems.isEmpty ? "whole" : problems.joined())\n"
                            + looks.filter(\.shown).map { "PROBE   \($0)" }.joined(separator: "\n"))
                }
            } catch {
                say("PROBE start \(start) \(mode) FAILED")
            }
        }
    }
}
