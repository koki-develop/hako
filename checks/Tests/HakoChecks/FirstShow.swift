import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The first time the launcher shows after Hako starts, it shows whole from
    /// its first frame: never the input alone, an empty window, or its rows
    /// without their icons. Filmed dark, on a white desktop the glass lets
    /// through, as an empty launcher stands out there.
    @Suite struct FirstShow {
        static let look = MacLook(.dark, .white)

        @Test("Hako started shows the launcher whole from its first frame", arguments: 1...2)
        func started(_ time: Int) async throws {
            try await filming("the launcher started (\(time))") { hako in
                try await ShowLook.film { _ in
                    try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                    return try await settled(hako)
                }
            }
        }

        @Test("Option+Space shows the launcher whole the first time after a start at login")
        func atLogin() async throws {
            try await filming("the launcher at login", ["--login"]) { hako in
                try await Record.wait(
                    for: "the page draws out of sight after a start at login", in: hako,
                    lines: "the launcher's page has drawn")
                return try await ShowLook.film { _ in
                    try await pause(.seconds(1))
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                    return try await settled(hako)
                }
            }
        }

        // PROBE: the same films with a document of TextEdit left open.
        @Test("PROBE the launcher over a document that was left")
        func probeLauncher() async throws {
            try await withHako(
                ["--login"], look: Self.look,
                before: leaveADocument
            ) { hako in
                try await Record.wait(
                    for: "the page draws out of sight after a start at login", in: hako,
                    lines: "the launcher's page has drawn")
                let looks = try await ShowLook.film { _ in
                    try await pause(.seconds(1))
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                    return try await settled(hako)
                }
                say("PROBE LEFT launcher: \(FirstShowVerdict(looks).failure() ?? "whole")")
                say("PROBE LEFT TextEdit at \((try? TextEdit.frame()) ?? .null)")
            }
        }

        @Test("PROBE the settings over a document that was left")
        func probeSettings() async throws {
            try await withHako(
                ["--login"] + japanese, look: Self.look,
                before: leaveADocument
            ) { hako in
                try await Record.waitStarted(hako)
                let looks = try await ShowLook.film { _ in
                    try await WayIn.menuBar.open(hako)
                    try await pause(.seconds(2), while: "the settings settle")
                    return try SettingsWindow.frame(of: hako)
                }
                let verdict = FirstShowVerdict(looks, still: true)
                say("PROBE LEFT settings: \(verdict.failure(of: "the settings") ?? "whole")")
            }
        }
    }
}

/// Starts Hako and judges the film of the launcher. Starts over when Hako showed
/// it without all of its icons once it had waited for them as long as it should
/// (`ICON_WAIT_MS` in `src/launcher/useReady.ts`): macOS can take many seconds to
/// make one the first time in a look, and the film may then never show them. A
/// Hako that waits less is judged.
private func filming(
    _ window: String, _ arguments: [String] = [], _ film: (Hako) async throws -> [ShowLook]
) async throws {
    try await startingOver(when: "macOS was slow to make the icons") {
        var waited: Int?
        try await withHako(arguments, look: Checks.FirstShow.look) { hako in
            let looks = try await film(hako)
            try await checkDrawn(hako)
            waited = try Record.waitForIcons().flatMap { $0 >= 3000 ? $0 : nil }
            if waited == nil {
                try await judge(FirstShowVerdict(looks), of: window)
            }
        }
        return waited.map { "\(window) showed without all of its icons after \($0) ms" }
    }
}

/// Waits for the launcher to settle, and returns where it is: its list is there by
/// then, and its icons unless macOS is slow to make them.
private func settled(_ hako: Hako) async throws -> CGRect {
    try await pause(.seconds(3), while: "the launcher settles")
    return try Launcher.frame(of: hako)
}

/// The launcher showed once its page had drawn out of sight, and not because
/// the wait for it ran out. The page was kept running for that, and no longer.
private func checkDrawn(_ hako: Hako) async throws {
    try check(
        try Record.count("the launcher's page has drawn") == 1,
        "the record does not say the launcher's page drew out of sight once")
    try check(
        try Record.count("did not draw within") == 0,
        "the launcher stopped waiting for its page to draw")
    try await Record.wait(
        for: "the launcher's page is let go once it has drawn", in: hako,
        lines: letGo)
    let lines = try (Record.text() ?? "").split(separator: "\n")
    let drawn = lines.firstIndex { $0.contains("the launcher's page has drawn") }
    let gone = lines.firstIndex { $0.contains(letGo) }
    try check(drawn! < gone!, "the launcher's page is let go after it has drawn")
}

private let letGo = "the page of launcher is no longer kept running"

private func leaveADocument() async throws {
    try await TextEdit.typeInEmptyDocument("1")
}
