import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    /// Quitting an app from its row, with Command+K.
    @Suite struct Quit {
        /// The input and its line, the space above the list, one row, and the list of
        /// three actions with the line in it and the space around it.
        private static let withThreeActions: CGFloat = 248

        @Test("Command+K quits the app in front, which then has nothing more to quit")
        func quits() async throws {
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(japanese, before: before) { hako in
                _ = try await showAgain(hako)
                try await openActions(hako, of: "TextEdit", ["終了", "強制終了", setHotkey])
                try await wait(
                    for: "the launcher is as tall as the actions need", in: hako,
                    seen: "\(Launcher.window(of: hako)?.frame ?? .null)"
                ) {
                    Launcher.window(of: hako)?.frame.height == Self.withThreeActions
                }
                try await Keyboard.press(.enter)
                try await waitGone(hako, "Enter quits TextEdit")
                try await Record.wait(
                    for: "the record says TextEdit was asked to quit", in: hako,
                    lines: "\\] Quit for 1 processes of .*TextEdit\\.app")

                try await openActions(hako, of: "TextEdit", [setHotkey])
                try await Keyboard.press(.escape)
                try await wait(for: "Escape closes the list of actions", in: hako) {
                    Accessibility.actions(in: hako) == nil
                }
                try check(
                    Accessibility.view(of: hako)?.input == "textedit",
                    "the text typed is there still")
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape again hides the launcher")
            }
        }

        /// macOS leaves it behind the windows of the app in front.
        @Test("an app behind another comes to the front to ask about what is not saved")
        func asksInFront() async throws {
            let before = {
                try await discardingOnFailure {
                    try await TextEdit.typeInEmptyDocument("1")
                    // One that is in no file yet, which TextEdit asks about.
                    try await Keyboard.press(.n, .maskCommand)
                    try await TextEdit.wait(toHold: "", "TextEdit has a new document")
                    try await Keyboard.type("2")
                    try await TextEdit.wait(toHold: "2", "the new document has the text")
                    try Desktop.activateFinder()
                }
            }
            try await withHako(japanese, before: before) { hako in
                try await discardingOnFailure(hako) {
                    _ = try await showAgain(hako)
                    try check(try Desktop.frontmostApp() == "Finder", "the Finder is in front")
                    try await openActions(hako, of: "TextEdit", ["終了", "強制終了", setHotkey])
                    try await Keyboard.press(.enter)
                    try await Launcher.waitHidden(hako, "choosing an action hides the launcher")
                    try await TextEdit.waitToAskInFront(in: hako)
                    try await Keyboard.press(.delete, .maskCommand)
                    try await waitGone(hako, "TextEdit takes the answer from the keyboard")
                }
            }
        }

        /// As Xcode and its beta have.
        @Test("of two apps with one identifier, the one chosen stops and the other runs on")
        func twins() async throws {
            let twins = {
                let apps = try TestApps()
                for name in ["HakoTwin1", "HakoTwin2"] {
                    try apps.make(name, identifier: "com.example.HakoTwin", stays: true)
                }
                return apps
            }
            try await withTestApps(twins) { apps in
                try await apps.start("HakoTwin1")
                try await apps.start("HakoTwin2")
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await openActions(
                        hako, of: "HakoTwin2", ["終了", "強制終了", setHotkey, uninstall])
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await Launcher.waitHidden(hako, "choosing an action hides the launcher")
                    try await wait(for: "HakoTwin2 stops", in: hako) {
                        !apps.isRunning("HakoTwin2")
                    }
                    try check(apps.isRunning("HakoTwin1"), "HakoTwin1 runs on")
                    try await Record.wait(
                        for: "the record says HakoTwin2 was stopped", in: hako,
                        lines: "\\] ForceQuit for 1 processes of .*HakoTwin2\\.app")

                    try await openActions(hako, of: "HakoTwin2", [setHotkey, uninstall])
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "Escape hides the launcher")
                    try await openActions(
                        hako, of: "HakoTwin1", ["終了", "強制終了", setHotkey, uninstall])
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await wait(for: "HakoTwin1 stops", in: hako) {
                        !apps.isRunning("HakoTwin1")
                    }
                }
            }
        }
    }
}

/// The action that TextEdit lacks, as it comes with macOS.
let uninstall = "アンインストール…"
let setHotkey = "ホットキーを設定…"
/// Of an app that has one.
let changeHotkey = "ホットキーを変更…"

/// Runs what leaves a document in no file unsaved, and discards that document when it
/// fails: TextEdit would ask about it at every quit, and hold up the checks that follow.
private func discardingOnFailure(_ hako: Hako? = nil, _ body: () async throws -> Void)
    async throws
{
    do {
        try await body()
    } catch {
        await attach(Evidence.collect(hako))
        try? TextEdit.activate()
        // Asks when it did not yet.
        try? await Keyboard.press(.w, .maskCommand)
        try? await TextEdit.waitToAskInFront()
        try? await Keyboard.press(.delete, .maskCommand)
        throw error
    }
}

/// Shows the launcher, unless it shows, with the app first in its list and `others`
/// after it, and opens what can be done with it.
func openActions(_ hako: Hako, of app: String, others: Int = 0, _ actions: [String])
    async throws
{
    try await openActions(hako, of: app, others: others) { $0 == actions }
}

/// Does the same, for actions of which not every word is known.
func openActions(
    _ hako: Hako, of app: String, others: Int = 0, until isRight: ([String]) -> Bool
) async throws {
    let typed = app.lowercased()
    if Launcher.windows(of: hako).isEmpty {
        try await Keyboard.optionSpace()
    }
    try await Launcher.waitShown(hako, "the launcher shows")
    try await Keyboard.type(typed)
    try await waitView(hako, "\(app) is listed first, with \(others) others") {
        $0.input == typed && $0.drawn == 1 + others && (others == 0 || $0.selected == app)
    }
    try await Keyboard.press(.k, .maskCommand)
    try await wait(
        for: "Command+K lists what can be done", in: hako,
        seen: "\(Accessibility.actions(in: hako).map(String.init(describing:)) ?? "no list")"
    ) {
        Accessibility.actions(in: hako).map(isRight) == true
    }
}

private func waitGone(_ hako: Hako, _ what: String) async throws {
    try await Launcher.waitHidden(hako, "choosing an action hides the launcher")
    try await wait(for: what, in: hako, seen: "TextEdit runs as \(TextEdit.process() ?? 0)") {
        TextEdit.process() == nil
    }
}
