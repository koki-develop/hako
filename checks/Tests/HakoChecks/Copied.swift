import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    /// The notice that something was copied. It shows over the app the user came from
    /// and leaves it the keyboard and the clicks. That it shows for the clipboard
    /// history too is checked in `ClipboardHistory`.
    @Suite struct Copied {
        @Test(
            "the keys and the clicks go on to the apps while it shows, and it goes away by itself")
        func leavesKeysAndClicks() async throws {
            try await withHakoOverTextEdit { hako in
                let shown = try await copyAnswer(hako)
                try await Keyboard.press(.v, .maskCommand)
                try Notice.checkStillShown(hako, "as Command+V is pressed")
                try await TextEdit.wait(toHold: "125.4 cm", in: hako, "TextEdit gets the answer")
                try await Notice.waitGone(hako, "it goes away by itself")

                let below = try AgentWindow(.ordinary, at: shown.insetBy(dx: -100, dy: -60))
                defer { below.close() }
                try await wait(for: "another app has a window there") { below.isShowing() }
                try await TextEdit.waitInFront(in: hako)
                try await copyAnswer(hako)
                try await Pointer.click(at: CGPoint(x: shown.midX, y: shown.midY))
                try Notice.checkStillShown(hako, "after a click on it")
                try await wait(for: "the click reaches the window below", in: hako) {
                    try below.isInFront()
                }
                try await Pointer.park()
            }
        }

        @Test("it shows at the bottom in the middle for a second and a half")
        func placeAndTime() async throws {
            try await withHakoOverTextEdit { hako in
                let shown = try await copyAnswer(hako)
                let since = ContinuousClock.now
                try await Notice.waitGone(hako, "it goes away by itself")
                let time = ContinuousClock.now - since
                try check(
                    time > .seconds(1) && time < .seconds(3),
                    "it shows for as long as it should (\(time))")

                let display = CGDisplayBounds(CGMainDisplayID())
                let dock = display.maxY - (try Desktop.usableArea()).maxY
                let bottom = display.maxY - max(96, dock + 24)
                try check(
                    abs(shown.midX - display.midX) <= 1 && abs(shown.maxY - bottom) <= 1,
                    "it is in the middle with its bottom at \(bottom), not at \(shown)")
            }
        }

        @Test("over the settings, it leaves them the keyboard")
        func overTheSettings() async throws {
            try await withHako(japanese + ["--login"]) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await MenuBar.choose("設定…", in: hako)
                try await SettingsWindow.waitInFront(hako, "the settings open")
                try await copyAnswer(hako)
                try await wait(for: "the settings have the keyboard", in: hako) {
                    SettingsWindow.isInFront(hako)
                }
                try Notice.checkStillShown(hako, "with the keyboard in the settings")
                try await Notice.waitGone(hako, "it goes away")
                try check(SettingsWindow.isInFront(hako), "the settings still have the keyboard")
            }
        }

        /// macOS brings Hako to the front when it is opened, so Hako hides to give the
        /// keyboard back, and its other windows with it.
        @Test("it shows when Hako was opened too, and what is typed goes to the app before")
        func opened() async throws {
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(start: .opened, before: before) { hako in
                try await Launcher.waitShownOnceOpened(hako, "opening Hako shows the launcher")
                try await typeCalculation(hako)
                try await Keyboard.press(.enter)
                try await Notice.waitShown(hako, "the notice shows")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit has the keyboard")
            }
        }

        /// Made sooner, it keeps the launcher waiting for its page on macOS 26.
        @Test("it is made once the launcher has drawn, and the app in front keeps the keyboard")
        func made() async throws {
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(["--login"], before: before) { hako in
                try await waitMade(hako)
                try await Record.waitStarted(hako)
                let started = try Regex(Record.started)
                let lines = try (Record.text() ?? "").split(separator: "\n")
                let drawn = lines.firstIndex { $0.contains(started) }
                let made = lines.firstIndex { $0.contains(Notice.made) }
                try check(drawn! < made!, "it is made after the launcher has drawn")
                try await Keyboard.type("2")
                try await TextEdit.wait(toHold: "12", in: hako, "TextEdit still has the keyboard")
            }
        }

        @Test("it shows in front of an app in full screen")
        func fullScreen() async throws {
            try await withHakoOverTextEdit { hako in
                try await checkOverFullScreen(hako)
            }
        }

        /// macOS decides as a window is made whether it belongs to an app with a Dock icon,
        /// which leaves the space of an app in full screen without it. The welcome gives Hako
        /// one, and the notice is made meanwhile.
        @Test("it shows in front of an app in full screen on the first start too")
        func fullScreenOnTheFirstStart() async throws {
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(japanese, first: true, start: .opened, before: before) { hako in
                try await WelcomeWindow.waitInFront(hako, "the welcome shows")
                try await waitMade(hako)
                try await Keyboard.press(.w, .maskCommand)
                try await WelcomeWindow.waitClosed(hako, "Command+W closes the welcome")
                try await TextEdit.waitInFront(in: hako)
                try await checkOverFullScreen(hako)
            }
        }

        @Test("it is gone at once when the launcher opens, and shows anew for the next copy")
        func again() async throws {
            try await withHakoOverTextEdit { hako in
                try await copyAnswer(hako)
                try await Keyboard.optionSpace()
                try await wait(
                    for: "the launcher shows", in: hako, every: .milliseconds(20)
                ) { Launcher.windows(of: hako).count == 1 }
                try check(Notice.onScreen(of: hako) == nil, "the notice is gone")
                try await typeCalculation(hako)
                try await Keyboard.press(.enter)
                try await Notice.waitShown(hako, "the notice shows again")
                try await Notice.waitGone(hako, "it goes away")
            }
        }

        @Test("macOS is told once that it was copied")
        func announced() async throws {
            try await withHakoOverTextEdit { hako in
                let announcements = try await Announcements.start(hako)
                try await copyAnswer(hako)
                try await wait(
                    for: "macOS is told that it was copied", in: hako,
                    seen: "\(announcements.texts)"
                ) { announcements.texts.last == "コピーしました" }
                try await Notice.waitGone(hako, "it goes away")
                try check(
                    announcements.texts.filter { $0 == "コピーしました" }.count == 1,
                    "macOS is told once: \(announcements.texts)")
            }
        }

        @Test(
            "what it says reads, and its corners are round",
            arguments: [
                MacLook(.light, .white), MacLook(.light, .black), MacLook(.dark, .white),
                MacLook(.dark, .black), MacLook(.light, .black, reduceTransparency: true),
                MacLook(.dark, .white, reduceTransparency: true),
            ])
        func reads(_ look: MacLook) async throws {
            try await withNoticePicture(look) { picture, frame in
                try checkReads(picture, frame, look)
                try checkCorners(picture, of: frame, look)
            }
        }

        /// macOS draws the outline then, on the edge of the window and right outside it.
        @Test(
            "with more contrast, it stands out from a desktop of its own brightness",
            arguments: [
                MacLook(.dark, .black, reduceTransparency: true, increaseContrast: true),
                MacLook(.light, .white, reduceTransparency: true, increaseContrast: true),
            ])
        func moreContrast(_ look: MacLook) async throws {
            try await withNoticePicture(look) { picture, frame in
                try checkReads(picture, frame, look)
                let edge = CGRect(x: frame.minX + 30, y: frame.minY, width: 90, height: 1)
                let inside = try picture.meanLuminance(in: edge.offsetBy(dx: 0, dy: 4))
                let ratios = try [0, -1].map {
                    contrast(try picture.meanLuminance(in: edge.offsetBy(dx: 0, dy: $0)), inside)
                }
                let said = "\(look) (contrast: \(ratios.map(format)))"
                try check(ratios.max()! >= edgeContrast, "the outline stands out, \(said)")
                say("ok: the outline stands out, \(said)")
            }
        }
    }
}

private func waitMade(_ hako: Hako) async throws {
    try await Record.wait(for: "the notice is made", in: hako, lines: Notice.made)
}

/// Puts TextEdit in full screen, copies there, and takes it out again.
private func checkOverFullScreen(_ hako: Hako) async throws {
    try await TextEdit.setFullScreen(true, in: hako)
    try await copyAnswer(hako)
    let windows = ScreenWindow.onScreen()
    let notice = Notice.onScreen(of: hako)?.id
    let app = windows.firstIndex { $0.owner == "TextEdit" }
    let at = windows.firstIndex { $0.id == notice }
    try check(
        at != nil && app != nil && at! < app!,
        "it is in front of TextEdit\n\(Evidence.onScreenWindows())")
    try await Notice.waitGone(hako, "it goes away")
    try await TextEdit.setFullScreen(false, in: hako)
}

/// Copies the answer of a calculation, and waits until the notice shows. Returns where
/// it is.
@discardableResult
private func copyAnswer(_ hako: Hako) async throws -> CGRect {
    try await calculate(hako)
    try await Keyboard.press(.enter)
    return try await Notice.waitShown(hako, "the notice shows")
}

/// Shows the notice on a Mac that looks like that, and gives a picture of the screen
/// with it. macOS takes its time for one now and then, and the notice does not wait: a
/// picture counts only when the notice still shows once it is taken.
private func withNoticePicture(
    _ look: MacLook, _ body: (Picture, CGRect) throws -> Void
) async throws {
    try await withHako(japanese + ["--login"], look: look) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        for _ in 1...5 {
            let frame = try await copyAnswer(hako)
            let picture = try Picture.screen()
            if Notice.isShown(of: hako) {
                try body(picture, frame)
                return
            }
            try await Notice.waitGone(hako, "it goes away")
        }
        throw CheckFailure("no picture of the screen was taken while the notice showed")
    }
}

/// The check mark and the text read on the glass.
private func checkReads(_ picture: Picture, _ frame: CGRect, _ look: MacLook) throws {
    // Right of the text, where the glass has nothing on it.
    let background = CGRect(x: frame.maxX - 15, y: frame.midY - 5, width: 6, height: 10)
    for (what, x, width) in [("the check mark", 14.0, 16.0), ("the text", 34.0, 98.0)] {
        let place = CGRect(x: frame.minX + x, y: frame.midY - 7, width: width, height: 14)
        let reading = try textOn(picture, text: place, background: background)
        try check(reading.ratio >= textContrast, "\(what) reads, \(look) (\(reading))")
        say("ok: \(what) reads, \(look) (\(reading))")
    }
}
