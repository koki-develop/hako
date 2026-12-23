import HakoDriver
import Testing

extension Checks {
    /// Opening the panes of System Settings and the settings inside them. Hako is
    /// in Japanese and System Settings in the English of the runner.
    @Suite struct OpenSettings {
        @Test("a pane of System Settings is found by its name, and Enter opens it")
        func pane() async throws {
            try await withHako(japanese) { hako in
                try await waitRead(hako)
                _ = try await showAgain(hako)
                try await Keyboard.paste("ストレージ", into: hako)
                try await waitView(hako, "the pane is listed first, with where it is") {
                    $0.input == "ストレージ" && $0.selected == "ストレージ システム設定"
                }
                try await Keyboard.press(.enter)
                try await waitTitle("Storage", hako)
                try await Launcher.waitHidden(hako, "opening a pane hides the launcher")
                try check(
                    try Desktop.frontmostApp() == "System Settings", "System Settings is in front")
            }
        }

        @Test("a setting inside a pane opens its pane, and comes first after that")
        func inside() async throws {
            func isNightShift(_ row: String) -> Bool {
                row.hasPrefix("Night Shift") && row.hasSuffix("システム設定 › ディスプレイ")
            }
            try await withHako(japanese) { hako in
                try await waitRead(hako)
                _ = try await showAgain(hako)
                try await Keyboard.type("night")
                try await waitView(hako, "the setting is listed, with the pane it is in") {
                    $0.input == "night" && $0.names.contains(where: isNightShift)
                }
                try await Keyboard.type(" shift")
                try await waitView(hako, "the setting is the first one") {
                    $0.input == "night shift" && isNightShift($0.selected)
                }
                try await Keyboard.press(.enter)
                try await waitTitle("Displays", hako)
                try await Record.wait(
                    for: "the record says the setting opened", in: hako,
                    lines: "opened x-apple.systempreferences:com.apple.Displays-Settings")
                try SystemSettings.quit()

                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher again")
                try await waitView(hako, "the setting comes first while nothing is typed") {
                    $0.input == "" && isNightShift($0.first)
                }
            }
        }

        @Test("settings of different panes open where they are")
        func places() async throws {
            func enter(_ name: String, _ place: String, _ hako: Hako) async throws {
                if Launcher.windows(of: hako).isEmpty {
                    try await Keyboard.optionSpace()
                    try await Launcher.waitShown(hako, "the launcher shows for \(name)")
                }
                try await Keyboard.paste(name, into: hako)
                try await waitView(hako, "\(name) is listed first") {
                    $0.input == name && $0.selected == "\(name) \(place)"
                }
                try await Keyboard.press(.enter)
                try await Launcher.waitHidden(hako, "opening \(name) hides the launcher")
            }
            func see(_ what: String) async throws {
                try await Task.sleep(for: .seconds(3))
                say(
                    "PLACE \(what): the title is \(SystemSettings.title() ?? "none"),"
                        + " \(SystemSettings.sheets()) sheets, in front:"
                        + " \(try Desktop.frontmostApp())")
            }
            try await withHako(japanese) { hako in
                try await waitRead(hako)
                _ = try await showAgain(hako)
                try await enter(
                    "アプリケーションにカメラへのアクセスを許可", "システム設定 › プライバシーとセキュリティ", hako)
                try await see("the camera")
                try await enter("サウンド出力", "システム設定 › サウンド", hako)
                try await see("the sound output")
                try await enter("通知", "システム設定", hako)
                try await see("the notifications")
                for (name, place) in [
                    ("DNSサーバ", "システム設定 › ネットワーク"),
                    ("修飾キーをリセット", "システム設定 › キーボード"),
                ] {
                    try await enter(name, place, hako)
                    try await see(name)
                    try await enter("壁紙", "システム設定", hako)
                    try await see("the wallpaper after \(name)")
                    try SystemSettings.open(
                        "x-apple.systempreferences:com.apple.Notifications-Settings.extension")
                    try await see("the notifications with open after \(name)")
                    try await Keyboard.press(.escape)
                    try await see("after Escape")
                    try await enter("壁紙", "システム設定", hako)
                    try await see("the wallpaper after Escape")
                    try await enter(name, place, hako)
                    try await see("\(name) again")
                    do {
                        try SystemSettings.quit()
                        say("PLACE quit with \(name) open")
                    } catch { say("PLACE could not quit: \(error)") }
                    try await enter("壁紙", "システム設定", hako)
                    try await see("the wallpaper after quitting")
                }
            }
        }
    }
}

/// Waits until Hako has read the panes, which the launcher does not wait for. The
/// launcher lists them the next time it is shown.
private func waitRead(_ hako: Hako) async throws {
    try await Record.wait(
        for: "Hako reads the panes of System Settings", in: hako,
        lines: "read the panes of System Settings")
}

private func waitTitle(_ title: String, _ hako: Hako) async throws {
    try await wait(
        for: "System Settings shows \(title)", in: hako,
        seen: "the title: \(SystemSettings.title() ?? "none")"
    ) {
        SystemSettings.title() == title
    }
}
