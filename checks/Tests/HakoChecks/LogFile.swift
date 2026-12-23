import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The record as one file, made from the launcher to be handed on.
    @Suite struct LogFile {
        @Test("Enter on the log of Hako makes a file of it and shows it in the Finder")
        func made() async throws {
            try await withTestApps(TestApps.init) { apps in
                try apps.make("HakoCheckHome")
                try Downloads.clear()
                try await withHakoOverTextEdit(japanese) { hako in
                    // An app in the home folder, for the record to have a path
                    // with the name of the user.
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "Option+Space shows the launcher")
                    try await Keyboard.type("hakocheckhome")
                    try await waitView(hako, "the app in the home folder is listed") {
                        $0.selected == "HakoCheckHome"
                    }
                    try await Keyboard.press(.enter)
                    try await Record.wait(
                        for: "the record has the app without the home folder", in: hako,
                        lines: "opened ~/Applications/HakoCheckHome\\.app")
                    try await Launcher.waitHidden(hako, "opening the app hides the launcher")

                    try TextEdit.activate()
                    try await wait(for: "TextEdit is in front", in: hako) {
                        try Desktop.frontmostApp() == "TextEdit"
                    }
                    try await chooseLog(hako)
                    try await wait(for: "the Finder comes to the front", in: hako) {
                        try Desktop.frontmostApp() == "Finder"
                    }
                    try await Launcher.waitHidden(hako, "the Finder takes the launcher's place")
                    try await wait(for: "the Finder has one file selected", in: hako) {
                        try Desktop.selectedInFinder().count == 1
                    }

                    let file = try Desktop.selectedInFinder()[0]
                    let name = file.lastPathComponent
                    try check(
                        name.contains(
                            /Hako ログ \d{4}-\d{2}-\d{2} \d{2}\.\d{2}\.\d{2}\.txt/),
                        "the file is named by the time: \(name)")
                    try check(
                        file.deletingLastPathComponent().lastPathComponent == "Downloads",
                        "the file is in the downloads folder: \(file.path)")
                    let text = try String(contentsOf: file, encoding: .utf8)
                    let hakoAndMac =
                        "Hako \(try HakoApp.version()) (\(HakoApp.commit))\nmacOS "
                    try check(
                        text.hasPrefix(hakoAndMac),
                        "the file starts with which Hako and macOS it is of")
                    try check(
                        text.contains("opened ~/Applications/HakoCheckHome.app"),
                        "the file has what the record has")
                    try check(
                        !text.contains(FileManager.default.homeDirectoryForCurrentUser.path),
                        "the file does not have the home folder")
                }
                try Downloads.clear()
            }
        }

        /// Whether the keyboard went back is told by where typed text lands.
        @Test("a file that cannot be made is told in a dialog, and the keyboard goes back")
        func notMade() async throws {
            try await Downloads.locked {
                try await withHakoOverTextEdit(japanese) { hako in
                    hako.expectedErrors = [
                        "failed to make a file of the record: could not write it"
                    ]
                    try await chooseLog(hako)
                    try await waitAlert(
                        hako, "ログのファイルを作れませんでした", "~/Library/Logs/me.koki.hako")
                    try await Launcher.waitHidden(hako, "the dialog takes the launcher's place")
                    try await press("OK", hako)
                    try await Keyboard.type("2")
                    try await TextEdit.wait(
                        toHold: "12", in: hako, "the keyboard goes back to TextEdit")
                }
            }
        }

        private func chooseLog(_ hako: Hako) async throws {
            try await Keyboard.optionSpace()
            try await Launcher.waitShown(hako, "Option+Space shows the launcher over TextEdit")
            try await Keyboard.paste("ログ", into: hako)
            try await waitView(hako, "the log of Hako is the first found") {
                $0.input == "ログ" && $0.selected == "Hako のログ"
            }
            try await Keyboard.press(.enter)
        }
    }
}
