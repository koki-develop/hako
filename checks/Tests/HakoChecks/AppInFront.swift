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
        @Test("Escape gives the keyboard back when Hako was opened, and opened again")
        func opened() async throws {
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(start: .opened, before: before) { hako in
                try await Launcher.waitShown(hako, "opening Hako shows the launcher")
                try await escapeAndType("2", hako, holding: "12")
                try hako.openAgain()
                try await Launcher.waitShown(hako, "opening Hako again shows the launcher")
                try await escapeAndType("3", hako, holding: "123")
                try await showAndType(hako)
                try await escapeAndType("4", hako, holding: "1234")
            }
        }

        @Test("a click away from the launcher hides it", arguments: ClickAway.allCases)
        func clickAway(_ away: ClickAway) async throws {
            try await withHakoOverTextEdit { hako in
                try TextEdit.place(try await Desktop.usableArea())
                try await showAndType(hako)
                try await Pointer.click(at: try away.point(hako))
                try await Launcher.waitHidden(
                    hako, "a click on \(away.testDescription) hides the launcher")
                try await Keyboard.type("2")
                try await TextEdit.wait(
                    toHold: "12", in: hako,
                    "TextEdit has the keyboard after a click on \(away.testDescription)")
            }
        }

        /// An input method shows its candidates in a window of its own, and
        /// choosing one with the pointer is not leaving the launcher.
        @Test("a click on what macOS shows over the launcher leaves it showing")
        func overlay() async throws {
            try await withHakoOverTextEdit { hako in
                try TextEdit.place(try await Desktop.usableArea())
                try await showAndType(hako)
                let point = try besideTheLauncher(hako)
                let overlay = try Overlay(
                    at: CGRect(x: point.x - 60, y: point.y - 15, width: 120, height: 30))
                defer { overlay.close() }
                try await wait(for: "a window shows over the apps", in: hako) {
                    overlay.isShowing()
                }
                try await Pointer.click(at: point)
                try await holds(
                    "a click on a window over the apps leaves the launcher showing", in: hako,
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
                try check(
                    TextEdit.isOnScreen(), "the launcher shows over TextEdit in full screen")
                try await escapeAndType("2", hako, holding: "12")
                try await TextEdit.setFullScreen(false, in: hako)
            }
        }

        @Test("Command+W and Command+M do nothing in the launcher")
        func windowKeys() async throws {
            try await withHakoOverTextEdit { hako in
                try await showAndType(hako)
                try await Keyboard.press(.w, .maskCommand)
                try await Keyboard.press(.m, .maskCommand)
                try await holds(
                    "Command+W and Command+M leave the launcher showing", in: hako,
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

/// Starts Hako as at login, without the launcher, and once it listens for
/// Option+Space, opens a document in TextEdit that holds "1".
private func withHakoOverTextEdit(_ body: (Hako) async throws -> Void) async throws {
    try await withHako(["--login"]) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        try await TextEdit.typeInEmptyDocument("1")
        try await body(hako)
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
    try await Keyboard.type(text)
    try await TextEdit.wait(toHold: holding, in: hako, "TextEdit has the keyboard back")
}

/// A point below the launcher, in the window of TextEdit, which fills what the
/// menu bar and the Dock leave of the display.
private func besideTheLauncher(_ hako: Hako) throws -> CGPoint {
    guard let launcher = Launcher.window(of: hako)?.frame else {
        throw CheckFailure("the launcher is not showing to click beside it")
    }
    let window = try TextEdit.frame()
    let point = CGPoint(x: launcher.midX, y: (launcher.maxY + window.maxY) / 2)
    try check(
        window.contains(point) && !launcher.contains(point),
        "TextEdit, at \(window), shows below the launcher, at \(launcher)")
    return point
}
