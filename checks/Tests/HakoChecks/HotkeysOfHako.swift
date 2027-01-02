import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Giving what Hako does itself a hotkey from the launcher, and what the hotkey does.
    @Suite struct HotkeysOfHako {
        private static let pressed = Pressed.controlOptionK

        @Test("the hotkey of the Bots brings them to the front, wherever they are, and they stay")
        func bots() async throws {
            let server = try ModelServer(saying: "Fine.")
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Said before."], did: [], server: server)
            }
            let pressed = Self.pressed
            try await withHako(["--login"] + japanese, before: start) { hako in
                try await listening(hako)
                try await choose(pressed, for: "Bots", typing: "bots", hako)
                try check(BotsWindow.windows(of: hako).isEmpty, "choosing it opens no Bots")

                try await TextEdit.typeInEmptyDocument("1")
                try await pressed.press()
                try await BotsWindow.waitInFront(hako, "the hotkey opens the Bots")
                try await pressed.press()
                try await holds("they stay in front", in: hako, for: .seconds(2)) {
                    BotsWindow.isInFront(hako)
                }

                try TextEdit.activate()
                try await TextEdit.waitInFront(in: hako)
                try await pressed.press()
                try await BotsWindow.waitInFront(hako, "the hotkey brings them from behind")

                try await BotsWindow.putInTheDock(hako)
                try TextEdit.activate()
                try await TextEdit.waitInFront(in: hako)
                try await pressed.press()
                try await BotsWindow.waitInFront(hako, "the hotkey brings them from the Dock")

                try TextEdit.activate()
                try await TextEdit.waitInFront(in: hako)
                try await showLauncher(hako)
                try await pressed.press()
                try await Launcher.waitHidden(hako, "the hotkey hides the launcher")
                try await BotsWindow.waitInFront(hako, "the Bots are in front after the launcher")
            }
        }

        @Test("while the AI features are off, the hotkey of the Bots asks, as their row does")
        func botsAsk() async throws {
            let pressed = Self.pressed
            try await withHakoOverTextEdit(japanese) { hako in
                try await choose(
                    pressed, for: "Bots", typing: "bots", lacks: " 有効化が必要", enter: "有効化", hako)
                try await pressed.press()
                try await AiWindow.waitAsks(hako)
                try await Keyboard.press(.escape)
                try await AiWindow.waitClosed(hako, "Escape closes the window")
                try check(BotsWindow.windows(of: hako).isEmpty, "the Bots opened all the same")
            }
        }

        @Test("the hotkey of the settings works after Hako starts again, until it is removed")
        func settings() async throws {
            let pressed = Self.pressed
            try await withHakoOverTextEdit(japanese) { hako in
                try await choose(pressed, for: "設定", named: "Hako の設定", typing: "hako", hako)
            }
            let before = { try await TextEdit.typeInEmptyDocument("1") }
            try await withHako(["--login"] + japanese, remembering: true, before: before) { hako in
                try await listening(hako)
                try await pressed.press()
                try await SettingsWindow.waitInFront(hako, "the hotkey opens the settings")
                try SettingsWindow.close(hako)
                try await SettingsWindow.waitClosed(hako, "the button closes the settings")

                try TextEdit.activate()
                try await TextEdit.waitInFront(in: hako)
                try await openActions(
                    of: "設定 Hako \(pressed.name)", typing: "hako", [changeHotkey], hako)
                try await Keyboard.press(.down)
                try await Keyboard.press(.enter)
                try await waitChoice("Hako の設定のホットキー\(pressed.name)\(waiting)", hako)
                try await Keyboard.press(.delete)
                try await waitChoice(nil, hako)
                try await waitView(hako, "the row has no hotkey") { $0.selected == "設定 Hako" }
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher")
                try await pressed.press()
                try await holds("the keys open nothing any more", in: hako, for: .seconds(2)) {
                    SettingsWindow.windows(of: hako).isEmpty
                }
            }
        }

        @Test("the hotkey that looks for an update tells what it found, from another app")
        func updates() async throws {
            let pressed = Self.pressed
            try await withHakoOverTextEdit(japanese) { hako in
                try await choose(
                    pressed, for: "アップデートを確認", named: "アップデートの確認", typing: "check for hako updates",
                    enter: "実行", hako)
                try await pressed.press()
                let told = { (try? Desktop.alerts()) ?? "" }
                try await wait(for: "a dialog says what was found", in: hako, seen: told()) {
                    ["最新です", "があります", "失敗しました"].contains(where: told().contains)
                }
                try await press(told().contains("があります") ? "あとで" : "OK", hako)
            }
        }

        @Test("the hotkey of the log makes the file and shows it in the Finder, from another app")
        func log() async throws {
            let pressed = Self.pressed
            try Downloads.clear()
            try await withHakoOverTextEdit(japanese) { hako in
                try await choose(pressed, for: "ログの書き出し", typing: "log", enter: "実行", hako)
                try await pressed.press()
                _ = try await Checks.LogFile().waitFile(hako)
            }
            try Downloads.clear()
        }

        @Test("the hotkey that restarts Hako does, from another app")
        func restart() async throws {
            let pressed = Self.pressed
            try await withHakoOverTextEdit(japanese) { hako in
                try await choose(
                    pressed, for: "Hako を再起動", named: "Hako の再起動", typing: "restart",
                    enter: "実行", hako)
                try await pressed.press()
                try await hako.waitReplaced("the hotkey restarts Hako")
            }
        }

        @Test("設定を開く shows the page of the feature, and the settings asked for otherwise the first")
        func opensThePage() async throws {
            let history = "クリップボード履歴 Hako シフト コマンド V"
            try await withHakoOverTextEdit(japanese) { hako in
                try await openSettings(of: history, typing: "clip", hako)
                try await SettingsWindow.waitInFront(hako, "設定を開く opens the settings")
                try await SettingsWindow.waitShown(.clipboardHistory, hako, "they open")

                try await openSettings(
                    of: "絵文字と記号 Hako コントロール コマンド スペース", typing: "emoji", hako)
                try await SettingsWindow.waitShown(.emoji, hako, "they are open at another page")
                try await SettingsWindow.waitInFront(hako, "they come forward")

                try SettingsWindow.close(hako)
                try await SettingsWindow.waitClosed(hako, "the button closes the settings")
                try await WayIn.menuBar.open(hako)
                try await SettingsWindow.waitShown(.general, hako, "the menu bar opens them")
            }
        }
    }
}

private func listening(_ hako: Hako) async throws {
    try await Record.wait(
        for: "Hako listens for the hotkeys", in: hako, lines: "registered the global hotkeys")
}

/// Gives the row its first hotkey from the launcher, which is hidden again then. `named` is what
/// the hotkey is called to be of, `lacks` what the row says it cannot do without, and `enter`
/// what Enter does.
private func choose(
    _ pressed: Pressed, for row: String, named: String? = nil, typing typed: String,
    lacks: String = "", enter: String = "開く", _ hako: Hako
) async throws {
    try await openActions(
        of: "\(row) Hako\(lacks)", typing: typed, enter: enter, [setHotkey], hako)
    try await Keyboard.press(.down)
    try await Keyboard.press(.enter)
    try await waitChoice("\(named ?? row) のホットキー\(waiting)", hako)
    try await pressed.press()
    // It is shown for a second, which is too short to look for.
    try await waitChoice(nil, hako)
    try await waitView(hako, "the row has its hotkey") {
        $0.selected == "\(row) Hako \(pressed.name)\(lacks)"
    }
    try await Keyboard.press(.escape)
    try await Launcher.waitHidden(hako, "Escape hides the launcher")
}

/// Shows the launcher, with the row first in its list, and opens what can be done with it.
private func openActions(
    of row: String, typing typed: String, enter: String = "開く", _ actions: [String],
    _ hako: Hako
) async throws {
    try await showLauncher(hako)
    try await Keyboard.type(typed)
    try await waitView(hako, "\(row) is listed first") {
        $0.input == typed && $0.selected == row
    }
    try await Keyboard.press(.k, .maskCommand)
    try await wait(
        for: "Command+K lists what can be done", in: hako,
        seen: "\(Accessibility.actions(in: hako) as Any)"
    ) {
        Accessibility.actions(in: hako) == ["\(enter) リターン"] + actions
    }
}

private func openSettings(of row: String, typing typed: String, _ hako: Hako) async throws {
    try await openActions(of: row, typing: typed, [changeHotkey, "設定を開く"], hako)
    try await Keyboard.press(.down)
    try await Keyboard.press(.down)
    try await Keyboard.press(.enter)
    try await Launcher.waitHidden(hako, "the launcher is hidden for the settings")
}
