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
            try await startingHako { hako in
                let looks = try await ShowLook.film {
                    try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                    return try await settled(hako)
                }
                try checkDrawn()
                try await judge(FirstShowVerdict(looks), of: "the launcher started (\(time))")
            }
        }

        @Test("Option+Space shows the launcher whole the first time after a start at login")
        func atLogin() async throws {
            try await startingHako(["--login"]) { hako in
                try await Record.wait(
                    for: "the page draws out of sight after a start at login", in: hako,
                    lines: "the launcher's page has drawn")
                let looks = try await ShowLook.film {
                    try await pause(.seconds(1))
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                    return try await settled(hako)
                }
                try checkDrawn()
                try await judge(FirstShowVerdict(looks), of: "the launcher at login")
            }
        }
    }
}

/// Starts Hako and runs the check, and again when it failed because macOS was
/// slow to make the icons.
private func startingHako(
    _ arguments: [String] = [], _ body: (Hako) async throws -> Void
) async throws {
    try await allowing("macOS was slow to make the icons", when: gaveUpOnIcons) {
        try await withHako(arguments, look: Checks.FirstShow.look, body)
    }
}

/// Whether Hako showed the launcher without all of its icons once it had waited
/// for them as long as it should (`ICON_WAIT_MS` in `src/launcher/useReady.ts`),
/// as macOS can take many seconds to make one the first time in a look. A Hako
/// that waits less is at fault itself.
private func gaveUpOnIcons() throws -> Bool {
    guard let waited = try Record.waitForIcons() else { return false }
    return waited >= 3000
}

/// Waits for the launcher to settle, and returns where it is: its icons and list
/// are there by then.
private func settled(_ hako: Hako) async throws -> CGRect {
    try await pause(.seconds(3), while: "the launcher settles")
    return try Launcher.frame(of: hako)
}

/// The launcher showed once its page had drawn out of sight, and not because
/// the wait for it ran out.
private func checkDrawn() throws {
    try check(
        try Record.count("the launcher's page has drawn") == 1,
        "the record does not say the launcher's page drew out of sight once")
    try check(
        try Record.count("did not draw within") == 0,
        "the launcher stopped waiting for its page to draw")
}
