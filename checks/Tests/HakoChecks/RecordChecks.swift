import Foundation
import HakoDriver
import Testing

extension Checks {
    /// What the record keeps when something fails. What every check expects of
    /// the record is checked after each one (see `withHako`).
    @Suite struct RecordChecks {
        /// The app is removed only once the rebuild that listed it is done. The
        /// start asks for one rebuild, and showing the launcher again for the
        /// keyboard asks for one more; it is not shown again before Enter.
        @Test("an app gone when Enter is pressed is recorded, and the keyboard goes back")
        func goneApp() async throws {
            try await withTestApps(TestApps.init) { apps in
                try apps.make("HakoLogGone")
                try await withHako(japanese) { hako in
                    hako.opensAnAppThatFails = true
                    try await Launcher.waitShown(
                        hako, "starting Hako to open an app that will be gone shows the launcher")
                    try await Record.wait(
                        for: "the list of apps is rebuilt after the start", in: hako,
                        lines: "rebuilt the list of apps")
                    let rebuilt = try Record.count("rebuilt the list of apps")
                    _ = try await showAgain(hako)
                    try await Record.wait(
                        for: "the list of apps is rebuilt when the launcher is shown again",
                        in: hako, lines: "rebuilt the list of apps", count: rebuilt + 1)
                    try await Keyboard.type("hakologgone")
                    try await waitView(hako, "the app about to be removed is listed") {
                        $0.input == "hakologgone" && $0.selected == "HakoLogGone"
                    }
                    try apps.remove("HakoLogGone")
                    try await Keyboard.press(.enter)
                    try await Record.wait(
                        for: "the record says the app could not be opened", in: hako,
                        lines:
                            "\\[ERROR\\]\\[hako_lib::apps\\] failed to open an app:"
                            + " macOS could not open .*HakoLogGone\\.app"
                    )
                    try await Record.wait(
                        for: "the record has the failure the page did not handle", in: hako,
                        lines:
                            "\\[ERROR\\]\\[page\\] unhandled rejection:"
                            + " macOS could not open .*HakoLogGone\\.app"
                    )
                    try await Launcher.waitHidden(
                        hako, "an app that could not be opened hides the launcher")
                    // Hako is "hako" or "Hako", as it was started from its executable.
                    try await wait(
                        for: "an app that could not be opened gives the keyboard back", in: hako,
                        seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")"
                    ) {
                        let front = try Desktop.frontmostApp()
                        return !front.isEmpty && front.lowercased() != "hako"
                    }
                }
            }
        }

        /// With a file where the folder of the record goes, Hako cannot keep its
        /// record. It starts all the same, and says why on standard error, where
        /// its record then goes.
        @Test("Hako starts when it cannot keep its record in a file, and says why")
        func recordBlocked() async throws {
            try await withHako(
                before: putFileWhereTheRecordGoes,
                record: .standardError
            ) { hako in
                try await Launcher.waitShown(
                    hako, "Hako starts when it cannot keep its record in a file")
                try await wait(
                    for: "standard error says why the record is not kept", in: hako,
                    seen: "standard error: \(hako.standardErrorText)"
                ) {
                    hako.standardErrorText.contains("could not keep the record in a file")
                }
            }
            try Record.clear()
        }
    }
}

/// Puts a file where the folder of the record goes.
private func putFileWhereTheRecordGoes() throws {
    FileManager.default.createFile(atPath: try Record.folder().path, contents: nil)
}
