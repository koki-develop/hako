import AppKit
import HakoDriver
import Testing

extension Checks {
    @Suite struct BotsLook {
        @Test func first() async throws {
            let server = try ModelServer(saying: "Fine.")
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = { _ = try LookedAt([], server: server) }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await listens(hako)
                try await open(hako)
                try await both("first", hako)
            }
        }

        @Test func talks() async throws {
            let server = try ModelServer(saying: long, pause: 12)
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = { _ = try LookedAt(all, server: server) }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await listens(hako)
                try await open(hako)
                try await Task.sleep(for: .seconds(1))
                for (number, name) in ["usual", "code", "long", "table"].enumerated() {
                    let window = try BotsWindow.frame(of: hako)
                    let row = CGPoint(
                        x: window.minX + 140, y: window.minY + 85 + 58 * Double(number))
                    try await Pointer.click(at: row)
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(1))
                    try await both(name, hako)
                }
                let box = try BotsWindow.boxFrame(in: hako)
                try await Pointer.click(at: CGPoint(x: box.midX, y: box.midY))
                try await Keyboard.type("how are you")
                try LookedAt.shoot("typed-light", hako)
                try await Keyboard.press(.enter)
                try await Task.sleep(for: .seconds(1))
                try LookedAt.shoot("sent-light", hako)
                try await Task.sleep(for: .seconds(5))
                try LookedAt.shoot("thinking-light", hako)
                print("TEXTS \(BotsWindow.texts(in: hako).suffix(6))")
            }
        }
    }
}

private func listens(_ hako: Hako) async throws {
    try await Record.wait(
        for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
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

private let hide = """
    ```rust
    pub fn hide(window: &WebviewWindow) -> tauri::Result<()> {
        window.emit("launcher:clear", ())?;
        wait_for_paint(window, PAINT_TIMEOUT)?;
        window.hide()
    }
    ```
    """

private let all = [
    LookedAt.Talk(
        "Hako",
        [
            (
                "ランチャーを開くと前の検索結果が一瞬見える。直して。あと Tauri を 2.12.1 に上げておいて",
                """
                一覧を空にする前にウィンドウが隠れていたのが原因でした。

                ### 直した所

                1. 隠す前に一覧を空にする
                2. 描き終わるのを待ってから隠す

                \(hide)

                CI の Mac で 50回開いて、前の一覧が残ったのは 0回でした。直す前は 9回です。

                [#104 ランチャーを隠す前に一覧を空にする](https://github.example/pull/104)
                """
            ), ("テストも足して", "足します。Tauri は force push の所で止まっています。"),
        ]),
    LookedAt.Talk(
        "ghasec",
        [
            (
                "直した所だけ見せて",
                """
                隠すのは一覧が空になってからにしました。

                \(hide)

                手元で試すならこれです。

                ```sh
                git fetch origin
                git switch fix/launcher-clear
                cargo run
                ```
                """
            )
        ]), LookedAt.Talk("調べもの", [("計算ライブラリを比べて", long)]),
    LookedAt.Talk(
        "ブログ",
        [
            (
                "下書きを直して",
                """
                下書きを直しました。

                > 毎日使うものほど、細かい所が気になる。

                | ライブラリ | 大きさ | 単位 | 通貨 | 日付の計算 | ライセンス | 最後の更新 |
                | - | -: | - | - | - | - | - |
                | fend-core | 1.2 MB | あり | あり | あり | MIT | 2026-11-02 |
                | rink-core | 3.4 MB | あり | あり | なし | GPL-3.0 | 2026-08-19 |
                | meval | 0.1 MB | なし | なし | なし | Unlicense または MIT | 2018-04-30 |

                - [x] 見出しを短くする
                - [ ] 画像を入れる
                - `const answer = "とても長い一行のコードが文の中にあるときの折り返し"` を直す

                ---

                ~~古い段落~~ は消しました。
                """
            )
        ]),
]

private let long = """
    計算ライブラリは **fend-core** がいちばん合っています。

    ## 選んだ理由

    ランチャーで打つような短い式を、そのまま読めるのが大きいです。「5 feet to cm」や「20% of 350」のような書き方に、こちらで何も足さなくても答えが返ります。通貨の換算はレートを自分で渡す作りなので、いま Hako が持っているレートをそのまま使えます。

    rink-core も同じくらい多くの単位を知っていますが、**GPL-3.0** なので MIT の Hako には入れられません。meval は小さくて速い一方、単位を扱えず、2018年から更新が止まっています。

    ## 気をつけること

    - 大きな数の階乗のように、いつまでも終わらない式があります。`Interrupt` を渡して **50ミリ秒** で打ち切るのがよさそうです
    - 「1/3」の答えは「approx. 0.333」のように英語が付きます。表示する前に取り除きます
    - 全角の数字と記号は読めません。先に半角に直します
      - 「×」と「÷」も同じです
      - 「、」が桁の区切りに使われることは、まずありません

    ## 次にやること

    1. `Cargo.toml` に fend-core を足す
    2. 打ち切りと全角の扱いを入れて、テストを書く
    3. ランチャーの一番上に答えを出す

    くわしい比較は https://github.example/compare にまとめました。ほかに気になる候補があれば、同じ表に足します。
    """
