import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// What the field says while it waits for keys.
let waiting = "キーを入力"

/// What the record says each time the hotkey is pressed.
let hotkeyPressed = "the hotkey of the launcher was pressed"

/// Keys a person presses to choose the hotkey, and what Hako has VoiceOver say of them.
struct Pressed: CustomTestStringConvertible {
    let key: Key
    let held: CGEventFlags
    let name: String

    var testDescription: String { name }

    static let controlOptionK = Pressed(
        key: .k, held: [.maskControl, .maskAlternate], name: "コントロール オプション K")
    static let optionSpace = Pressed(key: .space, held: .maskAlternate, name: "オプション スペース")
    static let commandSpace = Pressed(key: .space, held: .maskCommand, name: "コマンド スペース")
    /// A shortcut of macOS: brings the next window of the app to the front, so
    /// with one nothing.
    static let nextWindow = Pressed(key: .backtick, held: .maskCommand, name: "コマンド バッククォート")
    /// The first hotkey of the clipboard history.
    static let shiftCommandV = Pressed(
        key: .v, held: [.maskShift, .maskCommand], name: "シフト コマンド V")
    static let commandW = Pressed(key: .w, held: .maskCommand, name: "コマンド W")
    static let commandQ = Pressed(key: .q, held: .maskCommand, name: "コマンド Q")
    static let f5 = Pressed(key: .f5, held: [], name: "F5")

    func press() async throws {
        try await Keyboard.chord(key, held)
    }

    /// Holds them for a second, as a slow finger does.
    func hold() async throws {
        try await Keyboard.chord(key, held, repeats: 25)
    }
}

/// How a person leaves the hotkey as it is.
enum Leaving: String, CaseIterable, CustomTestStringConvertible {
    case escape
    case tab
    case clickBeside
    case otherCategory
    case otherApp
    case switchApps
    case close
    case sameHotkey

    var testDescription: String {
        switch self {
        case .escape: "Escape"
        case .tab: "Tab"
        case .clickBeside: "a click beside it"
        case .otherCategory: "another category"
        case .otherApp: "another app coming forward"
        case .switchApps: "Command+Tab"
        case .close: "closing the window"
        case .sameHotkey: "the hotkey itself, held"
        }
    }

    func leave(_ hako: Hako) async throws {
        switch self {
        case .escape: try await Keyboard.press(.escape)
        case .tab: try await Keyboard.press(.tab)
        case .clickBeside:
            // The name of the category, which the window is dragged by.
            let title = try SettingsWindow.textFrame("一般", in: hako)
            try await Pointer.click(at: CGPoint(x: title.midX, y: title.midY))
        case .otherCategory: try await SettingsWindow.show(.apps, in: hako)
        case .otherApp: try TextEdit.activate()
        case .switchApps: try await Keyboard.chord(.tab, .maskCommand)
        case .close: try SettingsWindow.close(hako)
        case .sameHotkey: try await Pressed.optionSpace.hold()
        }
    }
}

extension Checks {
    /// Choosing the hotkey of the launcher in the settings.
    @Suite struct Hotkey {
        @Test("the keys pressed open the launcher, also after Hako starts again")
        func changes() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await choose(.controlOptionK, hold: true, hako)
                try await checkOnly(.controlOptionK, opens: hako, and: .optionSpace)
            }
            try await withHako(["--login"] + japanese, remembering: true) { hako in
                try await Record.wait(
                    for: "Hako listens again", in: hako, lines: "registered the global hotkeys")
                try await checkOnly(.controlOptionK, opens: hako, and: .optionSpace)
                try await WayIn.menuBar.open(hako)
                try check(
                    SettingsWindow.hotkey(in: hako) == Pressed.controlOptionK.name,
                    "the settings show the hotkey that was chosen")
            }
        }

        @Test(
            "a key that does something in the window becomes the hotkey instead",
            arguments: [Pressed.commandW, .commandQ, .f5, .nextWindow])
        func becomes(_ pressed: Pressed) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await choose(pressed, hako)
                try check(SettingsWindow.isInFront(hako), "the settings are still in front")
                try await checkOnly(pressed, opens: hako, and: .optionSpace)
            }
        }

        @Test(
            "Command+Space becomes the hotkey, held or not, though Spotlight opens too",
            arguments: [false, true])
        func besideSpotlight(held: Bool) async throws {
            let pressed = Pressed.commandSpace
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await startChoosing(hako)
                let before = try Record.count(hotkeyPressed)
                try await (held ? pressed.hold() : pressed.press())
                try await wait(
                    for: "Command+Space opens Spotlight", in: hako,
                    seen: Evidence.onScreenWindows()
                ) {
                    SystemShortcuts.spotlightShows()
                }
                try await holds(
                    "the launcher does not open as the hotkey is chosen", in: hako,
                    for: .seconds(1)
                ) {
                    try Launcher.windows(of: hako).isEmpty
                        && Record.count(hotkeyPressed) == before
                }
                try await closeSpotlight(hako)
                try await waitHotkey(pressed.name, hako)

                try await pressed.press()
                try await Record.wait(
                    for: "Command+Space is the hotkey", in: hako, lines: hotkeyPressed,
                    count: before + 1)
                try await pause(.seconds(1), while: "both open")
                say(
                    "a second after Command+Space, the launcher"
                        + " \(Launcher.windows(of: hako).isEmpty ? "does not show" : "shows"),"
                        + " and Spotlight"
                        + " \(SystemShortcuts.spotlightShows() ? "shows" : "does not")")
                try check(
                    Record.count(hotkeyPressed) == before + 1,
                    "Command+Space is told of once")
                try check(
                    Record.count("failed to (un)?register") == 0,
                    "macOS gives and takes back each hotkey")
            }
            // The launcher had the keyboard, so Escape would not close it.
            try await SystemShortcuts.quitSpotlight()
            try await withHako(["--login"] + japanese, remembering: true) { hako in
                try await WayIn.menuBar.open(hako)
                try await waitHotkey(pressed.name, hako)
            }
        }

        @Test("left as it is, it works as before", arguments: Leaving.allCases)
        func leaves(_ way: Leaving) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await startChoosing(hako)
                try await way.leave(hako)
                if way == .close {
                    try await SettingsWindow.waitClosed(hako, "the settings are closed")
                } else {
                    if way == .otherCategory {
                        try await SettingsWindow.show(.general, in: hako)
                    }
                    try await waitHotkey(Pressed.optionSpace.name, hako)
                }
                try await holds("the launcher does not open", in: hako, for: .seconds(1)) {
                    Launcher.windows(of: hako).isEmpty
                }
                if way == .tab {
                    // It is the last of the page, and macOS says what comes then.
                    let focused = SettingsWindow.focused(in: hako)
                    try check(
                        !focused.hasPrefix(SettingsWindow.Hotkey.launcher.rawValue),
                        "Tab goes on from the hotkey, to \(focused)")
                }
                try await checkOpens(.optionSpace, hako)
            }
        }

        @Test("keys that type, that macOS keeps or that another app has leave it waiting")
        func waits() async throws {
            let other = try OtherHotkey(.k, control: true, option: true, command: true)
            defer { other.remove() }
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await startChoosing(hako)
                try await Keyboard.press(.n)
                try await Keyboard.chord(.n, .maskShift)
                // They remove a hotkey and take one, but not here: the launcher
                // always has one, and no keys that are in use were pressed.
                try await Keyboard.press(.delete)
                try await Keyboard.press(.enter)
                try await Keyboard.chord(.k, [.maskControl, .maskAlternate, .maskCommand])
                try await holds("the hotkey still waits for keys", in: hako, for: .seconds(2)) {
                    SettingsWindow.hotkey(in: hako) == waiting
                }

                try await Keyboard.chord(.up, .maskControl)
                try await wait(
                    for: "Control+Up shows Mission Control", in: hako,
                    seen: Evidence.onScreenWindows()
                ) {
                    SystemShortcuts.missionControlShows()
                }
                try await waitMissionControl()
                try await Keyboard.chord(.up, .maskControl)
                try await wait(
                    for: "Control+Up hides Mission Control", in: hako,
                    seen: Evidence.onScreenWindows()
                ) {
                    !SystemShortcuts.missionControlShows()
                }
                try await waitMissionControl()
                say("after Mission Control: \(SettingsWindow.hotkey(in: hako) ?? "none")")
                // Mission Control may have taken the keyboard, which ends it too.
                // Escape ends it otherwise.
                try check(
                    [waiting, Pressed.optionSpace.name].contains(SettingsWindow.hotkey(in: hako)),
                    "the hotkey changed with a key that macOS keeps:"
                        + " \(SettingsWindow.hotkey(in: hako) as Any)")
                try await Keyboard.press(.escape)
                try await waitHotkey(Pressed.optionSpace.name, hako)
                try await checkOpens(.optionSpace, hako)
            }
        }

        @Test("keys that are in use are said, and taken with Enter, also after Hako starts again")
        func takes() async throws {
            let pressed = Pressed.shiftCommandV
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await startChoosing(hako)
                try await pressed.press()
                try await wait(for: "the settings say what has the keys", in: hako) {
                    (try? SettingsWindow.textFrame("シフト コマンド V はクリップボード履歴で使用中", in: hako)) != nil
                }
                try check(
                    SettingsWindow.hotkey(in: hako) == waiting, "the hotkey still waits for keys")
                try await Keyboard.press(.enter)
                try await waitHotkey(pressed.name, hako)
                try await SettingsWindow.show(.clipboardHistory, in: hako)
                try await waitHotkey("なし", hako, of: .clipboardHistory)
                try await checkOnly(pressed, opens: hako, and: .optionSpace)
            }
            try await withHako(["--login"] + japanese, remembering: true) { hako in
                try await WayIn.menuBar.open(hako)
                try await waitHotkey(pressed.name, hako)
                try await SettingsWindow.show(.clipboardHistory, in: hako)
                try await waitHotkey("なし", hako, of: .clipboardHistory)
                try await checkOnly(pressed, opens: hako, and: .optionSpace)
            }
        }

        @Test("Command+Space opens the launcher alone once Spotlight does not have it")
        func turnedOff() async throws {
            var failure: (any Error)?
            do {
                try await SystemShortcuts.setSpotlight(false)
                try await withHakoOverTextEdit(japanese) { hako in
                    try await choose(.commandSpace, hako)
                    try await checkOnly(.commandSpace, opens: hako, and: .optionSpace)
                }
            } catch {
                failure = error
            }
            do {
                try await SystemShortcuts.setSpotlight(true)
            } catch {
                failure = failure ?? error
            }
            if let failure { throw failure }
        }
    }
}

/// Clicks the hotkey, and waits until it says that it waits for keys.
func startChoosing(_ hako: Hako, of hotkey: SettingsWindow.Hotkey = .launcher) async throws {
    try await SettingsWindow.pressHotkey(hotkey, in: hako)
    try await waitChoosing(hako, of: hotkey)
}

/// Waits until the hotkey says that it waits for keys.
func waitChoosing(_ hako: Hako, of hotkey: SettingsWindow.Hotkey = .launcher) async throws {
    try await waitHotkey(waiting, hako, of: hotkey)
}

/// Waits until the settings show the hotkey as `name`.
func waitHotkey(
    _ name: String, _ hako: Hako, of hotkey: SettingsWindow.Hotkey = .launcher
) async throws {
    try await wait(
        for: "\(hotkey.rawValue) says \"\(name)\"", in: hako,
        seen: "\(SettingsWindow.hotkey(hotkey, in: hako) as Any)"
    ) {
        SettingsWindow.hotkey(hotkey, in: hako) == name
    }
}

/// Mission Control moves every window as it shows and hides, and macOS does not
/// say when it is done.
private func waitMissionControl() async throws {
    try await pause(.seconds(1), while: "Mission Control moves the windows")
}

func closeSpotlight(_ hako: Hako) async throws {
    // Nothing says when Spotlight, which shows, has the keyboard as well.
    try await pause(.seconds(1), while: "Spotlight takes the keyboard")
    try await Keyboard.press(.escape)
    try await wait(for: "Escape closes Spotlight", in: hako) {
        !SystemShortcuts.spotlightShows()
    }
}

/// Opens the settings and has the keys become the hotkey.
private func choose(_ pressed: Pressed, hold: Bool = false, _ hako: Hako) async throws {
    try await WayIn.launcherShortcut.open(hako)
    try await startChoosing(hako)
    try await (hold ? pressed.hold() : pressed.press())
    try await waitHotkey(pressed.name, hako)
    try await holds(
        "the launcher does not open as the hotkey is chosen", in: hako, for: .seconds(1)
    ) {
        Launcher.windows(of: hako).isEmpty
    }
}

func checkOpens(_ pressed: Pressed, _ hako: Hako) async throws {
    try await pressed.press()
    try await Launcher.waitShown(hako, "\(pressed.name) shows the launcher")
    // The history shows in the same window.
    try await waitView(hako, "it is the launcher") { $0.placeholder == "検索" }
    try await pressed.press()
    try await Launcher.waitHidden(hako, "\(pressed.name) hides the launcher")
}

private func checkOnly(_ pressed: Pressed, opens hako: Hako, and former: Pressed) async throws {
    try await checkOpens(pressed, hako)
    try await former.press()
    try await holds(
        "\(former.name) no longer shows the launcher", in: hako, for: .seconds(2)
    ) {
        Launcher.windows(of: hako).isEmpty
    }
}
