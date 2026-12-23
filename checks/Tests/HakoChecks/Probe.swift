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
        for start in 1...6 {
            let load = start % 2 == 0
            try await withHako(
                ["--login"] + japanese, look: MacLook(.dark, .white)
            ) { hako in
                try await Record.wait(
                    for: "Hako has started", in: hako, lines: "the launcher's page has drawn")
                let processes = load ? try busy() : []
                defer { for process in processes { process.terminate() } }
                for open in 1...3 {
                    let film = try await ProbeFilm.start()
                    try await WayIn.menuBar.open(hako)
                    try await Task.sleep(for: .seconds(2))
                    let name = "s\(start)\(load ? "busy" : "idle")-o\(open)"
                    let looks = try await film.stop(
                        measuring: try SettingsWindow.frame(of: hako), name: name, folder: folder,
                        most: 14)
                    let shown = looks.filter(\.shown)
                    let problems = FirstShowVerdict(looks).problems(of: "the settings")
                    say(
                        "PROBE \(name): \(problems.isEmpty ? "whole" : problems.joined())\n"
                            + shown.map { "PROBE   \($0)" }.joined(separator: "\n"))
                    try await Keyboard.press(.w, .maskCommand)
                    try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
                }
            }
        }
    }

    /// Fails on purpose: its evidence is to be kept though Hako never started.
    @Test func failsBeforeHakoStarts() async throws {
        let before = { throw CheckFailure("before Hako starts") }
        try await withHako(before: before) { _ in }
    }
}
