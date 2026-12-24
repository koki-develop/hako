import AppKit
import HakoDriver
import Testing

extension Checks {
    @Suite struct BotsLook {
        @Test func signin() async throws { try await look(["signin"]) }
        @Test func slash() async throws { try await look(["slash"]) }
        @Test func enter() async throws { try await look(["make", "run", "busy"]) }
        @Test func broke() async throws { try await look(["wait", "broke"]) }

        private func look(_ stages: [String]) async throws {
            let folder = FileManager.default.temporaryDirectory.path
            func worker(_ title: String, _ prompt: String) -> String {
                #"{"title":"\#(title)","folder":"\#(folder)","prompt":"\#(prompt)","in_place":true}"#
            }
            func run(_ command: String, _ description: String) -> String {
                #"{"command":"\#(command)","description":"\#(description)"}"#
            }
            let push = run(
                "git push --force-with-lease origin deps/tauri-2.12.1", "rebase したブランチを push する")
            let notes = run("gh release edit v0.5.0 --notes-file notes.md", "0.5.0 のリリースノートを書き換える")
            let write = #"{"file_path":"PLANFILE","content":"\#(planned)"}"#
            func use(_ when: String, _ tool: String, _ input: String) -> ModelServer.Use {
                .init(when: "\"text\":\"\(when)", tool: tool, input: input)
            }
            let start = "mcp__hako__start_worker"
            let server = try ModelServer(
                saying: "はい、わかりました。",
                uses: [
                    use("push して", "Bash", push),
                    use("もう一度 push", "Bash", push),
                    use("打った文字も消して", "AskUserQuestion", asked),
                    use("画像も検索したい", "EnterPlanMode", "{}"),
                    use("画像も検索したい", "Write", write),
                    use("画像も検索したい", "ExitPlanMode", "{}"),
                    use("2つ頼んで", start, worker("Tauri を 2.12.1 に更新", "Tauri を更新")),
                    use("2つ頼んで", start, worker("0.5.0 のリリースノート", "リリースノートを更新")),
                    use("Tauri を更新", "Bash", push),
                    use("リリースノートを更新", "Bash", notes),
                    .init(when: "\"content\":\"Tauri を更新", tool: "Bash", input: push),
                    .init(when: "\"content\":\"リリースノートを更新", tool: "Bash", input: notes),
                ])
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = { _ = try LookedAt(all, server: server) }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await listens(hako)
                try await open(hako)
                func say(_ bot: Int, _ words: String, _ until: String) async throws {
                    let window = try BotsWindow.frame(of: hako)
                    let row = CGPoint(x: window.minX + 140, y: window.minY + 85 + 58 * Double(bot))
                    try await Pointer.click(at: row)
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(1))
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(words, forType: .string)
                    try await Keyboard.press(.v, .maskCommand)
                    try await Keyboard.press(.enter)
                    try await wait(
                        for: "\(until) shows", in: hako,
                        seen: "\(BotsWindow.texts(in: hako).suffix(20))"
                    ) { BotsWindow.texts(in: hako).contains { $0.contains(until) } }
                    try await Task.sleep(for: .seconds(2))
                }
                func press(_ words: String) async throws {
                    let frame = try BotsWindow.buttonFrame(starting: words, in: hako)
                    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(1))
                }
                func keys(_ keys: Key...) async throws {
                    for key in keys { try await Keyboard.press(key) }
                    try await Task.sleep(for: .seconds(1))
                }
                func menu(_ bot: Int) async throws {
                    let window = try BotsWindow.frame(of: hako)
                    try await Pointer.rightClick(
                        at: CGPoint(x: window.minX + 140, y: window.minY + 85 + 58 * Double(bot)))
                    try await Task.sleep(for: .seconds(1))
                }
                func tell(_ when: String) {
                    let all = BotsWindow.texts(in: hako)
                    print("KEYS \(when) \(all.filter { $0.hasPrefix("KEYS") })")
                    print("FOCUS \(when) \(BotsWindow.focused(in: hako))")
                    print("TEXTS \(when) \(all.filter { !$0.hasPrefix("KEYS") }.suffix(25))")
                }
                /// Goes on with the next one, as a run on a Mac takes long.
                func stage(_ name: String, _ look: () async throws -> Void) async throws {
                    guard stages.contains(name) else { return }
                    do { try await look() } catch {
                        print("STAGE \(name) failed: \(error)")
                        tell(name)
                        try await both("failed-\(name)", hako)
                        try await keys(.escape)
                    }
                }
                try await wait(for: "Claude Code is there", in: hako, timeout: .seconds(120)) {
                    (try? BotsWindow.buttonFrame(starting: "Hakoダウンロード", in: hako)) == nil
                }
                try await stage("slash") {
                    try await say(0, "こんにちは", "はい、わかりました。")
                    try await Keyboard.type("/compact")
                    try await Task.sleep(for: .seconds(3))
                    try await both("slash", hako)
                    tell("slash")
                    try await Keyboard.press(.enter)
                    try await Task.sleep(for: .seconds(1))
                    try await both("slash-picked", hako)
                    tell("slash-picked")
                }
                try await stage("make") {
                    try await BotsWindow.press("Bot を作る", in: hako)
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(1))
                    try await both("make", hako)
                    try await Keyboard.type("notes")
                    try await both("make-named", hako)
                    try await keys(.escape)
                    try await menu(1)
                    try await both("menu", hako)
                    try await keys(.enter)
                    try await both("rename", hako)
                    try await keys(.escape)
                    try await menu(1)
                    try await keys(.down, .enter)
                    try await both("delete", hako)
                    try await keys(.escape)
                }
                try await stage("run") {
                    try await say(0, "push して", "このコマンドの実行を許可しますか？")
                    try await both("ask-run", hako)
                    try await keys(.up)
                    try await both("ask-run-keys", hako)
                    try await press("拒否")
                    try await both("ask-run-no", hako)
                }
                try await stage("choose") {
                    try await say(1, "打った文字も消して", "打った文字も閉じたら消しますか？")
                    try await both("ask-first", hako)
                    try await keys(.up, .up, .up, .enter)
                    try await keys(.enter, .down, .enter)
                    try await both("ask-several", hako)
                    try await keys(.down, .down, .enter)
                    try await keys(.enter)
                    try await both("ask-last", hako)
                    try await keys(.enter)
                    try await Task.sleep(for: .seconds(2))
                    try await both("ask-sent", hako)
                }
                try await stage("plan") {
                    try await say(2, "画像も検索したい。先に計画を見せて", "この計画で進めますか？")
                    try await both("ask-plan", hako)
                    try await press("修正を依頼")
                    try await both("ask-plan-fix", hako)
                    try await press("承認")
                    try await Task.sleep(for: .seconds(2))
                    try await both("ask-plan-go", hako)
                }
                try await stage("wait") {
                    try await say(3, "2つ頼んで", "ワーカーがコマンドの実行の許可を求めています")
                    try await Task.sleep(for: .seconds(4))
                    try await both("ask-wait", hako)
                }
                try await stage("broke") {
                    try await say(0, "もう一度 push して", "このコマンドの実行を許可しますか？")
                    try killClaudeCode()
                    try await seen("異常終了しました", hako)
                    try await both("fail-broke", hako)
                    try breakSettings()
                    try await press("再開")
                    try await seen("permissions.allow", hako)
                    try await both("fail-settings", hako)
                }
                try await stage("signin") {
                    try signOut(server)
                    try await say(0, "サインインしていない", "サインインが必要です")
                    try await both("fail-signin", hako)
                    try signIn()
                    let since = ContinuousClock.now
                    for number in 1...6 {
                        try await say(0, "サインインした\(number)", "サインインした\(number)")
                        try await Task.sleep(for: .seconds(6))
                        let texts = BotsWindow.texts(in: hako)
                        let isOut = texts.contains { $0.contains("サインインが必要です") }
                        print("SIGNIN \(number) \(isOut) after \(ContinuousClock.now - since)")
                        if !isOut { break }
                    }
                    try await both("signed-in", hako)
                }
                try await stage("busy") {
                    try await say(1, "混んでいる", "混み合っています")
                    try await both("fail-busy", hako)
                }
                tell("end")
            }
        }
    }
}

private func listens(_ hako: Hako) async throws {
    try await Record.wait(
        for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
}

private func seen(_ words: String, _ hako: Hako) async throws {
    try await wait(
        for: "\(words) shows", in: hako, seen: "\(BotsWindow.texts(in: hako).suffix(20))"
    ) { BotsWindow.texts(in: hako).contains { $0.contains(words) } }
    try await Pointer.park()
    try await Task.sleep(for: .seconds(1))
}

/// Every Claude Code that Hako started.
private func killClaudeCode() throws {
    let kill = Process()
    kill.executableURL = URL(filePath: "/usr/bin/pkill")
    kill.arguments = ["-9", "-f", "stream-json"]
    try kill.run()
    kill.waitUntilExit()
}

/// Claude Code asks for no key then, but for someone who is signed in.
private func signOut(_ server: ModelServer) throws {
    let file = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: ".claude/settings.json")
    let settings = [
        "env": [
            "ANTHROPIC_BASE_URL": server.address, "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        ]
    ]
    try JSONSerialization.data(withJSONObject: settings).write(to: file)
}

/// As Claude Code keeps it, with a token that nobody gave out.
private func signIn() throws {
    let kept =
        #"{"claudeAiOauth":{"accessToken":"none","refreshToken":"none","expiresAt":9999999999999,"scopes":["user:inference","user:profile"],"subscriptionType":"max"}}"#
    let add = Process()
    add.executableURL = URL(filePath: "/usr/bin/security")
    add.arguments = [
        "add-generic-password", "-U", "-s", "Claude Code-credentials", "-a", NSUserName(), "-w",
        kept,
    ]
    try add.run()
    add.waitUntilExit()
    print("SIGNIN security ended with \(add.terminationStatus)")
}

private func breakSettings() throws {
    let file = FileManager.default.homeDirectoryForCurrentUser
        .appending(path: ".claude/settings.json")
    let broken = #"{"permissions":{"allow":"Bash(ls *)","defaultMode":"always"}}"#
    try Data(broken.utf8).write(to: file)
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

private let planned =
    #"## 画像の中の文字で履歴を探す\n\n1. 画像をコピーしたときに、中の文字を Vision で読み取る\n2. 読み取った文字を `history` の行に足して、暗号化して保存する\n3. 文字の履歴と同じ検索で、画像も見つかるようにする\n\n保存済みの画像は、次に Hako を起動したときに少しずつ読み取ります。"#

private let asked = """
    {"questions":[
    {"question":"打った文字も閉じたら消しますか？","header":"文字","multiSelect":false,"options":[
    {"label":"消す","description":"次に開くと空になっている"},
    {"label":"残す","description":"次に開いても同じ文字が入っている"},
    {"label":"5分だけ残す","description":"すぐに開き直したときだけ残っている"}]},
    {"question":"どの macOS で確かめますか？","header":"macOS","multiSelect":true,"options":[
    {"label":"macOS 26","description":"手元の Mac"},{"label":"macOS 27","description":"CI の Mac"}]},
    {"question":"同じ不具合を見つけるテストも足しますか？","header":"テスト","multiSelect":false,"options":[
    {"label":"足す","description":"CI の時間が少し延びる"},{"label":"足さない","description":"直すだけ"}]}]}
    """
