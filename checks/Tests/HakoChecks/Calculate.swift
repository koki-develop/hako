import HakoDriver
import Testing

extension Checks {
    /// Calculating what is typed. How text is read as a calculation is for the
    /// unit tests: what is checked here is the way from the page to the clipboard.
    @Suite struct Calculate {
        @Test(
            "Enter copies the answer of a conversion, to paste in the app before",
            arguments: 1...1)
        func copies(_ round: Int) async throws {
            try await withHakoOverTextEdit { hako in
                print("--- round \(round)")
                print("in front: " + (try run("/usr/bin/lsappinfo", ["front"])))
                let busy = try run("/bin/ps", ["-Aro", "%cpu,pid,comm"])
                print(busy.split(separator: "\n").prefix(12).joined(separator: "\n"))
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                try await Keyboard.paste("10 inch to cm", into: hako)
                try await waitView(hako, "the answer is in the first row, and selected") {
                    $0.input == "10 inch to cm" && $0.names.first == "25.4 cm"
                        && $0.selected == "25.4 cm"
                }
                try await Keyboard.press(.enter)
                try await Launcher.waitHidden(hako, "copying the answer hides the launcher")
                try await Keyboard.press(.v, .maskCommand)
                try await TextEdit.wait(
                    toHold: "125.4 cm", in: hako, "TextEdit has the keyboard and gets the answer")
                try check(
                    try Record.text()?.contains("25.4") == false, "the record has no answer")
            }
        }
    }
}
