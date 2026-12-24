import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The window of the first start: from opening Hako on a Mac new to it to the
    /// launcher, and the ways out of it.
    @Suite struct Welcome {
        /// With motion, as most Macs have it, and with the keyboard alone but for
        /// the permissions, which no key leaves without giving them.
        @Test(
            "opened for the first time, Hako asks for the settings and ends with the launcher",
            arguments: [
                MacLook(.dark, .black, reduceMotion: false)
            ])
        func throughTheEnd(_ look: MacLook) async throws {
            try await withFirstStart(look: look) { hako in
                let display = CGDisplayBounds(CGMainDisplayID())
                let frame = try WelcomeWindow.frame(of: hako)
                try check(
                    abs(frame.midX - display.midX) <= 1 && abs(frame.midY - display.midY) <= 1,
                    "the window, at \(frame), is in the middle of the display, \(display)")
                try await checkReads(.hello, hako)
                try await Keyboard.press(.enter)
                try await checkReads(.login, hako)
                try await Keyboard.press(.enter)
                try await checkReads(.permissions, hako)
                try await WelcomeWindow.press("あとで", in: hako)
                try await checkReads(.hotkey, hako)
                try await waitStartsAtLogin(true, hako)
                try checkLine("⌥ Space を押してください。", hako)

                // As a slow finger does.
                try await Pressed.optionSpace.hold()
                try await checkEnds(hako)
                try check(
                    try Record.count(hotkeyPressed) == 1,
                    "Option+Space, held, is told of once")
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher")
                try await typeInTextEdit("2", hako)
                try await checkOpens(.optionSpace, hako)
            }
            try await checkOver()
        }

        /// Dark, on a white desktop, as an empty window stands out there, and with
        /// motion, as the words of the next screens fade in.
        @Test("the window shows with all of it from the first frame", arguments: 1...3)
        func firstShown(_ time: Int) async throws {
            Trial.start()
            var (seen, windows, alerts) = ("", "", "")
            let look = MacLook(.dark, .white, reduceMotion: false)
            // The film begins before Hako runs, with the desktop as it was.
            var (from, to) = (0.0, 0.0)
            let looks = try await ShowLook.film { film in
                var frame = CGRect.zero
                try await withHako(
                    japanese, first: true, look: look, start: .opened,
                    before: { from = Frame.now() }
                ) { hako in
                    try await WelcomeWindow.waitInFront(hako, "the window shows")
                    try await Trial.watchWindows(for: 2)
                    frame = try WelcomeWindow.frame(of: hako)
                    film.end()
                    to = Frame.now()
                    seen = Trial.screen()
                    windows = Evidence.onScreenWindows()
                    alerts = (try? Desktop.alerts()) ?? "?"
                }
                return frame
            }.filter { $0.time >= from }
            say("TRIAL late \(time): " + Trial.late(from: from, to: to))
            let first = looks.first(where: \.shown)?.time ?? from
            say(
                "TRIAL \(time) from \(from) to \(to) frames \(looks.count), since the first:\n"
                    + FirstShowVerdict.summary(looks.filter { $0.time >= first - 0.3 }))
            if let last = looks.max(by: { $0.time < $1.time }), !last.top || !last.bottom {
                say("TRIAL CAUGHT\n" + Trial.trace(from: first - 1))
                say("TRIAL windows at the end:\n\(windows)alerts: \(alerts)")
                Trial.sayPicture("screen", seen)
                for (name, data) in Trial.lastStills(before: to) { Trial.sayPicture(name, data) }
            }
            try await judge(FirstShowVerdict(looks), of: "the welcome")
        }

        @Test("the hotkey does nothing before it is asked for, but one chosen in the settings does")
        func hotkeyChosenInTheSettings() async throws {
            try await withFirstStart { hako in
                try await Pressed.optionSpace.press()
                try await holds("Option+Space opens nothing", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).isEmpty
                        && WelcomeWindow.step(of: hako) == .hello
                }
                try await Pressed.shiftCommandV.press()
                try await holds("nor does Shift+Command+V", in: hako, for: .seconds(2)) {
                    PermissionsWindow.windows(of: hako).isEmpty
                }

                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open over the window")
                try await startChoosing(hako)
                try await Pressed.controlOptionK.press()
                try await waitHotkey(Pressed.controlOptionK.name, hako)
                try await checkOpens(.controlOptionK, hako)

                try hako.openAgain()
                try await pause(.seconds(1), while: "Hako is opened again")
                try check(
                    Launcher.windows(of: hako).isEmpty
                        && WelcomeWindow.windows(of: hako).count == 1,
                    "Hako opened again leaves the window there, without the launcher")

                try await clickBeside(hako)
                try await WelcomeWindow.waitInFront(hako, "a click brings the window forward")
                let button = try WelcomeWindow.buttonFrame("はじめる", in: hako)
                try await checkRightClicks(
                    on: "はじめる", at: CGPoint(x: button.midX, y: button.midY), hako
                ) {
                    WelcomeWindow.step(of: hako) == .hello
                }
                try await WelcomeWindow.pressTwice("はじめる", in: hako)
                try await waitStep(.login, hako)
                try await holds(
                    "a double click goes one screen on", in: hako, for: .seconds(1)
                ) {
                    WelcomeWindow.step(of: hako) == .login
                }
                try await WelcomeWindow.press("起動しない", in: hako)
                try await waitStep(.permissions, hako)
                try await WelcomeWindow.press("あとで", in: hako)
                try await waitStep(.hotkey, hako)
                try await waitStartsAtLogin(false, hako)
                try checkLine("⌃ ⌥ K を押してください。", hako)

                try await WelcomeWindow.press("戻る", in: hako)
                try await waitStep(.permissions, hako)
                try await checkOpens(.controlOptionK, hako)
                try await clickBeside(hako)
                try await WelcomeWindow.waitInFront(hako, "a click brings the window forward")
                try await WelcomeWindow.press("あとで", in: hako)
                try await waitStep(.hotkey, hako)

                try await Pressed.controlOptionK.press()
                try await checkEnds(hako)
                try check(
                    SettingsWindow.windows(of: hako).count == 1, "the settings are still open")
                try await Pressed.shiftCommandV.press()
                try await PermissionsWindow.waitInFront(
                    hako, "Shift+Command+V asks for the permissions once the window is gone")
                defer { try? Permission.control.forget() }
                try await PermissionsWindow.giveControl(hako)
                try await Pressed.shiftCommandV.press()
                try await waitListed(hako) { $0.names.isEmpty }
            }
        }

        @Test("back from the screen that asks for it, the hotkey does nothing until it asks again")
        func goesBack() async throws {
            try await withFirstStart { hako in
                try await goToHotkey(hako)
                try await WelcomeWindow.press("戻る", in: hako)
                try await waitStep(.permissions, hako)
                try await Pressed.optionSpace.press()
                try await holds("Option+Space opens nothing", in: hako, for: .seconds(2)) {
                    Launcher.windows(of: hako).isEmpty
                        && WelcomeWindow.step(of: hako) == .permissions
                }
                try await WelcomeWindow.press("戻る", in: hako)
                try await waitStep(.login, hako)
                try await Keyboard.press(.enter)
                try await waitStep(.permissions, hako)
                try await waitStartsAtLogin(true, hako)
                try await WelcomeWindow.press("あとで", in: hako)
                try await waitStep(.hotkey, hako)
                try await Pressed.optionSpace.press()
                try await checkEnds(hako)
            }
        }

        @Test("Command+H and Command+W leave the window, and it does not come back")
        func leaves() async throws {
            try await withFirstStart { hako in
                try await hide(hako)
                try await typeInTextEdit("2", hako)
                try hako.openAgain()
                try await WelcomeWindow.waitInFront(hako, "Hako opened again shows the window")

                // The hotkey works again once the window is gone.
                try await goToHotkey(hako)
                try await WelcomeWindow.press("戻る", in: hako)
                try await waitStep(.permissions, hako)
                try await Keyboard.press(.w, .maskCommand)
                try await WelcomeWindow.waitClosed(hako, "Command+W closes the window")
                try await holds("the launcher does not open", in: hako, for: .seconds(1)) {
                    Launcher.windows(of: hako).isEmpty
                }
                try await typeInTextEdit("3", hako)
                try await checkOpens(.optionSpace, hako)
            }
            try await checkOver()
        }

        @Test("the hotkey ends it too while the window is hidden")
        func hidden() async throws {
            try await withFirstStart { hako in
                try await goToHotkey(hako)
                try await hide(hako)
                try await typeInTextEdit("2", hako)
                try await Pressed.optionSpace.press()
                try await checkEnds(hako)
            }
        }

        @Test("another hotkey is chosen there, and leaving it as it is keeps the one there was")
        func chooses() async throws {
            try await withFirstStart(look: MacLook(.light, .black)) { hako in
                try await goToHotkey(hako)
                try await WelcomeWindow.press("ホットキーを変更", in: hako)
                try await checkReads(.choosing, hako)
                let empty = try keyLuminance(hako)
                try await Keyboard.hold([.maskControl, .maskShift]) {
                    try await wait(
                        for: "Control is shown while it is held", in: hako,
                        seen: "\((try? keyLuminance(hako)) as Any) and \(empty) before"
                    ) {
                        try keyLuminance(hako) < empty / 2
                    }
                }
                try await wait(for: "Control is no longer shown once it is let go", in: hako) {
                    try abs(keyLuminance(hako) - empty) < 0.05
                }
                try await WelcomeWindow.press("キャンセル", in: hako)
                try await waitStep(.hotkey, hako)
                try checkLine("⌥ Space を押してください。", hako)

                try await WelcomeWindow.press("ホットキーを変更", in: hako)
                try await waitStep(.choosing, hako)
                try await Pressed.commandSpace.press()
                try await waitSpotlight(hako)
                try await closeSpotlight(hako)
                try await waitStep(.hotkey, hako)
                try checkLine("⌘ Space を押してください。", hako)

                // Spotlight takes the keyboard from the window, which is no reason
                // for it to stay.
                try await Pressed.commandSpace.press()
                try await WelcomeWindow.waitClosed(hako, "Command+Space closes the window")
                try await Record.wait(
                    for: "Command+Space ends it", in: hako, lines: hotkeyPressed)
            }
            try await SystemShortcuts.quitSpotlight()
        }
    }
}

/// Opens Hako for the first time, as from the Finder, over a document of TextEdit
/// that holds "1", and waits until its window is there.
private func withFirstStart(
    look: MacLook? = nil, _ body: (Hako) async throws -> Void
) async throws {
    let before = { try await TextEdit.typeInEmptyDocument("1") }
    try await withHako(japanese, first: true, look: look, start: .opened, before: before) {
        hako in
        try await WelcomeWindow.waitInFront(
            hako, "opened for the first time, Hako shows its window in front")
        try await waitStep(.hello, hako)
        try await holds(
            "the launcher does not show with the window", in: hako, for: .milliseconds(500),
            every: .milliseconds(100)
        ) {
            Launcher.windows(of: hako).isEmpty
        }
        try await body(hako)
    }
}

/// Starts Hako once more, which shows the launcher and not the window.
private func checkOver() async throws {
    try await withHako(japanese, remembering: true) { hako in
        try await Launcher.waitShown(hako, "started again, Hako shows the launcher")
        try await holds("started again, Hako does not show its window", in: hako, for: .seconds(1))
        {
            WelcomeWindow.windows(of: hako).isEmpty
        }
    }
}

private func waitStep(_ step: WelcomeWindow.Step, _ hako: Hako) async throws {
    try await wait(
        for: "the window says \"\(step.heading)\"", in: hako,
        seen: "\(WelcomeWindow.step(of: hako) as Any)"
    ) {
        WelcomeWindow.step(of: hako) == step
    }
}

private func checkLine(_ line: String, _ hako: Hako) throws {
    let shown = WelcomeWindow.line(in: hako)
    try check(shown == line, "the window says \"\(shown)\" and not \"\(line)\"")
}

/// Waits until the step shows, and checks that the keyboard is on its heading,
/// that everything is inside the window and that the words read.
private func checkReads(_ step: WelcomeWindow.Step, _ hako: Hako) async throws {
    try await waitStep(step, hako)
    try await wait(
        for: "the keyboard is on \"\(step.heading)\"", in: hako,
        seen: "it is on \(WelcomeWindow.focused(in: hako))"
    ) {
        [step.heading, "AXHeading"].contains(WelcomeWindow.focused(in: hako))
    }
    let window = try WelcomeWindow.frame(of: hako)
    let picture = try await settledPicture(hako, of: WelcomeWindow.frame)
    let progress = WelcomeWindow.progress(in: hako)
    try check(
        progress?.says == step.progress,
        "the bar says \"\(progress?.says ?? "nothing")\" and not \"\(step.progress ?? "nothing")\"")
    if let bar = progress?.frame {
        try check(
            bar.width > 100 && window.contains(bar),
            "the bar, at \(bar), is not in the window, \(window)")
    }
    let line = WelcomeWindow.line(in: hako)
    // Each with a place beside the letters, which are most of a short text.
    let texts = try [step.heading, line].map { words in
        let frame = try WelcomeWindow.textFrame(words, in: hako)
        return (words, frame, CGRect(x: frame.minX, y: frame.minY - 5, width: 20, height: 4))
    }
    let buttons = try step.buttons.map { words in
        let frame = try WelcomeWindow.buttonFrame(words, in: hako)
        return (words, frame, CGRect(x: frame.minX + 4, y: frame.midY - 2, width: 6, height: 4))
    }
    for (words, frame, beside) in texts + buttons {
        try check(
            window.contains(frame), "\"\(words)\", at \(frame), is not in the window, \(window)")
        // Without the round corners of a button.
        let letters = frame.insetBy(dx: 5, dy: 5)
        let reading = try textOn(picture, text: letters, background: beside)
        say("\"\(words)\": \(reading)")
        try check(reading.ratio >= textContrast, "\"\(words)\" does not read: \(reading)")
    }
}

private func goToHotkey(_ hako: Hako) async throws {
    try await Keyboard.press(.enter)
    try await waitStep(.login, hako)
    try await Keyboard.press(.enter)
    try await waitStep(.permissions, hako)
    try await WelcomeWindow.press("あとで", in: hako)
    try await waitStep(.hotkey, hako)
}

/// Waits until the window has given way to the launcher, and types in that.
private func checkEnds(_ hako: Hako) async throws {
    try await WelcomeWindow.waitClosed(hako, "the hotkey closes the window")
    try await Launcher.waitShown(hako, "the launcher shows in its place")
    try await holds("the launcher stays", in: hako, for: .seconds(1)) {
        Launcher.windows(of: hako).count == 1
    }
    try await Keyboard.type("textedit")
    try await waitView(hako, "the launcher has the keyboard") { $0.input == "textedit" }
}

private func hide(_ hako: Hako) async throws {
    try await Keyboard.press(.h, .maskCommand)
    try await wait(
        for: "Command+H hides the window", in: hako, seen: Evidence.onScreenWindows()
    ) {
        WelcomeWindow.windows(of: hako).isEmpty
    }
}

/// Clicks the window where there is nothing to press, near its bottom left corner.
private func clickBeside(_ hako: Hako) async throws {
    let frame = try WelcomeWindow.frame(of: hako)
    try await Pointer.click(at: CGPoint(x: frame.minX + 20, y: frame.maxY - 12))
    try await Pointer.park()
}

private func keyLuminance(_ hako: Hako) throws -> Double {
    try Picture.screen().meanLuminance(in: try WelcomeWindow.firstKeyFrame(in: hako))
}

private func waitSpotlight(_ hako: Hako) async throws {
    try await wait(
        for: "Command+Space opens Spotlight", in: hako, seen: Evidence.onScreenWindows()
    ) {
        SystemShortcuts.spotlightShows()
    }
}

private func waitStartsAtLogin(_ on: Bool, _ hako: Hako) async throws {
    try await wait(for: "macOS starts Hako at login: \(on)", in: hako) {
        try StartAtLogin.isOn() == on
    }
}
