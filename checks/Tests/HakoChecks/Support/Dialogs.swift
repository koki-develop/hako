import HakoDriver

/// Waits for one dialog that has all the words.
func waitAlert(_ hako: Hako, _ words: String..., timeout: Duration = patience) async throws {
    try await waitAlert(hako, words, timeout: timeout)
}

/// Waits for one dialog that has all the words.
func waitAlert(_ hako: Hako, _ words: [String], timeout: Duration = patience) async throws {
    try await wait(
        for: "a dialog says \(words.joined(separator: " "))", in: hako, timeout: timeout,
        seen: "the dialogs: \((try? Desktop.alerts()) ?? "could not be read")"
    ) {
        let alerts = ((try? Desktop.alerts()) ?? "").split(separator: "\n")
        return alerts.count == 1 && words.allSatisfy(alerts[0].contains)
    }
}

/// Presses the button of the dialog, and waits until it is gone.
func press(_ button: String, _ hako: Hako) async throws {
    try Desktop.press(button)
    try await wait(for: "\(button) closes the dialog", in: hako) {
        Desktop.hasNoAlerts()
    }
}
