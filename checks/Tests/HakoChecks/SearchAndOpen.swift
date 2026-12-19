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
                    $0.input == "テキスト" && $0.drawn > 0
                }
                try await Keyboard.press(.enter)
                try await wait(for: "Enter opens the app in the first row", in: hako) {
                    try Desktop.frontmostApp() == "TextEdit"
                }
                try await Launcher.waitHidden(hako, "opening an app hides the launcher")
                try Desktop.quit("TextEdit")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(
                    hako, "Option+Space shows the launcher after an app was opened")
                try await waitView(hako, "the launcher lists every app again, nothing typed") {
                    $0.input == "" && $0.whole == 8
                }
            }
        }

        @Test("typing finder lists the Finder, and Enter opens it")
        func finder() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await Keyboard.type("finder")
                try await waitView(hako, "the Finder is listed") {
                    $0.input == "finder" && $0.drawn > 0
                }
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
            }
        }
    }
}
