import Foundation
import HakoDriver
import Testing

/// A probe, not for merge (DEV-411): what the calculator hidden with Command+H
/// leaves in front, with no Hako running.
@Suite struct FrontProbe {
    @Test func calculator() async throws {
        tidyDesktop()
        try await pause(.seconds(2))
        try await TextEdit.typeInEmptyDocument("1")
        try run("/usr/bin/open", ["-a", "Calculator"])
        try await wait(for: "Calculator is in front") {
            try Desktop.frontmostApp() == "Calculator"
        }
        try await pause(.seconds(1))
        try await Keyboard.press(.h, .maskCommand)
        try await pause(.seconds(2))
        let front = try Desktop.frontmostApp()
        let environment = ProcessInfo.processInfo.environment
        let line = "VERDICT \(environment["HAKO_PROBE_WHEN"] ?? "?"), in front: \(front)\n"
        let log = try FileHandle(
            forWritingTo: URL(filePath: environment["HAKO_PROBE_LOG"] ?? ""))
        try log.seekToEnd()
        log.write(Data(line.utf8))
        try Desktop.quit("Calculator")
    }
}
