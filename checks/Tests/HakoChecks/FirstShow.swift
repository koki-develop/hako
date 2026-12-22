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
            try await withHako(look: Self.look) { hako in
                let filming = try await Filming.start()
                let looks: [ShowLook]
                do {
                    try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                    try await settle()
                    looks = try await stop(filming, hako)
                } catch {
                    await filming.cancel()
                    throw error
                }
                try checkDrawn()
                try await judge(looks, "started (\(time))")
            }
        }

        @Test("Option+Space shows the launcher whole the first time after a start at login")
        func atLogin() async throws {
            try await withHako(["--login"], look: Self.look) { hako in
                try await Record.wait(
                    for: "the page draws out of sight after a start at login", in: hako,
                    lines: "the launcher's page has drawn")
                let filming = try await Filming.start()
                let looks: [ShowLook]
                do {
                    try await pause(.seconds(1))
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                    try await settle()
                    looks = try await stop(filming, hako)
                } catch {
                    await filming.cancel()
                    throw error
                }
                try checkDrawn()
                try await judge(looks, "at login")
            }
        }
    }
}

/// Waits for the launcher to settle: its icons and list are there by then.
private func settle() async throws {
    try await pause(.seconds(3), while: "the launcher settles")
}

private func stop(_ filming: Filming, _ hako: Hako) async throws -> [ShowLook] {
    guard let frame = Launcher.window(of: hako)?.frame else {
        await filming.cancel()
        throw CheckFailure("the launcher is not showing to be measured")
    }
    return try await filming.stop(measuring: frame)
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

private func judge(_ looks: [ShowLook], _ name: String) async throws {
    let verdict = FirstShowVerdict(looks)
    let problems = verdict.problems()
    if !problems.isEmpty {
        let file = FileManager.default.temporaryDirectory.appending(
            path: "first-show-\(name.filter(\.isLetter)).txt")
        try (FirstShowVerdict.summary(looks) + "\n").write(
            to: file, atomically: true, encoding: .utf8)
        await attach([file])
    }
    try check(
        problems.isEmpty,
        problems.joined(separator: "; ") + " (frame by frame: "
            + FirstShowVerdict.summary(verdict.shown.prefix(12).map { $0 }) + ")")
    say(
        "ok: the launcher \(name) showed whole from its first frame"
            + " (\(verdict.shown.count) frames, first \(verdict.shown.first.map(\.description) ?? "none"),"
            + " settled \(looks.last.map(\.description) ?? "none"))"
    )
}
