import HakoDriver
import Testing

extension Checks {
    /// Finding apps by what is typed, and opening them, with Japanese as the
    /// language.
    @Suite struct SearchAndOpen {
        @Test("the Japanese name of TextEdit lists it, and Enter opens it")
        func japaneseName() async throws {
            try await withHako(japanese) { hako in
                try await Launcher.waitShown(hako, "starting Hako in Japanese shows the launcher")
                let placement = try Launcher.placement(of: hako)
                try await Keyboard.paste("テキスト", into: hako)
                try await Launcher.waitHeight(
                    .list, placement, hako,
                    "the Japanese name of TextEdit lists it, and the launcher grows downwards")
                try await Keyboard.press(.enter)
                try await wait(for: "Enter opens the app in the first row", in: hako) {
                    try Desktop.frontmostApp() == "TextEdit"
                }
                try await Launcher.waitHidden(hako, "opening an app hides the launcher")
                try Desktop.quit("TextEdit")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(
                    hako, "Option+Space shows the launcher after an app was opened")
                try await Launcher.waitHeight(
                    .input, placement, hako, "the launcher shows the input alone again")
            }
        }

        @Test("typing finder lists the Finder, and Enter opens it")
        func finder() async throws {
            try await withHako(japanese) { hako in
                try await Launcher.waitShown(hako, "starting Hako in Japanese shows the launcher")
                let placement = try Launcher.placement(of: hako)
                try await Keyboard.type("finder")
                try await Launcher.waitHeight(.list, placement, hako, "the Finder is listed")
                // Otherwise the Finder in front would not show that Enter opened it.
                let front = try Desktop.frontmostApp()
                try check(front != "Finder", "the Finder is in front before Enter")
                try await Keyboard.press(.enter)
                try await wait(for: "Enter opens the Finder", in: hako) {
                    try Desktop.frontmostApp() == "Finder"
                }
                try await Launcher.waitHidden(hako, "opening the Finder hides the launcher")
                // macOS says it opened after the launcher is hidden, and the record
                // keeps that.
                try await Record.wait(
                    for: "the record says the Finder opened", in: hako,
                    lines: "opened .*Finder\\.app")
                try check(
                    try Record.count("failed to open an app") == 0,
                    "an app that opened was recorded as failed")
            }
        }
    }
}
