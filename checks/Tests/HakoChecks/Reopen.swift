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

    /// Gets the desktop ready before Hako starts. The other app has a window
    /// already, as opening one would put it where the launcher was, and is not
    /// the app in front: calling up the app in front changes nothing. All but the
    /// top of the window hangs below the display.
    func prepare() async throws {
        guard self == .anotherApp else { return }
        try TextEdit.openEmptyDocument()
        try await TextEdit.wait(toHold: "", "TextEdit has an empty document")
        let area = try await Desktop.usableArea()
        try TextEdit.place(CGRect(x: area.minX, y: area.maxY - 40, width: 300, height: 200))
        try Desktop.activateFinder()
    }

    func hide() async throws {
        switch self {
        case .enter: try await Keyboard.press(.enter)
        case .escape: try await Keyboard.press(.escape)
        case .hotkey: try await Keyboard.optionSpace()
        case .anotherApp: try TextEdit.activate()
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
            try await checkReopen(way)
        }

        /// The runners of CI make the glass opaque, as with less transparency.
        /// Let through, the glass over the black desktop, tinted toward white in
        /// light mode, is about 210 of 255, still brighter than what the
        /// recording takes for the launcher.
        @Test(
            "with the glass let through, the launcher shown again has no text from its first frame"
        )
        func reopenSeeThrough() async throws {
            try await checkReopen(.escape, look: MacLook(.light, .black))
        }
    }
}

/// Hides the launcher while it shows typed text, shows it again, and checks the
/// recording of the screen: it has no text from its first frame. With `look`,
/// the Mac looks like that.
private func checkReopen(_ way: HideWay, look: MacLook? = nil) async throws {
    let name = way.testDescription
    try await withTestApps(TestApps.thirty) { _ in
        try await withHako(japanese, look: look, before: way.prepare) { hako in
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
            // What is where the launcher was, while it is hidden.
            let hidden = FileManager.default.temporaryDirectory.appending(
                path: "hidden-\(way).png")
            let frames: [Frame]
            let hidingAt: Double
            let pictureAt: Double
            let pressedAt: Double
            let whileHidden: Look
            do {
                let started = ContinuousClock.now
                try await pause(.seconds(2))
                hidingAt = Recording.now()
                try await way.hide()
                try await Launcher.waitHidden(
                    hako, "\(name) hides the launcher while it shows typed text")
                try await pause(.seconds(1))
                try Screen.shootAll(to: hidden)
                pictureAt = Recording.now()
                whileHidden = try Look.measure(
                    picture: hidden, left: Int(frame.minX), top: Int(placement.top),
                    width: Int(frame.width))
                try await pause(.seconds(1))
                pressedAt = Recording.now()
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

            let verdict = ReopenVerdict(
                frames, hidingAt: hidingAt, pictureAt: pictureAt, pressedAt: pressedAt,
                whileHidden: whileHidden)
            let problems = verdict.problems(hiddenBy: name)
            if !problems.isEmpty {
                let text =
                    frames.map(String.init(describing:)).joined(separator: "\n") + "\n"
                let file = FileManager.default.temporaryDirectory.appending(
                    path: "frames-\(way).txt")
                try text.write(to: file, atomically: true, encoding: .utf8)
                await attach([file, hidden])
            }
            try check(
                problems.isEmpty,
                problems.joined(separator: "; ")
                    + " (brightness and edges, frame by frame: "
                    + ReopenVerdict.summary(frames) + ")")
            say(
                "ok: the launcher shown again after \(name) has an empty input from its"
                    + " first frame (\(verdict.shownAgain) frames recorded; brightness and edges,"
                    + " frame by frame: \(ReopenVerdict.summary(frames)))")
        }
    }
}
