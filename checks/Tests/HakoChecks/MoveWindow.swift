import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// The places a window is moved to, each with its hotkey.
private enum Place: String, CaseIterable {
    case leftHalf, rightHalf, topHalf, bottomHalf, maximized

    /// The name the launcher shows for it.
    var name: String {
        switch self {
        case .leftHalf: "左半分"
        case .rightHalf: "右半分"
        case .topHalf: "上半分"
        case .bottomHalf: "下半分"
        case .maximized: "最大化"
        }
    }

    /// Its row in the launcher, which says its hotkey too while it is selected.
    var row: String { "\(name) ウィンドウ" }
    var selectedRow: String {
        let key =
            switch self {
            case .leftHalf: "左矢印"
            case .rightHalf: "右矢印"
            case .topHalf: "上矢印"
            case .bottomHalf: "下矢印"
            case .maximized: "リターン"
            }
        return "\(row) コントロール オプション \(key)"
    }

    func press() async throws {
        let key: Key =
            switch self {
            case .leftHalf: .left
            case .rightHalf: .right
            case .topHalf: .up
            case .bottomHalf: .down
            case .maximized: .enter
            }
        try await Keyboard.press(key, [.maskControl, .maskAlternate])
    }

    /// The part of the area it is.
    func frame(in area: CGRect) -> CGRect {
        let left = (area.width / 2).rounded(.down)
        let top = (area.height / 2).rounded(.down)
        return switch self {
        case .leftHalf: area.divided(atDistance: left, from: .minXEdge).slice
        case .rightHalf: area.divided(atDistance: left, from: .minXEdge).remainder
        case .topHalf: area.divided(atDistance: top, from: .minYEdge).slice
        case .bottomHalf: area.divided(atDistance: top, from: .minYEdge).remainder
        case .maximized: area
        }
    }
}

extension Checks {
    /// Moving the window of another app with a hotkey and from the search.
    @Suite struct MoveWindow {
        @Test("each hotkey moves the window in front, also from the launcher, which it closes")
        func moves() async throws {
            try await withPermission { hako in
                try await TextEdit.typeInEmptyDocument("1")
                // Each after one that shares no side with it, too.
                let order: [Place] = [
                    .leftHalf, .rightHalf, .bottomHalf, .topHalf, .maximized, .rightHalf,
                    .leftHalf, .bottomHalf, .maximized,
                ]
                for place in order {
                    try await place.press()
                    try await waitTextEdit(at: place, hako, "\(place)")
                }
                // From under the Dock, where the bottom of a window may be.
                let display = CGDisplayBounds(CGMainDisplayID())
                try await TextEdit.place(
                    CGRect(x: 100, y: 60, width: 600, height: display.height - 80))
                try await Place.leftHalf.press()
                try await waitTextEdit(at: .leftHalf, hako, "leftHalf from under the Dock")

                try await Place.maximized.press()
                try await waitTextEdit(at: .maximized, hako, "maximized")
                try await Place.maximized.press()
                try await waitRecord(hako, "moved a window: Before")
                try await waitTextEdit(at: .maximized, hako, "maximized again")

                try await showLauncher(hako)
                try await Place.leftHalf.press()
                try await Launcher.waitHidden(hako, "the hotkey hides the launcher")
                try await waitTextEdit(at: .leftHalf, hako, "leftHalf over the launcher")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard")

                try hako.openAgain()
                try await Launcher.waitShownOnceOpened(hako, "opening Hako shows the launcher")
                try await Place.topHalf.press()
                try await Launcher.waitHidden(hako, "the hotkey hides the launcher again")
                try await waitTextEdit(at: .topHalf, hako, "topHalf over a Hako in front")
            }
        }

        @Test(
            "a window that does not get that small keeps to the side it was sent to",
            arguments: 1...6)
        func least(_ round: Int) async throws {
            let least = CGSize(
                width: (try Desktop.usableArea().width * 0.6).rounded(), height: 300)
            try await withPermission { hako in
                let app = try OneWindowApp(least: least)
                defer { app.quit() }
                try await app.waitInFront()
                try await waitDock(hako)
                for (round, place) in [Place.rightHalf, .leftHalf].enumerated() {
                    let wanted = { (area: CGRect) in
                        CGRect(
                            x: place == .leftHalf ? area.minX : area.maxX - least.width,
                            y: area.minY, width: least.width, height: area.height)
                    }
                    try await place.press()
                    try await waitRecord(hako, "moved a window: Now", count: round + 1)
                    try await waitWindow(of: app, at: wanted, hako, "\(place)")
                    // It is left alone, and not moved to where it cannot be and back.
                    try await place.press()
                    try await waitRecord(hako, "moved a window: Before", count: round + 1)
                    try await waitWindow(of: app, at: wanted, hako, "\(place) again")
                }
            }
        }

        @Test("a window of one size goes to its side, and is not moved to fill the display")
        func fixed() async throws {
            try await withPermission { hako in
                let app = try OneWindowApp(fixed: true)
                defer { app.quit() }
                try await app.waitInFront()
                let size = try app.frame().size
                try await Place.rightHalf.press()
                let wanted = { (area: CGRect) in
                    CGRect(
                        x: area.maxX - size.width,
                        y: area.minY + ((area.height - size.height) / 2).rounded(.down),
                        width: size.width, height: size.height)
                }
                try await waitWindow(of: app, at: wanted, hako, "rightHalf")
                try await Place.maximized.press()
                try await waitRecord(hako, "a window was not moved: FixedSize")
                try await waitWindow(of: app, at: wanted, hako, "maximized")
            }
        }

        @Test("full screen, a sheet and the settings of Hako are left as they are")
        func leaves() async throws {
            try await withPermission { hako in
                try await TextEdit.typeInEmptyDocument("1")
                try await TextEdit.setFullScreen(true, in: hako)
                try await Place.leftHalf.press()
                try await waitRecord(hako, "a window was not moved: FullScreen")
                try await TextEdit.setFullScreen(false, in: hako)

                let app = try OneWindowApp(sheet: true)
                defer { app.quit() }
                try await app.waitInFront()
                let before = try app.frame()
                try await Place.leftHalf.press()
                try await waitRecord(hako, "a window was not moved: NotAWindow")
                try check(try app.frame() == before, "the window under the sheet moved")

                try await WayIn.menuBar.open(hako)
                let settings = try SettingsWindow.frame(of: hako)
                try await Place.leftHalf.press()
                try await waitRecord(hako, "a window was not moved: BehindHako")
                try check(
                    try SettingsWindow.isInFront(hako)
                        && SettingsWindow.frame(of: hako) == settings,
                    "the settings are not as they were")
            }
        }

        @Test("without the permission its window opens, and the first press after only closes it")
        func permission() async throws {
            try await withPermission(given: false) { hako in
                try await TextEdit.typeInEmptyDocument("1")
                let before = try TextEdit.frame()
                try await Place.leftHalf.press()
                try await PermissionsWindow.waitInFront(hako, "the hotkey shows the permissions")
                try check(PermissionsWindow.switches(of: hako) == [false], "one is asked for")
                try await PermissionsWindow.giveControl(hako)
                try await Place.leftHalf.press()
                try await PermissionsWindow.waitClosed(hako, "the hotkey is pressed over them")
                try await TextEdit.waitInFront(in: hako)
                try check(try TextEdit.frame() == before, "the window moved unseen")
                try await Place.leftHalf.press()
                try await waitTextEdit(at: .leftHalf, hako, "leftHalf")
            }
        }

        @Test("each place found in the search moves the window, and the ones used come first")
        func searched() async throws {
            try await withPermission { hako in
                try await TextEdit.typeInEmptyDocument("1")
                for place in Place.allCases {
                    try await find(place, hako)
                    // The rest of a long press would go to TextEdit.
                    try await Keyboard.chord(.enter, [], repeats: 5)
                    try await Launcher.waitHidden(hako, "Enter hides the launcher")
                    try await waitTextEdit(at: place, hako, "\(place)")
                }
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard")

                try await showLauncher(hako)
                try await waitView(hako, "the ones used come first while nothing is typed") {
                    view in
                    let first = Place.allCases.first { $0.selectedRow == view.selected }
                    let rows = Place.allCases.map { $0 == first ? $0.selectedRow : $0.row }
                    return view.input == "" && view.first == view.selected
                        && Set(view.names.prefix(5)) == Set(rows)
                }
            }
        }

        @Test(
            "without the permission, one found in the search leads to it, and closes it once given")
        func searchedWithoutPermission() async throws {
            try await withPermission(given: false) { hako in
                try await TextEdit.typeInEmptyDocument("1")
                let before = try TextEdit.frame()
                try await find(.leftHalf, hako, says: " 権限が必要")
                // The rest of a long press would go to TextEdit.
                try await Keyboard.chord(.enter, [], repeats: 5)
                try await PermissionsWindow.waitInFront(hako, "Enter shows the permissions")
                try check(PermissionsWindow.switches(of: hako) == [false], "one is asked for")
                try await PermissionsWindow.giveControl(hako)
                try await find(.leftHalf, hako)
                try await Keyboard.press(.enter)
                try await PermissionsWindow.waitClosed(hako, "one is chosen over them")
                try await TextEdit.waitInFront(in: hako)
                try check(try TextEdit.frame() == before, "the window moved unseen")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "nothing else was typed")
            }
        }

        @Test("another hotkey chosen in the settings moves the window, and the first no longer")
        func chosen() async throws {
            let pressed = Pressed.controlOptionK
            try await withPermission { hako in
                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.show(.windows, in: hako)
                try await startChoosing(hako, of: .rightHalf)
                try await pressed.press()
                try await waitHotkey(pressed.name, hako, of: .rightHalf)
                try await TextEdit.typeInEmptyDocument("1")
                try await pressed.press()
                try await waitTextEdit(at: .rightHalf, hako, "the hotkey that was chosen")
                try await Place.maximized.press()
                try await waitTextEdit(at: .maximized, hako, "maximized")
                try await Place.rightHalf.press()
                try await holds("the first hotkey does nothing", in: hako, for: .seconds(1)) {
                    isNear(try TextEdit.frame(), try Desktop.usableArea())
                }
            }
        }
    }
}

/// Starts Hako in the background, opened as it has to be for the permission to count.
private func withPermission(given: Bool = true, _ body: (Hako) async throws -> Void) async throws {
    if given { try Permission.control.give() } else { try Permission.control.forget() }
    defer { try? Permission.control.forget() }
    try await withHako(japanese + ["--login"], start: .opened) { hako in
        try await Record.wait(
            for: "Hako listens for its hotkeys", in: hako, lines: "registered the global hotkeys")
        try await body(hako)
    }
}

/// Types the name of the place in the launcher, which lists it first.
private func find(_ place: Place, _ hako: Hako, says: String = "") async throws {
    try await showLauncher(hako)
    try await Keyboard.paste(place.name, into: hako)
    try await waitView(hako, "\(place) is the first one") {
        $0.input == place.name && $0.selected == "\(place.selectedRow)\(says)"
    }
}

/// Waits until the Dock has made room for the apps that joined it.
private func waitDock(_ hako: Hako) async throws {
    var before = CGRect.null
    try await wait(for: "the Dock stays as it is", in: hako, every: .seconds(1)) {
        let now = try Desktop.usableArea()
        defer { before = now }
        return now == before
    }
}

/// How far a window may be from where it was sent. macOS and the apps round it, and the
/// Dock can get lower, as apps join it, after the window was moved.
private func isNear(_ frame: CGRect?, _ other: CGRect) -> Bool {
    guard let frame else { return false }
    return abs(frame.minX - other.minX) <= 1 && abs(frame.minY - other.minY) <= 4
        && abs(frame.width - other.width) <= 1 && abs(frame.height - other.height) <= 4
}

private func waitTextEdit(at place: Place, _ hako: Hako, _ what: String) async throws {
    try await waitFrame(try TextEdit.frame(), at: place.frame, hako, "\(what) moves TextEdit")
}

private func waitWindow(
    of app: OneWindowApp, at wanted: (CGRect) -> CGRect, _ hako: Hako, _ what: String
) async throws {
    try await waitFrame(try app.frame(), at: wanted, hako, "\(what) moves the window")
}

/// Waits until the frame is the one wanted in what the Dock leaves then.
private func waitFrame(
    _ frame: @autoclosure () throws -> CGRect, at wanted: (CGRect) -> CGRect, _ hako: Hako,
    _ what: String
) async throws {
    var seen = "nothing"
    try await wait(for: what, in: hako, seen: seen) {
        guard let area = try? Desktop.usableArea() else { return false }
        let (at, goal) = (try? frame(), wanted(area))
        seen = "it is at \(at ?? .null), and is to be at \(goal)"
        return isNear(at, goal)
    }
}

private func waitRecord(_ hako: Hako, _ line: String, count: Int = 1) async throws {
    try await Record.wait(
        for: "the record says \"\(line)\"", in: hako, lines: line, count: count)
}
