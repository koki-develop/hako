import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    /// Finding apps by what is typed, and opening them, with Japanese as the
    /// language.
    @Suite struct SearchAndOpen {
        @Test("the Japanese name of TextEdit lists it, and Enter opens it")
        func japaneseName() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.paste("テキスト", into: hako)
                try await waitView(hako, "the Japanese name of TextEdit lists it") {
                    $0.input == "テキスト" && $0.selected == "テキストエディット"
                }
                try check(
                    Desktop.frontmostApp() != "TextEdit",
                    "TextEdit is not in front before Enter")
                try await Keyboard.press(.enter)
                try await wait(for: "Enter opens the app in the first row", in: hako) {
                    Desktop.isInFront("TextEdit")
                }
                try await Launcher.waitHidden(hako, "opening an app hides the launcher")
                try TextEdit.quit()
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(
                    hako, "Option+Space shows the launcher after an app was opened")
                try await waitView(hako, "the launcher lists every app again, nothing typed") {
                    $0.input == "" && $0.whole == 8
                }
            }
        }

        @Test("that nothing is found is announced, once and after the typing")
        func announcesNothingFound() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                let announcements = try await Announcements.start(hako)
                try await Keyboard.type("finder")
                try await waitView(hako, "the Finder is listed") {
                    $0.input == "finder" && $0.selected == "Finder"
                }
                try await Keyboard.type("zz")
                try await wait(
                    for: "macOS is told that nothing is found", in: hako,
                    seen: "\(announcements.texts)"
                ) {
                    announcements.texts == ["見つかりません"]
                }
                try await holds("it is told so once", in: hako, for: .seconds(2)) {
                    announcements.texts.count == 1
                }
            }
        }

        @Test("typing finder lists the Finder, and Enter opens it")
        func finder() async throws {
            // Another app is in front, for Enter to bring the Finder there.
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(japanese, before: before) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("finder")
                try await waitView(hako, "the Finder is listed") {
                    $0.input == "finder" && $0.selected == "Finder"
                }
                // The Finder always runs, and opening it with no window of its
                // own shows one.
                try check(
                    Desktop.finderWindows() == 0, "the Finder shows no window before Enter")
                try check(
                    Desktop.frontmostApp() == "TextEdit", "TextEdit is in front before Enter")
                try await Keyboard.press(.enter)
                try await wait(for: "Enter opens the Finder, which shows a window", in: hako) {
                    Desktop.finderWindows() > 0
                }
                try await wait(for: "the Finder comes to the front", in: hako) {
                    Desktop.isInFront("Finder")
                }
                try await Launcher.waitHidden(hako, "opening the Finder hides the launcher")
                // macOS says it opened after the launcher is hidden, and the record
                // keeps that.
                try await Record.wait(
                    for: "the record says the Finder opened", in: hako,
                    lines: "opened .*Finder\\.app")
            }
        }

        @Test("Tab leaves the keyboard in the input")
        func tab() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("f")
                try await Keyboard.press(.tab)
                try await Keyboard.type("i")
                try await waitView(hako, "typing reaches the input after Tab") {
                    $0.input == "fi"
                }
                try await Keyboard.press(.tab, .maskShift)
                try await Keyboard.type("n")
                try await waitView(hako, "typing reaches the input after Shift+Tab") {
                    $0.input == "fin"
                }
                try await Keyboard.press(.tab)
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher after Tab")
            }
        }

        @Test("a right click on a row does nothing, and one on the input opens its menu")
        func rightClick() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("finder")
                try await waitView(hako, "the Finder is listed") {
                    $0.input == "finder" && $0.selected == "Finder" && $0.whole > 0
                }
                let name = Accessibility.view(of: hako)?.first ?? ""
                let row = try point(
                    Accessibility.middle(ofRow: name, in: hako), "the row of \(name)")
                try await checkRightClicks(on: "a row", at: row, hako) {
                    !Launcher.windows(of: hako).isEmpty
                }
                try await Keyboard.type("x")
                try await waitView(hako, "typing still reaches the input") {
                    $0.input == "finderx"
                }

                // Last, as WebKit selects the word a right click in the input is near.
                let input = try point(
                    Accessibility.inputFrame(in: hako).map { CGPoint(x: $0.midX, y: $0.midY) },
                    "the input")
                try await Pointer.rightClick(at: input)
                try await wait(for: "a right click on the input opens its menu", in: hako) {
                    Menu.isOpen(in: hako)
                }
                try await Keyboard.press(.escape)
                try await wait(for: "Escape closes the menu", in: hako) {
                    !Menu.isOpen(in: hako)
                }
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher after the menu")
            }
        }

        @Test("Hako itself and an app the Finder hides are not listed")
        func leftOut() async throws {
            try await withTestApps(TestApps.init) { apps in
                try apps.make("HakoSeen")
                try apps.make(".HakoHidden")
                try apps.installHako()
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await Keyboard.type("hako")
                    // HakoSeen is found by the same look through the folder, so
                    // once it is listed, the others would be too.
                    try await waitView(hako, "HakoSeen is listed") {
                        $0.input == "hako" && $0.names.contains("HakoSeen")
                    }
                    let names = Accessibility.view(of: hako)?.names ?? []
                    try check(
                        names.contains("HakoSeen") && !names.contains("Hako")
                            && !names.contains { $0.contains("HakoHidden") },
                        "neither Hako nor .HakoHidden is listed (listed: \(names))")
                    say("ok: neither Hako nor .HakoHidden is listed")
                }
            }
        }
    }
}
