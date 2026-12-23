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
