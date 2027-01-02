import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The record as one file to be handed on, made from the launcher and from the
    /// settings.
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
                    try await TextEdit.waitInFront(in: hako)
                    try await chooseLog(hako)
                    let file = try await waitFile(hako)
                    try await Launcher.waitHidden(hako, "the Finder takes the launcher's place")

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
                        hako, "ログファイルの作成に失敗しました", "~/Library/Logs/me.koki.hako")
                    let png = FileManager.default.temporaryDirectory.appending(path: "dialog.png")
                    let jpg = FileManager.default.temporaryDirectory.appending(path: "dialog.jpg")
                    try Screen.shootAll(to: png)
                    try run(
                        "/usr/bin/sips",
                        [
                            "-s", "format", "jpeg", "-s", "formatOptions", "60", png.path, "--out",
                            jpg.path,
                        ])
                    var rest = Substring(try Data(contentsOf: jpg).base64EncodedString())
                    while !rest.isEmpty {
                        print("SHOT dialog \(rest.prefix(3000))")
                        rest = rest.dropFirst(3000)
                    }
                    try await Launcher.waitHidden(hako, "the dialog takes the launcher's place")
                    try await press("OK", hako)
                    try await typeInTextEdit("2", hako)
                }
            }
        }

        @Test("the button of the log in the settings makes the file, and the settings stay")
        func madeFromSettings() async throws {
            try Downloads.clear()
            try await withHakoOverTextEdit(japanese) { hako in
                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.pressLog(in: hako)
                _ = try await waitFile(hako)
                try check(
                    SettingsWindow.windows(of: hako).count == 1,
                    "the settings stay behind the Finder")
            }
            try Downloads.clear()
        }

        @Test("a file that cannot be made from the settings is told, and they have the keyboard")
        func notMadeFromSettings() async throws {
            try await Downloads.locked {
                try await withHakoOverTextEdit(japanese) { hako in
                    hako.expectedErrors = [
                        "failed to make a file of the record: could not write it"
                    ]
                    try await WayIn.menuBar.open(hako)
                    try await SettingsWindow.pressLog(in: hako)
                    try await waitAlert(hako, "ログファイルの作成に失敗しました")
                    try await press("OK", hako)
                    try await SettingsWindow.waitInFront(
                        hako, "the settings have the keyboard once the dialog is closed")
                }
            }
        }

        /// Waits until the Finder is in front with the file selected, and gives it.
        private func waitFile(_ hako: Hako) async throws -> URL {
            try await wait(for: "the Finder comes to the front", in: hako) {
                Desktop.isInFront("Finder")
            }
            try await wait(for: "the Finder has one file selected", in: hako) {
                try Desktop.selectedInFinder().count == 1
            }
            let file = try Desktop.selectedInFinder()[0]
            let name = file.lastPathComponent
            try check(
                name.contains(/Hako ログ \d{4}-\d{2}-\d{2} \d{2}\.\d{2}\.\d{2}\.txt/),
                "the file is named by the time: \(name)")
            try check(
                file.deletingLastPathComponent().lastPathComponent == "Downloads",
                "the file is in the downloads folder: \(file.path)")
            return file
        }

        private func chooseLog(_ hako: Hako) async throws {
            try await Keyboard.optionSpace()
            try await Launcher.waitShown(hako, "Option+Space shows the launcher over TextEdit")
            try await Keyboard.paste("ログ", into: hako)
            try await waitView(hako, "the log of Hako is the first found") {
                $0.input == "ログ" && $0.selected == "ログの書き出し Hako"
            }
            try await Keyboard.press(.enter)
        }
    }
}
