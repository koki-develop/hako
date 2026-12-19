import HakoDriver
import Testing

extension Checks {
    /// Every app is listed while nothing is typed, and the apps opened from Hako
    /// come first, also after Hako starts again.
    @Suite struct UsedFirst {
        @Test("every app is listed before anything is typed, eight rows tall from the start")
        func everyApp() async throws {
            try await withTestApps(TestApps.thirty) { _ in
                try await withHako(japanese) { hako in
                    // The apps are found in the background after the start.
                    try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                    try await waitView(hako, "every app is listed once the apps are found") {
                        $0.input == "" && $0.whole == 8
                    }
                    let placement = try await showAgain(hako)
                    // At once: the page got the list ready while the launcher was hidden.
                    let frame = Launcher.window(of: hako)?.frame
                    try check(
                        Launcher.isHeight(.eightRows, placement, hako),
                        "the launcher shown again is eight rows tall at once (its frame:"
                            + " \(frame.map { "\($0)" } ?? "none"))")
                    say("ok: the launcher shown again is eight rows tall at once")
                    try await waitView(hako, "every app is listed while nothing is typed") {
                        $0.input == "" && $0.whole == 8 && $0.first == $0.selected
                            && !$0.first.isEmpty
                    }
                }
            }
        }

        @Test("an app opened from Hako comes first, and still does after Hako starts again")
        func openedFirst() async throws {
            try await withTestApps(TestApps.thirty) { apps in
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await Keyboard.type("hakocheck05")
                    try await waitView(hako, "HakoCheck05 is listed") {
                        $0.input == "hakocheck05" && $0.selected == "HakoCheck05"
                    }
                    try await Keyboard.press(.enter)
                    try await apps.waitOpened("HakoCheck05", "Enter opens HakoCheck05")
                    try await Launcher.waitHidden(hako, "opening HakoCheck05 hides the launcher")
                    try await Record.wait(
                        for: "macOS says HakoCheck05 opened", in: hako,
                        lines: "opened .*HakoCheck05\\.app")

                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows the launcher again")
                    try await waitView(hako, "HakoCheck05 comes first while nothing is typed") {
                        $0.input == "" && $0.first == "HakoCheck05" && $0.selected == "HakoCheck05"
                    }
                    try await Keyboard.type("hakocheck")
                    try await waitView(
                        hako, "HakoCheck05 comes first of the test apps, which match as well"
                    ) {
                        $0.input == "hakocheck" && $0.first == "HakoCheck05"
                            && $0.selected == "HakoCheck05"
                    }
                }
                try await withHako(japanese, remembering: true) { hako in
                    _ = try await showAgain(hako)
                    try await waitView(
                        hako, "HakoCheck05 still comes first after Hako starts again"
                    ) {
                        $0.input == "" && $0.first == "HakoCheck05" && $0.selected == "HakoCheck05"
                    }
                    try await Keyboard.press(.enter)
                    try await Record.wait(
                        for: "Enter with nothing typed opens the app listed first", in: hako,
                        lines: "opened .*HakoCheck05\\.app")
                }
            }
        }
    }
}
