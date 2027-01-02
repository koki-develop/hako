import CoreGraphics
import Foundation
import HakoDriver
import Testing

/// How a person opens the settings.
enum WayIn: String, CaseIterable, CustomTestStringConvertible {
    case menuBar
    case menuBarOverLauncher
    case launcherItem
    case launcherShortcut

    var testDescription: String {
        switch self {
        case .menuBar: "設定… in the menu bar"
        case .menuBarOverLauncher: "設定… in the menu bar while the launcher shows"
        case .launcherItem: "設定 in the launcher"
        case .launcherShortcut: "Command+comma in the launcher"
        }
    }

    /// With `readable` false, the launcher is typed in without reading it.
    func open(_ hako: Hako, readable: Bool = true) async throws {
        switch self {
        case .menuBar:
            try await MenuBar.choose("設定…", in: hako)
        case .menuBarOverLauncher:
            try await showLauncher(hako)
            try await MenuBar.choose("設定…", in: hako)
        case .launcherItem:
            try await showLauncher(hako)
            try await Keyboard.type("hako")
            if readable {
                try await waitView(hako, "the launcher finds the settings") {
                    $0.input == "hako" && $0.selected == "設定 Hako"
                }
            } else {
                try await pause(.seconds(1), while: "the launcher finds the settings")
            }
            try await Keyboard.press(.enter)
        case .launcherShortcut:
            try await showLauncher(hako)
            try await Keyboard.press(.comma, .maskCommand)
        }
        try await SettingsWindow.waitInFront(
            hako, "\(testDescription) shows the settings in front, with the keyboard")
        try await Launcher.waitHidden(hako, "the launcher is hidden for the settings")
    }
}

/// Where the settings are when they are asked for again.
enum WayOut: String, CaseIterable, CustomTestStringConvertible {
    case behind
    case hidden
    case fullScreen

    var testDescription: String {
        switch self {
        case .behind: "behind another app"
        case .hidden: "hidden with Command+H"
        case .fullScreen: "in another space than an app in full screen"
        }
    }

    /// The ways in from there: an app in full screen covers the menu bar.
    var ways: [WayIn] {
        self == .fullScreen
            ? [.launcherShortcut] : [.menuBar, .launcherItem, .launcherShortcut]
    }

    /// Leaves the settings for TextEdit, which has the keyboard then.
    func leave(_ hako: Hako) async throws {
        switch self {
        case .behind:
            try TextEdit.activate()
        case .fullScreen:
            try TextEdit.activate()
            try await waitSlide()
        case .hidden:
            try await Keyboard.press(.h, .maskCommand)
            try await wait(
                for: "Command+H hides the settings", in: hako, seen: Evidence.onScreenWindows()
            ) {
                SettingsWindow.windows(of: hako).isEmpty
            }
        }
        try await typeInTextEdit("x", hako)
    }
}

extension Checks {
    /// The window of the settings: opening it, what it does with the keys, the
    /// switch for starting Hako at login, and how it looks.
    @Suite struct Settings {
        /// What the record has of a click on the item in the menu bar, up to the window
        /// it shows. The first line that is missing tells where such a click was lost.
        private static let fromTheMenuBar = [
            "macOS runs the item chosen in a menu",
            "an item of a menu was chosen: settings",
            "the window of settings is asked for",
            "made the window of settings",
            "showed the window of settings",
        ]

        @Test(
            "every way in shows the settings, and Command+W closes them", arguments: WayIn.allCases)
        func opens(_ way: WayIn) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await way.open(hako)
                let display = CGDisplayBounds(CGMainDisplayID())
                let frame = try SettingsWindow.frame(of: hako)
                try check(
                    abs(frame.midX - display.midX) <= 1 && abs(frame.midY - display.midY) <= 1,
                    "the settings, at \(frame), are in the middle of the display, \(display)")
                try await wait(for: "Hako is in the Dock", in: hako) { isInDock() }
                if way == .menuBar {
                    for line in Self.fromTheMenuBar {
                        try await Record.wait(
                            for: "the record says \(line)", in: hako, lines: line)
                    }
                }
                let letGo = "the page of settings is no longer kept running"
                try await Record.wait(
                    for: "the page of the settings is let go", in: hako, lines: letGo)
                try check(
                    try Record.lines(after: "showed the window of settings")
                        .contains { $0.contains(letGo) },
                    "the page of the settings is let go once they are seen")
                try await holds(
                    "the settings stay, without the launcher", in: hako, for: .seconds(1)
                ) {
                    SettingsWindow.isInFront(hako) && Launcher.windows(of: hako).isEmpty
                }

                try await Keyboard.press(.w, .maskCommand)
                try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
                try await wait(for: "Hako is no longer in the Dock", in: hako) { !isInDock() }
                try await typeInTextEdit("2", hako)
            }
        }

        @Test("asked for again, the one window comes forward", arguments: WayOut.allCases)
        func comesForward(_ from: WayOut) async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                if from == .fullScreen {
                    try await TextEdit.setFullScreen(true, in: hako)
                }
                try await WayIn.launcherShortcut.open(hako)
                let window = SettingsWindow.windows(of: hako).first?.id
                for way in from.ways {
                    try await from.leave(hako)
                    // Assistive technology reads no window of a hidden app, the
                    // launcher's among them.
                    try await way.open(hako, readable: from != .hidden)
                }
                try await from.leave(hako)
                try hako.openAgain()
                try await SettingsWindow.waitInFront(
                    hako, "opening Hako again brings the settings forward")
                try await holds(
                    "opening Hako again shows the settings without the launcher", in: hako,
                    for: .seconds(1)
                ) {
                    Launcher.windows(of: hako).isEmpty
                }
                try check(
                    SettingsWindow.windows(of: hako).first?.id == window,
                    "the settings are in another window than before")

                try await Keyboard.press(.w, .maskCommand)
                try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
                if from == .fullScreen {
                    try await waitSlide()
                }
                try await typeInTextEdit("y", hako)
                if from == .fullScreen {
                    try await TextEdit.setFullScreen(false, in: hako)
                }
            }
        }

        /// macOS brings Hako to the front when it is opened, before it has a window.
        @Test("Command+H gives the keyboard back when the settings were opened in front")
        func hiddenWhenOpened() async throws {
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(japanese, start: .opened, before: before) { hako in
                try await Launcher.waitShownOnceOpened(hako, "opening Hako shows the launcher")
                try await Keyboard.press(.comma, .maskCommand)
                try await SettingsWindow.waitInFront(
                    hako, "Command+comma shows the settings in front, with the keyboard")
                try await WayOut.hidden.leave(hako)
            }
        }

        @Test("the switch has macOS start Hako at login, and no longer")
        func launchAtLogin() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.menuBar.open(hako)
                try check(
                    try !SettingsWindow.shownLaunchAtLogin(in: hako),
                    "Hako is started at login before the switch is pressed")
                for on in [true, false] {
                    try await SettingsWindow.pressLaunchAtLogin(in: hako)
                    try await waitLaunchAtLogin(on, hako, "the switch is pressed")
                    try await Keyboard.press(.w, .maskCommand)
                    try await SettingsWindow.waitClosed(hako, "Command+W closes the settings")
                    try await WayIn.menuBar.open(hako)
                    try await waitLaunchAtLogin(on, hako, "the settings are opened again")
                }
            }
        }

        @Test(
            "the switch, the hotkeys and the categories are reached and pressed with the keyboard alone"
        )
        func keyboardAlone() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await waitFocused("Hako の設定", hako, "the settings show")
                let categories = ["一般", "アプリ", "クリップボード履歴", "絵文字と記号", "ウィンドウ", "翻訳"]
                for name in categories + ["GitHub", "ログイン時に起動"] {
                    try await Keyboard.press(.tab)
                    try await waitFocused(name, hako, "Tab is pressed")
                }
                try await Keyboard.press(.space)
                try await waitLaunchAtLogin(true, hako, "Space is pressed on the switch")
                try await Keyboard.press(.space)
                try await waitLaunchAtLogin(false, hako, "Space is pressed on it again")

                try await Keyboard.press(.tab)
                try await waitFocused("ランチャーを開く オプション スペース", hako, "Tab is pressed")
                try await Keyboard.press(.space)
                try await waitChoosing(hako)
                try await Pressed.controlOptionK.press()
                try await waitHotkey(Pressed.controlOptionK.name, hako)

                for name in ["AI 機能", "ログ Finder に表示"] {
                    try await Keyboard.press(.tab)
                    try await waitFocused(name, hako, "Tab is pressed")
                }
                for name in [
                    "AI 機能", "ランチャーを開く \(Pressed.controlOptionK.name)", "ログイン時に起動", "GitHub",
                    "翻訳", "ウィンドウ", "絵文字と記号", "クリップボード履歴",
                ] {
                    try await Keyboard.press(.tab, .maskShift)
                    try await waitFocused(name, hako, "Shift+Tab is pressed")
                }
                try await Keyboard.press(.space)
                try await SettingsWindow.waitShown(
                    .clipboardHistory, hako, "Space is pressed on it")
                for name in ["絵文字と記号", "ウィンドウ", "翻訳", "GitHub"] {
                    try await Keyboard.press(.tab)
                    try await waitFocused(name, hako, "Tab is pressed")
                }
                try await Keyboard.press(.tab)
                try await wait(
                    for: "Tab goes on to how long the history is kept", in: hako,
                    seen: "it is on \(SettingsWindow.focused(in: hako))"
                ) {
                    SettingsWindow.isOnPeriod(in: hako)
                }
                try await Keyboard.press(.tab)
                try await waitFocused("履歴を開く シフト コマンド V", hako, "Tab is pressed")
                try await Keyboard.press(.tab)
                try await waitFocused(
                    SettingsWindow.removesHotkey, hako, "Tab is pressed")
                try await Keyboard.press(.space)
                try await waitFocused("履歴を開く なし", hako, "Space is pressed on it")
                try await Keyboard.press(.space)
                try await waitChoosing(hako, of: .clipboardHistory)
                try await Pressed.shiftCommandV.press()
                try await waitHotkey(
                    Pressed.shiftCommandV.name, hako, of: .clipboardHistory)
                try await Keyboard.press(.space)
                try await waitChoosing(hako, of: .clipboardHistory)
                try await Keyboard.press(.delete)
                try await waitHotkey("なし", hako, of: .clipboardHistory)
            }
        }

        @Test("Command+M, Escape and Command+comma leave the settings, and Command+Q quits Hako")
        func keys() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await Keyboard.press(.m, .maskCommand)
                try await Keyboard.press(.escape)
                try await Keyboard.press(.comma, .maskCommand)
                try await holds(
                    "Command+M, Escape and Command+comma leave the settings in front", in: hako,
                    for: .seconds(2)
                ) {
                    SettingsWindow.isInFront(hako)
                }
                try await Keyboard.press(.q, .maskCommand)
                try await wait(for: "Command+Q quits Hako") { !hako.isRunning }
            }
        }

        @Test("over the settings, the keys of the launcher are its own, and Escape goes back")
        func launcherOver() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await showLauncher(hako)
                for key in [Key.w, .m, .h, .q] {
                    try await Keyboard.press(key, .maskCommand)
                }
                try await holds(
                    "Command with W, M, H and Q leave the launcher and the settings showing",
                    in: hako, for: .seconds(2)
                ) {
                    Launcher.windows(of: hako).count == 1
                        && SettingsWindow.windows(of: hako).count == 1
                }
                try await Keyboard.type("textedit")
                try await waitView(hako, "the launcher still has the keyboard") {
                    $0.input == "textedit"
                }
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher")
                try await SettingsWindow.waitInFront(hako, "the settings have the keyboard back")

                try await showLauncher(hako)
                try await Keyboard.type("textedit")
                try await waitView(hako, "the launcher finds TextEdit") {
                    $0.input == "textedit" && $0.selected == "テキストエディット"
                }
                try await Keyboard.press(.enter)
                try await wait(for: "TextEdit comes forward", in: hako) {
                    Desktop.isInFront("TextEdit")
                }
                try await holds(
                    "the settings stay after an app was opened from the launcher", in: hako,
                    for: .seconds(1)
                ) {
                    SettingsWindow.windows(of: hako).count == 1
                }
            }
        }

        @Test("a right click opens no menu, and a ctrl+click does not press the hotkey")
        func rightClick() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.menuBar.open(hako)
                let window = try SettingsWindow.frame(of: hako)
                let hotkey = try SettingsWindow.hotkeyFrame(in: hako)
                for (name, point) in [
                    ("the hotkey", CGPoint(x: hotkey.midX, y: hotkey.midY)),
                    ("the empty page", CGPoint(x: hotkey.midX, y: window.maxY - 20)),
                ] {
                    try await checkRightClicks(on: name, at: point, hako) {
                        SettingsWindow.hotkey(in: hako) == "オプション スペース"
                    }
                }
                try await startChoosing(hako)
            }
        }

        @Test("GitHub opens in the browser, and the settings stay as they are")
        func repository() async throws {
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.launcherShortcut.open(hako)
                try await SettingsWindow.pressRepository(in: hako)
                try await wait(for: "GitHub opens in the browser", in: hako) {
                    try Browser.isInFront()
                }
                try check(
                    try !SettingsWindow.shownLaunchAtLogin(in: hako),
                    "the settings no longer show what they did: the switch is on")
            }
        }

        @Test("the settings show with all of it from the first frame")
        func firstShown() async throws {
            try await withHako(["--login"] + japanese, look: MacLook(.dark, .white)) { hako in
                try await Record.waitStarted(hako)
                let looks = try await ShowLook.film { _ in
                    try await WayIn.menuBar.open(hako)
                    try await pause(.seconds(2), while: "the settings settle")
                    // What the page has last, which the frames are held against.
                    _ = try SettingsWindow.textFrame("Hako \(HakoApp.version())", in: hako)
                    try check(
                        SettingsWindow.hotkey(in: hako) == "オプション スペース",
                        "the settings show the hotkey: \(SettingsWindow.hotkey(in: hako) ?? "none")"
                    )
                    return try SettingsWindow.frame(of: hako)
                }
                try await judge(FirstShowVerdict(looks, still: true), of: "the settings")
            }
        }

        @Test(
            "the settings read, in front and behind another app",
            arguments: [
                MacLook(.light, .white), MacLook(.light, .black), MacLook(.dark, .white),
                MacLook(.dark, .black), MacLook(.light, .black, reduceTransparency: true),
                MacLook(.dark, .white, reduceTransparency: true),
                MacLook(.light, .white, reduceTransparency: true, increaseContrast: true),
                MacLook(.dark, .black, reduceTransparency: true, increaseContrast: true),
            ])
        func readable(_ look: MacLook) async throws {
            try await withHako(["--login"] + japanese, look: look) { hako in
                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.show(.apps, in: hako)
                try await checkTexts(hako, .apps, "\(look), in front")
                try await SettingsWindow.show(.clipboardHistory, in: hako)
                try await checkTexts(hako, .clipboardHistory, "\(look), in front")
                try await SettingsWindow.show(.general, in: hako)
                try await startChoosing(hako)
                try await checkTexts(hako, .general, "\(look), waiting for keys")
                try await Keyboard.press(.escape)
                try await wait(for: "Escape leaves the hotkey as it was", in: hako) {
                    SettingsWindow.hotkey(in: hako) == "オプション スペース"
                }
                try await checkTexts(hako, .general, "\(look), in front")
                try Desktop.activateFinder()
                try await wait(for: "the Finder is in front", in: hako) {
                    !SettingsWindow.isInFront(hako)
                }
                try await checkTexts(hako, .general, "\(look), behind")
            }
        }
    }
}

func showLauncher(_ hako: Hako) async throws {
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
}

/// Waits until TextEdit is in front, types, and waits until it holds that too.
func typeInTextEdit(_ text: String, _ hako: Hako) async throws {
    try await TextEdit.waitInFront(in: hako)
    var before: String?
    // While macOS slides to its space, there may be no document to read.
    try await wait(for: "TextEdit has a document", in: hako) {
        before = TextEdit.text()
        return before != nil
    }
    try await Keyboard.type(text)
    try await TextEdit.wait(toHold: (before ?? "") + text, in: hako, "TextEdit has the keyboard")
}

/// macOS slides to the space of the app in front, and does not say when it is
/// done.
private func waitSlide() async throws {
    try await pause(.seconds(1), while: "macOS slides to another space")
}

private func isInDock() -> Bool {
    (try? Desktop.dockIcon("Hako")) != nil
}

/// Waits until the keyboard works on what has the name in the settings, the page
/// itself by the title of the window. For a moment after the settings show,
/// assistive technology may read that it works on nothing.
func waitFocused(_ name: String, _ hako: Hako, _ when: String) async throws {
    try await wait(
        for: "the keyboard works on \(name) once \(when)", in: hako,
        seen: "it works on \(SettingsWindow.focused(in: hako))"
    ) {
        SettingsWindow.focused(in: hako) == name
    }
}

/// Waits until the switch says whether macOS starts Hako at login, and macOS does
/// so.
func waitLaunchAtLogin(_ on: Bool, _ hako: Hako, _ when: String) async throws {
    try await wait(
        for: "Hako is\(on ? "" : " not") started at login once \(when)", in: hako,
        seen: "the switch is on: \(SettingsWindow.launchAtLogin(in: hako) as Any),"
            + " and macOS starts it: \((try? StartAtLogin.isOn()) as Any)"
    ) {
        try SettingsWindow.launchAtLogin(in: hako) == on && StartAtLogin.isOn() == on
    }
}

/// Every text of the settings reads on what is behind it.
private func checkTexts(
    _ hako: Hako, _ category: SettingsWindow.Category, _ look: String
) async throws {
    let picture = try await settledPicture(hako, of: SettingsWindow.frame)
    let selected = try SettingsWindow.buttonFrame(category.rawValue, in: hako)
    let (setting, hotkey) = try firstSetting(of: category, hako)
    var texts: [(String, CGRect)] = [
        // The name of the category, right of its icon and inside the round
        // corners of what marks it.
        (
            "the selected category",
            CGRect(x: selected.minX + 34, y: selected.midY - 7, width: 30, height: 14)
        ),
        ("the version", try SettingsWindow.textFrame("Hako \(HakoApp.version())", in: hako)),
        ("GitHub", try SettingsWindow.buttonFrame("GitHub", in: hako)),
        ("the title", try SettingsWindow.textFrame(category.rawValue, in: hako)),
        ("the heading of the hotkeys", try SettingsWindow.textFrame("ホットキー", in: hako)),
        ("the setting", setting),
        ("the hotkey", hotkey),
    ]
    if category == .clipboardHistory {
        let period = try SettingsWindow.periodFrame(in: hako)
        texts += [
            ("the name of the period", try SettingsWindow.textFrame("保存期間", in: hako)),
            // Left of its arrows.
            (
                "the period",
                CGRect(x: period.minX + 8, y: period.minY + 5, width: 36, height: 14)
            ),
            (
                "what the period does",
                try SettingsWindow.textFrame("期間を過ぎた履歴は自動で削除されます", in: hako)
            ),
        ]
    }
    // Each is measured before any fails the check, for the log to say how all of
    // them read.
    var unread: [String] = []
    for (what, frame) in texts {
        // Most of the place of a text is what is behind it.
        let reading = try textOn(picture, text: frame, background: frame)
        let reads = reading.ratio >= textContrast
        say("\(reads ? "ok: " : "")\(what) reads, \(look) (\(reading))")
        if !reads { unread.append("\(what) reads, \(look) (\(reading))") }
    }
    try check(unread.isEmpty, unread.joined(separator: "; "))
}

/// Where a name and a hotkey of the category are.
private func firstSetting(
    of category: SettingsWindow.Category, _ hako: Hako
) throws -> (name: CGRect, hotkey: CGRect) {
    switch category {
    case .general:
        return (
            try SettingsWindow.textFrame("ログイン時に起動", in: hako),
            // Inside its round corners.
            try SettingsWindow.hotkeyFrame(in: hako).insetBy(dx: 8, dy: 5)
        )
    case .clipboardHistory:
        return (
            try SettingsWindow.textFrame("履歴を開く", in: hako),
            try SettingsWindow.hotkeyFrame(.clipboardHistory, in: hako).insetBy(dx: 8, dy: 5)
        )
    case .emoji:
        return (
            try SettingsWindow.textFrame("絵文字と記号を開く", in: hako),
            try SettingsWindow.hotkeyFrame(.emoji, in: hako).insetBy(dx: 8, dy: 5)
        )
    case .windows:
        return (
            try SettingsWindow.textFrame("左半分", in: hako),
            try SettingsWindow.hotkeyFrame(.leftHalf, in: hako).insetBy(dx: 8, dy: 5)
        )
    case .apps:
        // In the first row the name is right of the icon, and the hotkey, which no app
        // has yet, is in the middle of the 130 points at the end.
        guard let row = SettingsWindow.firstAppFrame(in: hako) else {
            throw CheckFailure("the settings list no app")
        }
        return (
            CGRect(x: row.minX + 41, y: row.midY - 8, width: 40, height: 16),
            CGRect(x: row.maxX - 97, y: row.midY - 8, width: 40, height: 16)
        )
    }
}
