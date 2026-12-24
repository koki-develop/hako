import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Only to look at the window.
    @Suite struct BotsLook {
        @Test func compacts() async throws {
            let server = try ModelServer(
                saying: "設定の画面のどこを直しますか？", summary: "<summary>\n\(summary)\n</summary>",
                pause: 12)
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = { _ = try LookedAt(all, server: server) }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await open(hako)
                try await wait(for: "Claude Code is there", in: hako, timeout: .seconds(120)) {
                    (try? BotsWindow.buttonFrame(starting: "Hakoダウンロード", in: hako)) == nil
                }

                try await say("/compact ", "コンテキストを圧縮しています", hako)
                try await Task.sleep(for: .seconds(3))
                try await both("run", hako)
                try await seen("コンテキストを圧縮しました", hako)
                try await both("done", hako)
                let line = try BotsWindow.buttonFrame(starting: "コンテキストを圧縮しました", in: hako)
                try await Pointer.click(at: CGPoint(x: line.minX + 60, y: line.midY))
                try await Pointer.park()
                try await Task.sleep(for: .seconds(1))
                let opened = try BotsWindow.buttonFrame(starting: "コンテキストを圧縮しました", in: hako)
                print("LOOK the line was at \(line), and is at \(opened)")
                try await both("open", hako)
                do {
                    try await say("/compact ", "コンテキストを圧縮できませんでした", hako)
                } catch {
                    print("LOOK it did not fail: \(error)")
                }
                try await both("fail", hako)

                let window = try BotsWindow.frame(of: hako)
                try await Pointer.click(at: CGPoint(x: window.minX + 140, y: window.minY + 143))
                try await seen("ほかに残っていることは？", hako)
                try await say("/clear ", "会話をクリアしました", hako)
                try measure("clear", hako)
                try await both("clear", hako)
                try await say("次は設定の画面を直して", "設定の画面のどこを直しますか？", hako)
                try measure("clear2", hako)
                try await both("clear2", hako)
            }
        }
    }
}

private func measure(_ name: String, _ hako: Hako) throws {
    let line = try BotsWindow.textFrame("会話をクリアしました", in: hako)
    print("LOOK \(name): \(line) in \(try BotsWindow.frame(of: hako))")
    print("LOOK \(name): the box is at \(try BotsWindow.boxFrame(in: hako))")
}

private func say(_ words: String, _ until: String, _ hako: Hako) async throws {
    try await Task.sleep(for: .seconds(1))
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(words, forType: .string)
    try await Keyboard.press(.v, .maskCommand)
    try await Task.sleep(for: .seconds(1))
    try await Keyboard.press(.enter)
    try await Task.sleep(for: .seconds(1))
    // The first one can pick a command of the list above the box.
    if BotsWindow.written(in: hako)?.isEmpty == false {
        print("LOOK Return left \(BotsWindow.written(in: hako) ?? "nothing") for \(until)")
        try await Keyboard.press(.enter)
    }
    try await seen(until, hako)
}

private func seen(_ words: String, _ hako: Hako) async throws {
    try await wait(
        for: "\(words) shows", in: hako, timeout: .seconds(60),
        seen: "\(BotsWindow.texts(in: hako).suffix(20))"
    ) {
        // A line that opens is a button.
        BotsWindow.texts(in: hako).contains { $0.contains(words) }
            || (try? BotsWindow.buttonFrame(starting: words, in: hako)) != nil
    }
    try await Pointer.park()
    try await Task.sleep(for: .seconds(1))
}

private func open(_ hako: Hako) async throws {
    try await showLauncher(hako)
    try await Keyboard.type("hako bots")
    try await waitView(hako, "the launcher finds the Bots") {
        $0.input == "hako bots" && $0.selected == "Hako Bots Hako"
    }
    try await Keyboard.press(.enter)
    try await BotsWindow.waitInFront(hako, "the window of the Bots shows, with the keyboard")
}

private func both(_ name: String, _ hako: Hako) async throws {
    try LookedAt.shoot("\(name)-light", hako)
    try await Appearance.setMode(.dark)
    try await Task.sleep(for: .seconds(1))
    try LookedAt.shoot("\(name)-dark", hako)
    try await Appearance.setMode(.light)
    try await Task.sleep(for: .seconds(1))
}

private let first = [
    (
        "ランチャーを開くと前の検索結果が一瞬見える。直して。あと Tauri を 2.12.1 に上げておいて",
        """
        一覧を空にする前にウィンドウを隠していたのが原因でした。直して PR を出しました。

        [#104 ランチャーを隠す前に一覧を空にする](https://github.example/pull/104)
        """
    )
]

private let more = (1...6).map { _ in
    (
        "ほかに残っていることは？",
        """
        起動直後のテストを足して、もう一度全部のテストを流しました。落ちたものはありません。

        - 検索の一覧
        - 設定の画面
        """
    )
}

private let all = [
    LookedAt.Talk("Hako", first), LookedAt.Talk("ghasec", more),
    LookedAt.Talk("調べもの", [("計算ライブラリを比べて", "比較がまとまりました。")]),
]

private let summary = """
    1. **頼まれたこと**
       ランチャーを開くと前の検索結果が一瞬見える件を直す。Tauri を 2.12.1 に上げる。
    2. **わかったこと**
       一覧を空にする前にウィンドウを隠していた。`launcher/hide.rs` の順番を入れ替えて直した。
    3. **終わったこと**
       - #104 を出した
       - 起動直後のテストを足した
    4. **次にやること**
       Tauri の更新で落ちた `cargo test` を見る。
    """
