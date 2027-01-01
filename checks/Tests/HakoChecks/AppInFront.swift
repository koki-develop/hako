import CoreGraphics
import HakoDriver
import Testing

/// Something a person presses while the launcher shows, away from it.
enum ClickAway: String, CaseIterable, CustomTestStringConvertible {
    case window
    case menuBar
    case dockIcon

    var testDescription: String {
        switch self {
        case .window: "the window of the app in front"
        case .menuBar: "the menu bar"
        case .dockIcon: "the Dock icon of the app in front"
        }
    }

    /// Where to press, with TextEdit in front.
    func point(_ hako: Hako) throws -> CGPoint {
        switch self {
        case .window: try besideTheLauncher(hako)
        case .menuBar: Desktop.emptyMenuBar()
        case .dockIcon: try Desktop.dockIcon("TextEdit")
        }
    }
}

/// A click that leaves the app in front as it is.
enum ClickInPlace: String, CaseIterable, CustomTestStringConvertible {
    case menuBar
    case command

    var testDescription: String {
        switch self {
        case .menuBar: "a click on the menu bar"
        case .command: "a Command+click on the window of another app"
        }
    }
}

/// What macOS shows over the work at hand, and the layer it does so on.
enum ShownOver: String, CaseIterable, CustomTestStringConvertible {
    case candidates
    case screenshotTools

    var testDescription: String {
        switch self {
        case .candidates: "the candidates of an input method"
        case .screenshotTools: "the tools of a screenshot, on the layer of the menu bar"
        }
    }

    var level: CGWindowLevelKey {
        switch self {
        case .candidates: .popUpMenuWindow
        case .screenshotTools: .mainMenuWindow
        }
    }
}

extension Checks {
    /// The launcher takes the keyboard and leaves the app a person works in where
    /// it is, in front. Whether that app has the keyboard back is told by where
    /// typed text lands: in the document of TextEdit.
    @Suite struct AppInFront {
        @Test("Escape gives the keyboard back, after typing and after a click in the launcher")
        func escape() async throws {
            try await withHakoOverTextEdit { hako in
                try await showAndType(hako)
                try await escapeAndType("2", hako, holding: "12")
                try await showAndType(hako)
                guard let input = Accessibility.inputFrame(in: hako) else {
                    throw CheckFailure("the launcher has no input to click")
                }
                try await Pointer.click(at: CGPoint(x: input.midX, y: input.midY))
                try await Pointer.park()
                try await escapeAndType("3", hako, holding: "123")
            }
        }

        /// macOS brings Hako to the front when it is opened, so there the keyboard
        /// is Hako's to give back.
        @Test(
            "Escape gives the keyboard back when Hako was opened, and opened again",
            arguments: 1...6)
        func opened(_ round: Int) async throws {
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(start: .opened, before: before) { hako in
                try await Launcher.waitShownOnceOpened(hako, "opening Hako shows the launcher")
                try await escapeAndType("2", hako, holding: "12")
                try hako.openAgain()
                do {
                    try await Launcher.waitShownOnceOpened(
                        hako, "opening Hako again shows the launcher")
                } catch {
                    say("PROBE reopen failed: front \((try? Desktop.frontmostApp()) ?? "?")")
                    try hako.openAgain()
                    try? await Launcher.waitShownOnceOpened(hako, "PROBE opened once more")
                    throw error
                }
                try await escapeAndType("3", hako, holding: "123")
                for turn in 1...4 {
                    try hako.openAgain()
                    try await Launcher.waitShownOnceOpened(hako, "PROBE again \(turn)")
                    try await escapeAndType("", hako, holding: "123")
                }
                try await showAndType(hako)
                try await escapeAndType("4", hako, holding: "1234")
            }
        }

        /// Hako is in front then, and these clicks bring no app there in its place.
        @Test(
            "a click that brings no app to the front gives the keyboard back when Hako was opened",
            arguments: ClickInPlace.allCases)
        func clickWhenOpened(_ click: ClickInPlace) async throws {
            let before = {
                try await TextEdit.typeInEmptyDocument("1")
                try await TextEdit.place(Desktop.usableArea())
            }
            try await withHako(start: .opened, before: before) { hako in
                try await Launcher.waitShownOnceOpened(hako, "opening Hako shows the launcher")
                switch click {
                case .menuBar: try await Pointer.click(at: Desktop.emptyMenuBar())
                case .command: try await Pointer.click(at: besideTheLauncher(hako), .maskCommand)
                }
                try await Launcher.waitHidden(hako, "\(click.testDescription) hides the launcher")
                try await TextEdit.waitInFront(in: hako)
                try await Keyboard.type("2")
                try await TextEdit.wait(
                    toHold: "12", in: hako,
                    "TextEdit has the keyboard back after \(click.testDescription)")
                try await waitStaysHidden(hako)
            }
        }

        @Test("a click away from the launcher hides it", arguments: ClickAway.allCases)
        func clickAway(_ away: ClickAway) async throws {
            try await withHakoOverTextEdit { hako in
                try await TextEdit.place(Desktop.usableArea())
                try await showAndType(hako)
                try await Pointer.click(at: try away.point(hako))
                try await Launcher.waitHidden(
                    hako, "a click on \(away.testDescription) hides the launcher")
                try await Keyboard.type("2")
                try await TextEdit.wait(
                    toHold: "12", in: hako,
                    "TextEdit has the keyboard after a click on \(away.testDescription)")
                try await waitStaysHidden(hako)
            }
        }

        /// The window of an app in front does not take the keyboard from the launcher
        /// when it is clicked, whether or not the app has a Dock icon.
        @Test("a click on the window of an app in front without a Dock icon hides the launcher")
        func agentInFront() async throws {
            try await withHakoOverTextEdit { hako in
                try await showAndType(hako)
                let area = try Desktop.usableArea()
                let launcher = try Launcher.frame(of: hako)
                let frame = CGRect(
                    x: area.midX - 100, y: launcher.maxY + 20, width: 200,
                    height: area.maxY - launcher.maxY - 40)
                let point = CGPoint(x: frame.midX, y: frame.midY)
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher")
                let agent = try AgentWindow(.ordinary, at: frame)
                defer { agent.close() }
                try await wait(for: "the window shows", in: hako) { agent.isShowing() }
                try await Pointer.click(at: point)
                try await wait(for: "a click brings its app to the front", in: hako) {
                    try agent.isInFront()
                }
                try await showAndType(hako)
                try check(try agent.isInFront(), "its app stays in front under the launcher")
                try await Pointer.click(at: point)
                try await Launcher.waitHidden(hako, "a click on the window hides the launcher")
            }
        }

        /// Choosing what macOS shows over the launcher with the pointer, such as a
        /// candidate of an input method, is not leaving the launcher.
        @Test(
            "a click on what macOS shows over the launcher leaves it showing",
            arguments: ShownOver.allCases)
        func overlay(_ shown: ShownOver) async throws {
            try await withHakoOverTextEdit { hako in
                try await TextEdit.place(Desktop.usableArea())
                try await showAndType(hako)
                let point = try besideTheLauncher(hako)
                let overlay = try AgentWindow(
                    .overlay(shown.level),
                    at: CGRect(x: point.x - 60, y: point.y - 15, width: 120, height: 30))
                defer { overlay.close() }
                try await wait(for: "a window shows over the apps", in: hako) {
                    overlay.isShowing()
                }
                try await Pointer.click(at: point)
                try await holds(
                    "a click on \(shown.testDescription) leaves the launcher showing", in: hako,
                    for: .seconds(2)
                ) {
                    Launcher.windows(of: hako).count == 1
                }
                try await Keyboard.type("d")
                try await waitView(hako, "the launcher still has the keyboard") {
                    $0.input == "abcd"
                }
            }
        }

        @Test("the launcher shows over an app in full screen, and gives the keyboard back")
        func fullScreen() async throws {
            try await withHakoOverTextEdit { hako in
                try await TextEdit.setFullScreen(true, in: hako)
                try await showAndType(hako)
                try await holds(
                    "the launcher shows over TextEdit in full screen", in: hako, for: .seconds(2)
                ) {
                    TextEdit.isOnScreen()
                }
                try await escapeAndType("2", hako, holding: "12")
                try await TextEdit.setFullScreen(false, in: hako)
            }
        }

        @Test("Command with W, M, H and Q does nothing in the launcher")
        func windowKeys() async throws {
            try await withHakoOverTextEdit { hako in
                try await showAndType(hako)
                for key in [Key.w, .m, .h, .q] {
                    try await Keyboard.press(key, .maskCommand)
                }
                try await holds(
                    "Command with W, M, H and Q leave the launcher showing", in: hako,
                    for: .seconds(2)
                ) {
                    Launcher.windows(of: hako).count == 1
                }
                try await Keyboard.type("d")
                try await waitView(hako, "the launcher still has the keyboard") {
                    $0.input == "abcd"
                }
                try await escapeAndType("2", hako, holding: "12")
            }
        }
    }
}

/// Shows the launcher and types in it.
private func showAndType(_ hako: Hako) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
    try await Keyboard.type("abc")
    try await waitView(hako, "the launcher has the keyboard") { $0.input == "abc" }
}

/// Hides the launcher with Escape, types, and waits until TextEdit holds that
/// too.
private func escapeAndType(_ text: String, _ hako: Hako, holding: String) async throws {
    try await Keyboard.press(.escape)
    try await Launcher.waitHidden(hako, "Escape hides the launcher")
    try await TextEdit.waitInFront(in: hako)
    try await Keyboard.type(text)
    try await TextEdit.wait(toHold: holding, in: hako, "TextEdit has the keyboard back")
}

/// A point below the launcher, in the window of TextEdit, which fills what the
/// menu bar and the Dock leave of the display.
private func besideTheLauncher(_ hako: Hako) throws -> CGPoint {
    let launcher = try Launcher.frame(of: hako)
    let window = try TextEdit.frame()
    let point = CGPoint(x: launcher.midX, y: (launcher.maxY + window.maxY) / 2)
    try check(
        window.contains(point) && !launcher.contains(point),
        "TextEdit, at \(window), shows below the launcher, at \(launcher)")
    return point
}
