import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    /// Where Command+K lists what can be done: below the launcher, which stays as it is, or
    /// over a list that is long enough.
    @Suite struct Actions {
        private static func look(reduceMotion: Bool) -> MacLook {
            MacLook(.dark, .white, reduceMotion: reduceMotion)
        }
        /// All that can be done with an app that runs, which is the tallest list there is.
        private static let all = ["終了", "強制終了", setHotkey, uninstall]

        /// As many apps, which are found together. The first runs until it is stopped.
        private static func make(_ count: Int) throws -> TestApps {
            let apps = try TestApps()
            for number in 1...count {
                try apps.make("HakoOf\(count)n\(number)", stays: number == 1)
            }
            return apps
        }

        private static func one() throws -> TestApps { try make(1) }

        @Test(
            "the launcher stays as it is while the actions show, below it or over the list",
            arguments: [
                (1, true, true), (1, true, false), (5, true, true), (5, true, false),
                (6, true, true), (7, false, true), (7, false, false),
            ])
        func staysAsItIs(_ count: Int, _ isBelow: Bool, _ reduceMotion: Bool) async throws {
            let make = { try Self.make(count) }
            let look = Self.look(reduceMotion: reduceMotion)
            try await withTestApps(make) { apps in
                try await apps.start("HakoOf\(count)n1")
                try await withHako(japanese, look: look) { hako in
                    _ = try await showAgain(hako)
                    try await listApps(count, hako)
                    let before = try body(of: hako)
                    try check(
                        before.height
                            == Launcher.inputHeight + Launcher.rows(CGFloat(count)),
                        "the launcher is as tall as \(count) rows need (\(before))")

                    // The start of what was typed, away from the caret.
                    let typed = CGRect(x: before.minX + 20, y: before.minY, width: 40, height: 60)
                    let moved = try await Stillness.film(of: typed) {
                        try await openAll(hako)
                        try await pause(.milliseconds(500), while: "the actions show")
                    }
                    try check(
                        moved.farthest <= 24,
                        "what was typed stays where it is (it changed by \(moved))")
                    say("ok: what was typed stays where it is (it changed by \(moved))")

                    let during = try body(of: hako)
                    try check(
                        during == before,
                        "the launcher stays as it was (\(before), now \(during))")
                    let actions = try frameOfActions(hako)
                    let window = try Launcher.frame(of: hako)
                    if isBelow {
                        try check(
                            actions.minY == before.maxY + 8 && window.contains(actions),
                            "the actions are below the launcher, in its window"
                                + " (\(actions), the launcher: \(before), its window: \(window))")
                    } else {
                        try check(window == before, "the window stays as it was (\(window))")
                        try check(
                            actions.minY > before.minY + Launcher.inputHeight
                                && actions.maxY == before.maxY - 38,
                            "the actions are over the list (\(actions), the launcher: \(before))")
                    }
                    try check(
                        actions.maxX == before.maxX - 8, "they end where the rows do (\(actions))")

                    let picture = try await settledPicture(hako)
                    try checkCorners(picture, hako, look)
                    // Of more rows the Dock is where the shadow is, on the small screens of CI.
                    if count == 1 { try checkShadowBelow(picture, before, actions) }

                    try await Keyboard.press(.escape)
                    try await waitClosed(hako, before)
                    let after = try await settledPicture(hako)
                    try checkCorners(after, hako, look)
                    if count == 1 { try checkNoneBelow(after, before, actions) }
                }
            }
        }

        @Test(
            "below the launcher they are used with the pointer, and a press beside them closes them"
        )
        func pointer() async throws {
            try await withTestApps(Self.one) { apps in
                try await apps.start("HakoOf1n1")
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await listApps(1, hako)
                    let launcher = try body(of: hako)
                    try await openAll(hako)
                    var actions = try frameOfActions(hako)
                    try await Pointer.click(at: CGPoint(x: actions.minX - 60, y: actions.midY))
                    try await waitClosed(hako, launcher)
                    try await holds("the launcher still shows", in: hako, for: .seconds(1)) {
                        Launcher.windows(of: hako).count == 1
                    }

                    try await clickKey("アクション", hako)
                    try await waitAll(hako, "the button lists the actions")
                    try await clickKey("アクション", hako)
                    try await waitClosed(hako, launcher)

                    try await openAll(hako)
                    actions = try #require(Accessibility.frame(ofAction: "強制終了", in: hako))
                    try await Pointer.click(at: CGPoint(x: actions.midX, y: actions.midY))
                    try await Launcher.waitHidden(hako, "choosing an action hides the launcher")
                    try await wait(for: "the app stops", in: hako) { !apps.isRunning("HakoOf1n1") }
                }
            }
        }

        @Test(
            "nothing of them is left where they were once the launcher hides or shows something else",
            arguments: [true, false])
        func leavesNothing(_ reduceMotion: Bool) async throws {
            let look = Self.look(reduceMotion: reduceMotion)
            // The history opens with the first alone, and without the second an action says that
            // it needs it.
            try Permission.control.give()
            defer { try? Permission.control.forget() }
            try FinderPermission.give()
            try await withTestApps(Self.one) { apps in
                try await apps.start("HakoOf1n1")
                try await withHako(japanese, look: look, start: .opened) { hako in
                    let shown = try await showAgain(hako)
                    try await listApps(1, hako)
                    let launcher = try body(of: hako)

                    try await openAll(hako)
                    try await Keyboard.optionSpace()
                    try await Launcher.waitHidden(hako, "Option+Space hides the launcher")
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows it again")
                    try await Launcher.waitHeight(
                        .sevenRows, shown, hako, "it is as tall as its list, and no taller")
                    try check(Accessibility.actions(in: hako) == nil, "the actions are gone")

                    try await listApps(1, hako)
                    try await openAll(hako)
                    // The history shows over the launcher, which closes them.
                    try await Keyboard.press(.v, [.maskShift, .maskCommand])
                    try await Over.waitShown(hako, "the history shows over the launcher")
                    try await waitClosed(hako, launcher)
                    try await Keyboard.optionSpace()
                    try await Over.waitClosed(hako, "Option+Space closes the history alone")
                    try await waitClosed(hako, launcher)

                    try await openAll(hako)
                    try await Keyboard.press(.escape)
                    try await waitClosed(hako, launcher)
                }
            }
        }

        @Test("the next key counts at once, while they still come in sight")
        func waitsForNothing() async throws {
            try await withTestApps(Self.one) { apps in
                try await apps.start("HakoOf1n1")
                try await withHako(japanese, look: Self.look(reduceMotion: false)) { hako in
                    _ = try await showAgain(hako)
                    try await listApps(1, hako)
                    let launcher = try body(of: hako)

                    try await Keyboard.press(.k, .maskCommand)
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.k, .maskCommand)
                    try await waitAll(hako, "they are listed again")
                    try await Keyboard.press(.escape)
                    try await waitClosed(hako, launcher)

                    // The third is 「強制終了」.
                    try await Keyboard.press(.k, .maskCommand)
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await Launcher.waitHidden(hako, "Enter does what is selected")
                    try await wait(for: "the app stops", in: hako) { !apps.isRunning("HakoOf1n1") }
                }
            }
        }

        @Test(
            "what is typed makes the list shorter from its bottom, with its top and its shadow right",
            arguments: [true, false])
        func filters(_ reduceMotion: Bool) async throws {
            let look = Self.look(reduceMotion: reduceMotion)
            try await withTestApps(Self.one) { apps in
                try await apps.start("HakoOf1n1")
                try await withHako(japanese, look: look) { hako in
                    _ = try await showAgain(hako)
                    try await listApps(1, hako)
                    let launcher = try body(of: hako)
                    let announcements = try await Announcements.start(hako)
                    try await openAll(hako)
                    let whole = try frameOfActions(hako)
                    try check(
                        Accessibility.actionsInput(in: hako)?.name == "アクションを検索",
                        "the input has a name")

                    try await Keyboard.type("uninstall")
                    try await waitFound([uninstall], hako)
                    var left = try frameOfActions(hako)
                    try check(
                        left.minY == whole.minY && left.maxY < whole.maxY - 100,
                        "its top stays, and its bottom comes up (\(whole), now \(left))")
                    let picture = try await settledPicture(hako)
                    try checkShadowBelow(picture, launcher, left)
                    try checkNoneBelow(picture, launcher, whole)

                    // The caret goes where the pointer is pressed.
                    let input = try #require(Accessibility.actionsInput(in: hako)?.frame)
                    try await Pointer.click(at: CGPoint(x: input.minX + 17, y: input.midY))
                    try await Pointer.park()
                    try await Keyboard.type("z")
                    try await wait(
                        for: "a letter goes in where the pointer was pressed", in: hako,
                        seen: "\(Accessibility.actionsInput(in: hako) as Any)"
                    ) { Accessibility.actionsInput(in: hako)?.text == "zuninstall" }
                    try await wait(
                        for: "the launcher says that nothing is found", in: hako,
                        seen: "\(Accessibility.words(in: hako)), heard: \(announcements.texts)"
                    ) {
                        Accessibility.words(in: hako).contains("見つかりません")
                            && announcements.texts == ["見つかりません"]
                    }

                    try await Keyboard.press(.delete)
                    try await waitFound([uninstall], hako)
                    try await Keyboard.press(.a, .maskCommand)
                    try await Keyboard.press(.delete)
                    try await waitAll(hako, "all are listed again")
                    left = try frameOfActions(hako)
                    try check(left == whole, "they are where they were (\(whole), now \(left))")
                    try checkShadowBelow(try await settledPicture(hako), launcher, left)

                    try await Keyboard.type("hotkey")
                    try await waitFound([setHotkey], hako)
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoOf1n1 のホットキー\(waiting)", hako)
                    left = try frameOfActions(hako)
                    try check(
                        left.minY == whole.minY,
                        "the choice of a hotkey starts where they did (\(whole), now \(left))")
                    try await Keyboard.press(.escape)
                    try await waitAll(hako, "Escape goes back to all of them", selected: 3)
                    try await Keyboard.type("quit")
                    try await waitFound(["終了", "強制終了"], hako)
                    try await Keyboard.press(.escape)
                    try await waitClosed(hako, launcher)
                    let after = try await settledPicture(hako)
                    try checkNoneBelow(after, launcher, whole)
                    try checkCorners(after, hako, look)
                }
            }
        }

        @Test("what is typed right after Command+K is for the actions, each time")
        func typesAtOnce() async throws {
            try await withTestApps(Self.one) { apps in
                try await apps.start("HakoOf1n1")
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await listApps(1, hako)
                    let launcher = try body(of: hako)
                    for _ in 1...10 {
                        try await Keyboard.press(.k, .maskCommand)
                        try await Keyboard.type("uninstall", atOnce: true)
                        try await waitFound([uninstall], hako)
                        try check(
                            Accessibility.view(of: hako)?.input == "hakoof1n",
                            "none of it goes into the search"
                                + " (\(Accessibility.view(of: hako) as Any))")
                        let now = try body(of: hako)
                        try check(now == launcher, "the launcher stays (\(launcher), now \(now))")
                        try await Keyboard.press(.escape)
                        try await waitClosed(hako, launcher)
                    }
                    try await Keyboard.press(.k, .maskCommand)
                    try await Keyboard.type("hotkey", atOnce: true)
                    try await waitFound([setHotkey], hako)
                    try await Keyboard.press(.enter)
                    try await waitChoice("HakoOf1n1 のホットキー\(waiting)", hako)
                }
            }
        }

        @Test("Japanese finds one while it is composed, and Enter ends the composing first")
        func composes() async throws {
            let name = "ねこはこ"
            let make = {
                let apps = try TestApps()
                try apps.make(name, stays: true)
                return apps
            }
            try await withTestApps(make) { apps in
                try await apps.start(name)
                try await withHako(japanese) { hako in
                    try await InputSource.withJapanese {
                        // It has to show with Japanese to type with, which macOS can have ready
                        // only after the first key.
                        try await startingOver(when: "the first key was typed without Japanese") {
                            try await showLauncher(hako)
                            // n e k o
                            try await Keyboard.type(codes: [45, 14, 40, 31])
                            try await waitView(hako, "all is typed") {
                                $0.input.hasSuffix("こ") || $0.input == "neko"
                            }
                            let typed = Accessibility.view(of: hako)?.input
                            if typed == "ねこ" { return nil }
                            try await Keyboard.optionSpace()
                            try await Launcher.waitHidden(hako, "Option+Space hides the launcher")
                            return "the launcher has \(typed ?? "nothing")"
                        }
                        try await waitView(hako, "the app is listed alone") {
                            $0.input == "ねこ" && $0.drawn == 1 && $0.selected == name
                        }
                        try await Keyboard.press(.enter)
                        let launcher = try body(of: hako)
                        // h o t t o, first once the actions show, and then right after the key.
                        for atOnce in [false, true] {
                            if atOnce {
                                try await Keyboard.press(.k, .maskCommand)
                            } else {
                                try await openAll(hako)
                            }
                            try await Keyboard.type(codes: [4, 31, 17, 17, 31], atOnce: atOnce)
                            try await waitComposed("ほっと", hako)
                            try await waitFound([setHotkey], hako)
                            try await Keyboard.press(.enter)
                            try await holds(
                                "Enter ends the composing alone", in: hako, for: .seconds(1)
                            ) {
                                Accessibility.actionsInput(in: hako)?.text == "ほっと"
                                    && Accessibility.hotkeyChoice(in: hako) == nil
                            }
                            try await Keyboard.press(.enter)
                            try await waitChoice("\(name)のホットキー\(waiting)", hako)
                            try await Keyboard.press(.k, .maskCommand)
                            try await waitChoice(nil, hako)
                            try await waitClosed(hako, launcher)
                        }

                        try await openAll(hako)
                        try await Keyboard.type(codes: [4, 31])
                        try await waitComposed("ほ", hako)
                        let actions = try frameOfActions(hako)
                        try await Pointer.click(at: CGPoint(x: actions.minX - 60, y: actions.midY))
                        try await Pointer.park()
                        try await waitClosed(hako, launcher)
                        try await holds(
                            "none of what was composed goes into the search", in: hako,
                            for: .seconds(1)
                        ) { Accessibility.view(of: hako)?.input == "ねこ" }
                    }
                }
            }
        }

        /// Waits until these actions alone are found, the first of them selected.
        private func waitFound(_ names: [String], _ hako: Hako) async throws {
            let listed = ["\(names[0]) リターン"] + names.dropFirst()
            try await wait(
                for: "\(names) alone are found", in: hako,
                seen: "\(Accessibility.actions(in: hako) as Any)"
            ) { Accessibility.actions(in: hako) == listed }
        }

        private func waitComposed(_ text: String, _ hako: Hako) async throws {
            try await wait(
                for: "\(text) is composed", in: hako,
                seen: "\(Accessibility.actionsInput(in: hako) as Any)"
            ) { Accessibility.actionsInput(in: hako)?.text == text }
        }

        private func listApps(_ count: Int, _ hako: Hako) async throws {
            let typed = "hakoof\(count)n"
            try await Keyboard.type(typed)
            try await waitView(hako, "\(count) apps are listed") {
                $0.input == typed && $0.whole == count && $0.drawn == count
                    && $0.selected == "HakoOf\(count)n1"
            }
        }

        private func openAll(_ hako: Hako) async throws {
            try await Keyboard.press(.k, .maskCommand)
            try await waitAll(hako, "Command+K lists all that can be done")
        }

        /// Waits until all the actions are listed and the window has its size with them.
        private func waitAll(_ hako: Hako, _ what: String, selected: Int = 0) async throws {
            try await wait(
                for: what, in: hako, seen: "\(Accessibility.actions(in: hako) as Any)"
            ) {
                Accessibility.actions(in: hako).map { areActions($0, Self.all, selected: selected) }
                    == true
            }
            // The window ends with the launcher, or a point below the actions, whose edge is
            // drawn outside them, when that is lower. Until then it may be taller too, as it
            // was before anything was typed.
            let window = { Launcher.window(of: hako)?.frame ?? .null }
            let bottom = {
                Accessibility.body(of: hako).flatMap { launcher in
                    Accessibility.actionsFrame(in: hako).map { max(launcher.maxY, $0.maxY + 1) }
                } ?? .infinity
            }
            try await wait(
                for: "the window has the size they need", in: hako,
                seen: "\(window()), and its bottom is to be at \(bottom())"
            ) {
                abs(window().maxY - bottom()) <= 1
            }
        }

        private func clickKey(_ name: String, _ hako: Hako) async throws {
            let key = Accessibility.keys(in: hako).first { $0.name.hasPrefix(name) }
            let frame = try #require(key?.frame)
            try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
        }

        /// Waits until the actions are closed and the window is the launcher alone again.
        private func waitClosed(_ hako: Hako, _ launcher: CGRect) async throws {
            try await wait(
                for: "the actions are closed, and the window is as it was", in: hako,
                seen: "\(Launcher.window(of: hako)?.frame ?? .null), not \(launcher)"
            ) {
                Accessibility.actions(in: hako) == nil
                    && Launcher.window(of: hako)?.frame == launcher
            }
        }
    }
}

private func frameOfActions(_ hako: Hako) throws -> CGRect {
    guard let actions = Accessibility.actionsFrame(in: hako) else {
        throw CheckFailure("the actions are not there to be measured")
    }
    return actions
}

/// How bright the desktop is just below the actions, and well away from everything.
private func belowActions(_ picture: Picture, _ launcher: CGRect, _ actions: CGRect) throws
    -> (below: Double, desktop: Double)
{
    let below = CGRect(x: actions.midX - 40, y: actions.maxY + 6, width: 80, height: 4)
    return (try picture.meanLuminance(in: below), try desktop(picture, launcher))
}

/// The actions have a shadow of their own under them, and the clear part of the window beside
/// them has none and shows the desktop.
private func checkShadowBelow(_ picture: Picture, _ launcher: CGRect, _ actions: CGRect) throws {
    let (below, desktop) = try belowActions(picture, launcher, actions)
    try check(
        below < 0.97 * desktop,
        "the actions have a shadow (below them: \(format(below)), desktop: \(format(desktop)))")
    let beside = try picture.meanLuminance(
        in: CGRect(x: launcher.minX + 60, y: actions.maxY - 12, width: 200, height: 10))
    try check(
        abs(beside - desktop) <= 0.05 * desktop,
        "beside them the screen shows the desktop"
            + " (there: \(format(beside)), desktop: \(format(desktop)))")
    say("ok: the actions have a shadow, and beside them the screen shows the desktop")
}

/// Nothing of the actions or of their shadow is left once they are closed.
private func checkNoneBelow(_ picture: Picture, _ launcher: CGRect, _ actions: CGRect) throws {
    let (below, desktop) = try belowActions(picture, launcher, actions)
    try check(
        abs(below - desktop) <= 0.05 * desktop,
        "nothing is left of the actions (there: \(format(below)), desktop: \(format(desktop)))")
    say("ok: nothing is left of the actions once they are closed")
}
