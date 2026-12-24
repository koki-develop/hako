import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Talking to a Bot, with the real Claude Code and a server in the place of the model.
    @Suite struct Bots {
        /// The window shows what was said before, and what is said now goes to Claude Code
        /// and its answer comes back, also to a window that is opened again.
        @Test func talks() async throws {
            let server = try ModelServer(saying: "Fine, **thanks**.")
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(answersBefore, server: server)
            }
            try await withHako(japanese + ["--login"], before: start) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await openBots(hako)
                try await waitText("The last line.", hako, "it shows what was said before")
                // The end of it, above the box to write in.
                let last = try BotsWindow.textFrame("The last line.", in: hako)
                let box = try BotsWindow.boxFrame(in: hako)
                try check(
                    last.maxY < box.minY && box.minY - last.maxY < 80,
                    "the end of the conversation is at \(last), and the box at \(box)")

                NSPasteboard.general.clearContents()
                try await BotsWindow.press("コードをコピー", in: hako)
                try await wait(for: "the code is copied", in: hako) {
                    NSPasteboard.general.string(forType: .string) == "let one = 1\nlet two = 2"
                }

                try await click(box)
                try await Keyboard.type("how are you")
                try await Keyboard.press(.enter)
                try await waitText("how are you", hako, "what is said shows at once")
                // Hako gets Claude Code first, which is a download.
                try await wait(
                    for: "Claude answers", in: hako, timeout: .seconds(120),
                    seen: "\(BotsWindow.texts(in: hako).suffix(5))"
                ) {
                    BotsWindow.texts(in: hako).contains("thanks")
                }

                try BotsWindow.close(hako)
                try await BotsWindow.waitClosed(hako, "the window closes")
                try await openBots(hako)
                try await waitText("thanks", hako, "the window that is opened again has the answer")
            }
        }
    }
}

/// Longer than the window, with one of each thing that there is in Markdown.
private let answersBefore =
    (1...12).map { "Answer \($0) is short." } + [
        """
        ## 直した所

        1. 隠す前に**「一覧」**を空にする
        2. `launcher.rs` の *終わり* を待つ

        ```swift
        let one = 1
        let two = 2
        ```

        | 日 | 回数 |
        | - | - |
        | 24 | 50 |

        - https://a.example/x です

        The last line.
        """
    ]

private func openBots(_ hako: Hako) async throws {
    try await showLauncher(hako)
    try await Keyboard.type("hako bots")
    try await waitView(hako, "the launcher finds the Bots") {
        $0.input == "hako bots" && $0.selected == "Hako Bots Hako"
    }
    try await Keyboard.press(.enter)
    try await BotsWindow.waitInFront(hako, "the window of the Bots shows, with the keyboard")
}

private func waitText(_ text: String, _ hako: Hako, _ what: String) async throws {
    try await wait(for: what, in: hako, seen: "\(BotsWindow.texts(in: hako).suffix(20))") {
        BotsWindow.texts(in: hako).contains(text)
    }
}

private func click(_ frame: CGRect) async throws {
    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
    try await Pointer.park()
}
