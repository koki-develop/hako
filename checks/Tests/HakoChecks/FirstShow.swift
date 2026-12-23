import Foundation
import HakoDriver
import Synchronization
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
            try await keepIcons(for: Self.look)
            try await withHako(look: Self.look) { hako in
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
            try await keepIcons(for: Self.look)
            try await withHako(["--login"], look: Self.look) { hako in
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

private let iconsKept = Mutex(false)

/// Has macOS make the icons in the launcher before Hako is filmed, by starting
/// Hako until its page gets them in time. The first time an icon is asked for in
/// a look, macOS can take many seconds to make it, and Hako rightly shows without
/// it after `ICON_WAIT_MS` (`src/launcher/useReady.ts`). macOS keeps what it made
/// for whoever asks next, so once is enough for all the tests of a run.
///
/// The record says when the page was ready from the start of Hako on, which is
/// before the page begins to wait: a page ready within the limit had every icon.
private func keepIcons(for look: MacLook) async throws {
    if iconsKept.withLock({ $0 }) { return }
    let limit = 3000
    var waits: [Int] = []
    while waits.count < 5 {
        var ready: Int?
        try await withHako(look: look) { hako in
            try await Launcher.waitShown(hako, "starting Hako unfilmed shows the launcher")
            ready = try Record.pageReady()
            _ = try await settled(hako)
        }
        guard let ready else {
            throw CheckFailure("the record does not say when the launcher's page was ready")
        }
        waits.append(ready)
        if ready < limit {
            say("ok: macOS has the icons, the page was ready after \(waits) ms")
            iconsKept.withLock { $0 = true }
            return
        }
    }
    throw CheckFailure(
        "the check could not get ready, so it filmed nothing and says nothing about the first"
            + " frame of Hako: macOS may not have the icons yet, as in \(waits.count) starts the"
            + " launcher's page was never ready within \(limit) ms (\(waits) ms)")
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
