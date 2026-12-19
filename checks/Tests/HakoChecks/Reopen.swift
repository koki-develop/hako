import Foundation
import HakoDriver
import Testing

/// A way to hide the launcher while it shows typed text.
enum HideWay: String, CaseIterable, CustomTestStringConvertible {
    case enter
    case escape
    case hotkey
    case anotherApp

    var testDescription: String {
        switch self {
        case .enter: "Enter"
        case .escape: "Escape"
        case .hotkey: "Option+Space"
        case .anotherApp: "another app"
        }
    }

    func hide() async throws {
        switch self {
        case .enter: try await Keyboard.press(.enter)
        case .escape: try await Keyboard.press(.escape)
        case .hotkey: try await Keyboard.optionSpace()
        case .anotherApp: try Desktop.activateFinder()
        }
    }
}

extension Checks {
    /// Shown again, the launcher has nothing in it from the time it was hidden,
    /// not even for a frame: whichever way it was hidden, the page empties itself
    /// before it is shown again.
    @Suite struct Reopen {
        @Test(
            "the launcher shown again has no text from its first frame", arguments: HideWay.allCases
        )
        func reopen(_ way: HideWay) async throws {
            let name = way.testDescription
            try await withTestApps(TestApps.thirty) { _ in
                try await withHako(japanese) { hako in
                    let placement = try await showAgain(hako)
                    try await Keyboard.type("hakocheck")
                    try await waitView(
                        hako, "the test apps are listed before the launcher is hidden by \(name)"
                    ) {
                        $0.input == "hakocheck" && $0.first == "HakoCheck01" && $0.whole == 8
                    }
                    guard let frame = Launcher.window(of: hako)?.frame else {
                        throw CheckFailure("the launcher is not showing to be recorded")
                    }
                    let recording = try await Recording.start(
                        left: Int(frame.minX), top: Int(placement.top), width: Int(frame.width))
                    // What is behind the launcher while it is hidden, for when the
                    // recording does not see the dark desktop.
                    let hidden = FileManager.default.temporaryDirectory.appending(
                        path: "hidden-\(way).png")
                    let frames: [Frame]
                    do {
                        let started = ContinuousClock.now
                        try await pause(.seconds(2))
                        try await way.hide()
                        try await Launcher.waitHidden(
                            hako, "\(name) hides the launcher while it shows typed text")
                        try await pause(.seconds(1))
                        try Screen.shootAll(to: hidden)
                        try await pause(.seconds(1))
                        try await Keyboard.optionSpace()
                        try await Launcher.waitShown(
                            hako, "Option+Space shows the launcher again after \(name)")
                        try await pause(.seconds(15) - (ContinuousClock.now - started))
                        frames = try await recording.stop()
                    } catch {
                        // A recording left running would measure every frame for
                        // the checks after this one.
                        _ = try? await recording.stop()
                        throw error
                    }

                    let verdict = ReopenVerdict(frames)
                    if verdict.phase != 3 || verdict.withText != 0 {
                        let text =
                            frames.map(String.init(describing:)).joined(separator: "\n") + "\n"
                        let file = FileManager.default.temporaryDirectory.appending(
                            path: "frames-\(way).txt")
                        try text.write(to: file, atomically: true, encoding: .utf8)
                        await attach([file, hidden])
                    }
                    try check(
                        verdict.phase == 3,
                        "the recording did not see the text, then the desktop, then the launcher,"
                            + " for \(name) (reached \(verdict.phase) of 3; brightness and edges,"
                            + " frame by frame: \(ReopenVerdict.summary(frames)))")
                    try check(
                        verdict.withText == 0,
                        "the launcher shown again after \(name) had the text it was hidden with,"
                            + " in \(verdict.withText) frames, with \(verdict.shownAgain) frames"
                            + " of the launcher recorded after it was shown again")
                    say(
                        "ok: the launcher shown again after \(name) has an empty input from its"
                            + " first frame (\(verdict.shownAgain) frames recorded)")
                }
            }
        }
    }
}
