import Foundation
import HakoDriver
import Testing

@Suite(.serialized, .timeLimit(.minutes(9)))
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
        let modes = ["now", "draw", "clear"]
        for start in 0..<24 {
            let mode = modes[start % 3]
            let load = start / 3 % 2 == 1
            try await withHako(
                ["--login", "--try=\(mode)"] + japanese, look: MacLook(.dark, .white)
            ) { hako in
                try await Record.wait(
                    for: "Hako has started", in: hako, lines: "the launcher's page has drawn")
                let processes = try load ? busy() : []
                defer { for process in processes { process.terminate() } }
                let film = try await Filming.start()
                try await WayIn.menuBar.open(hako)
                try await Task.sleep(for: .seconds(2))
                let name = String(format: "%@-%02d%@", mode, start, load ? "busy" : "idle")
                let window = try SettingsWindow.frame(of: hako)
                let looks = try await film.stopKeeping(
                    measuring: window, name: name, folder: folder)
                let problems = FirstShowVerdict(looks).problems(of: "the settings")
                say(
                    "PROBE \(name): \(problems.isEmpty ? "whole" : problems.joined())\n"
                        + looks.filter(\.shown).map { "PROBE   \($0)" }.joined(separator: "\n"))
            }
        }
    }
}
