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
            let places = [
                ("壁紙", "システム設定", ["Wallpaper"], "Wallpaper"),
                ("コンピュータ名", "システム設定 › 情報", ["About"], "Name"),
                (
                    "AirPlayレシーバー", "システム設定 › AirDropおよび連係", ["AirDrop & Continuity"],
                    "AirPlay Receiver"
                ),
                ("視差効果を減らす", "システム設定 › アクセシビリティ", ["Motion"], "Reduce motion"),
                ("音声入力", "システム設定 › キーボード", ["Keyboard"], "Dictation"),
                ("ログイン時に開く", "システム設定 › ログイン項目", ["Login Items"], "Open at Login"),
                ("DNSサーバ", "システム設定 › ネットワーク", ["Network", "Ethernet"], "DNS"),
                (
                    "アプリケーションにカメラへのアクセスを許可", "システム設定 › プライバシーとセキュリティ", ["Camera"],
                    "Camera"
                ),
                ("サウンド出力", "システム設定 › サウンド", ["Sound"], "Output"),
                ("通知", "システム設定", ["Notifications"], "Notifications"),
            ]
            var wrong: [String] = []
            try await withHako(japanese) { hako in
                try await waitRead(hako)
                _ = try await showAgain(hako)
                for (name, place, titles, words) in places {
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
                    let end = ContinuousClock.now + .seconds(8)
                    var opened = false
                    while !opened, ContinuousClock.now < end {
                        opened =
                            titles.contains(SystemSettings.title() ?? "")
                            && SystemSettings.shows(words)
                        try await Task.sleep(for: .milliseconds(200))
                    }
                    let front = try Desktop.frontmostApp()
                    say(
                        "PLACE \(opened ? "ok" : "WRONG") \(name): the title is"
                            + " \(SystemSettings.title() ?? "none"), \(words) in sight:"
                            + " \(SystemSettings.shows(words)), in front: \(front)")
                    if !opened || front != "System Settings" { wrong.append(name) }
                }
                try check(wrong.isEmpty, "not where they are: \(wrong)")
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
