import AppKit
import HakoDriver
import Testing

extension Checks {
    @Suite struct BotsLook {
        @Test func talks() async throws {
            let server = try ModelServer(saying: long, pause: 12)
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = {
                _ = try LookedAt(all + [all[0]], server: server)
            }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await listens(hako)
                try await open(hako)
                try await Task.sleep(for: .seconds(1))
                for (number, name) in ["usual", "code", "long", "table", "smooth"].enumerated() {
                    let window = try BotsWindow.frame(of: hako)
                    let row = CGPoint(
                        x: window.minX + 140, y: window.minY + 85 + 58 * Double(number))
                    try await Pointer.click(at: row)
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(1))
                    try await both(name, hako)
                }
            }
        }

        @Test func whenScrolling() async throws {
            let server = try ModelServer(saying: "Fine.")
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = {
                _ = try LookedAt([all[2]], server: server)
                try LookedAt.showScrollBars("WhenScrolling")
            }
            defer { try? LookedAt.showScrollBars("Always") }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await listens(hako)
                try await open(hako)
                try await Task.sleep(for: .seconds(2))
                try await both("when-scrolling", hako)
            }
        }

        @Test func steps() async throws {
            let server = try ModelServer(saying: "Fine.")
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = { _ = try LookedAt(stepsBefore, server: server) }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await listens(hako)
                try await open(hako)
                try await Task.sleep(for: .seconds(1))
                func press(_ words: String) async throws {
                    let frame = try BotsWindow.buttonFrame(starting: words, in: hako)
                    try await Pointer.click(at: CGPoint(x: frame.minX + 40, y: frame.midY))
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(1))
                }
                func bot(_ number: Int) async throws {
                    let window = try BotsWindow.frame(of: hako)
                    let row = CGPoint(
                        x: window.minX + 140, y: window.minY + 85 + 58 * Double(number))
                    try await Pointer.click(at: row)
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(1))
                }
                try await both("log", hako)
                try await press("tray.rsを編集し")
                try await both("log-open", hako)
                try await press("cargotest失敗")
                try await both("log-output", hako)
                try await bot(1)
                try await both("mix", hako)
                try await press("2件のコマンドを")
                try await press("cargobuild")
                try await both("mix-open", hako)
                try await bot(2)
                try await press("3件のファイルを")
                try await press("clear.rsを作成")
                try await both("edit-new", hako)
                try await press("clear.rsを作成")
                try await press("launcher.rsを")
                try await both("edit-diff", hako)
                print("TEXTS \(BotsWindow.texts(in: hako).suffix(40))")
            }
        }

        @Test func copies() async throws {
            let server = try ModelServer(saying: "Fine.")
            try await server.start()
            defer { server.stop() }
            let before: () async throws -> Void = {
                _ = try LookedAt([stepsBefore[2]], server: server)
            }
            try await withHako(japanese + ["--login"], before: before) { hako in
                try await listens(hako)
                try await open(hako)
                try await Task.sleep(for: .seconds(1))
                func press(_ words: String) async throws {
                    let frame = try BotsWindow.buttonFrame(starting: words, in: hako)
                    try await Pointer.click(at: CGPoint(x: frame.minX + 40, y: frame.midY))
                    try await Task.sleep(for: .seconds(1))
                }
                try await press("3件のファイルを")
                try await press("launcher.rsを")
                let first = try BotsWindow.textFrame("    clear(window)?;", in: hako)
                let last = try BotsWindow.textFrame("}", in: hako)
                let said = try BotsWindow.textFrame("一覧を空にしてから隠すようにしました。", in: hako)
                print("COPY frames \(first) \(last) \(said)")
                func copied(_ name: String) async throws {
                    try LookedAt.shoot("copy-\(name)", hako)
                    print("COPY \(name) focus \(BotsWindow.focused(in: hako))")
                    NSPasteboard.general.clearContents()
                    try await Keyboard.press(.c, .maskCommand)
                    try await Task.sleep(for: .seconds(2))
                    let text = NSPasteboard.general.string(forType: .string)
                    print("COPY \(name): \(text.debugDescription)")
                }
                let begin = CGPoint(x: first.minX + 1, y: first.midY)
                try await Pointer.click(at: begin)
                try await Pointer.click(at: CGPoint(x: last.maxX + 20, y: last.midY), .maskShift)
                try await copied("shift-far")
                try await Pointer.click(at: begin)
                try await Pointer.click(at: CGPoint(x: last.maxX - 1, y: last.midY), .maskShift)
                try await copied("shift-near")
                try await Pointer.drag(from: begin, to: CGPoint(x: last.maxX + 20, y: last.midY))
                try await copied("drag")
                try await Pointer.drag(
                    from: CGPoint(x: said.minX + 20, y: said.midY),
                    to: CGPoint(x: said.minX + 120, y: said.midY))
                try await copied("said")
                try await Pointer.doubleClick(at: CGPoint(x: said.minX + 20, y: said.midY))
                try await copied("double")
            }
        }

        @Test func asks() async throws {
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
                    use("打った文字も消して", "AskUserQuestion", asked),
                    use("画像も検索したい", "EnterPlanMode", "{}"),
                    use("画像も検索したい", "Write", write),
                    use("画像も検索したい", "ExitPlanMode", "{}"),
                    use("2つ頼んで", start, worker("Tauri を 2.12.1 に更新", "Tauri を更新")),
                    use("2つ頼んで", start, worker("0.5.0 のリリースノート", "リリースノートを更新")),
                    use("Tauri を更新", "Bash", push),
                    use("リリースノートを更新", "Bash", notes),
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
                try await say(0, "push して", "このコマンドの実行を許可しますか？")
                try await both("ask-run", hako)
                try await keys(.up)
                try await both("ask-run-keys", hako)
                try await press("拒否")
                try await both("ask-run-no", hako)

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

                try await say(2, "画像も検索したい。先に計画を見せて", "この計画で進めますか？")
                try await both("ask-plan", hako)
                try await press("修正を依頼")
                try await both("ask-plan-fix", hako)
                try await press("承認")
                try await Task.sleep(for: .seconds(2))
                try await both("ask-plan-go", hako)

                try await say(3, "2つ頼んで", "ワーカーがコマンドの実行の許可を求めています")
                try await Task.sleep(for: .seconds(4))
                try await both("ask-wait", hako)
                print("TEXTS \(BotsWindow.texts(in: hako).suffix(40))")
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

private let stepsBefore = [
    LookedAt.Talk(
        "Hako",
        turns: [
            (
                "Tauri を 2.12.1 に更新して PR を出してください。",
                [
                    .say(#"リリースノートを読みました。Hako で使っている機能に変更はありません。"#),
                    .did(
                        #"Bash"#, #"{"command": "cargo update -p tauri --precise 2.12.1"}"#,
                        #"    Updating crates.io index\#n    Updating tauri v2.11.0 -> v2.12.1"#,
                        #"{"stdout": "    Updating crates.io index\n    Updating tauri v2.11.0 -> v2.12.1", "stderr": ""}"#,
                        4, false),
                    .did(
                        #"Bash"#, #"{"command": "cargo test"}"#,
                        #"error[E0061]: this method takes 2 arguments but 1 argument was supplied\#n  --> src/tray.rs:41:10\#n   |\#n41 |         .icon(icon)\#n   |          ^^^^ argument #2 of type `bool` is missing\#n\#nerror: could not compile `hako` (lib) due to 1 previous error"#,
                        #"{"x": 1}"#, 38, true),
                    .did(
                        #"Edit"#, #"{"file_path": "/a/src/tray.rs"}"#, #"ok"#,
                        #"{"filePath": "/a/src/tray.rs", "structuredPatch": [{"oldStart": 40, "newStart": 40, "lines": ["     TrayIconBuilder::new()", "-        .icon(icon)", "+        .icon(icon, true)", "         .menu(&menu)"]}]}"#,
                        1, false),
                    .did(
                        #"Bash"#, #"{"command": "cargo test"}"#,
                        #"running 734 tests\#ntest result: ok. 734 passed"#,
                        #"{"stdout": "running 734 tests\ntest result: ok. 734 passed", "stderr": ""}"#,
                        72, false),
                    .did(
                        #"Bash"#, #"{"command": "git push -u origin deps/tauri-2.12.1"}"#, #"done"#,
                        #"{"stdout": "done", "stderr": ""}"#, 3, false),
                    .say(
                        #"更新しました。`TrayIconBuilder` の引数が変わっていたので直して、テストは全部通りました。\#n\#n[#96 Tauri を 2.12.1 に更新](https://github.example/pull/96)"#
                    ),
                ]
            )
        ]),
    LookedAt.Talk(
        "ghasec",
        turns: [
            (
                "ビルドできるか見て",
                [
                    .did(
                        #"Read"#, #"{"file_path": "/a/CHANGELOG.md"}"#, #"x"#, #"{"a": 1}"#, 0,
                        false),
                    .did(
                        #"Read"#, #"{"file_path": "/a/README.md"}"#, #"x"#, #"{"a": 1}"#, 0, false),
                    .did(
                        #"Grep"#, #"{"pattern": "fn hide"}"#, #"src/launcher.rs:12"#, #"{"a": 1}"#,
                        0, false),
                    .did(
                        #"Bash"#,
                        #"{"command": "git log --oneline --decorate --graph --all --since='2 weeks ago' -- src-tauri/src/launcher.rs src-tauri/src/tray.rs | head -n 40"}"#,
                        #"* 1c22459 a"#, #"{"stdout": "* 1c22459 a", "stderr": ""}"#, 1, false),
                    .did(
                        #"Bash"#, #"{"command": "cargo build --release"}"#,
                        #"   Compiling crate-000 v1.0.0\#n   Compiling crate-001 v1.1.0\#n   Compiling crate-002 v1.2.0\#n   Compiling crate-003 v1.3.0\#n   Compiling crate-004 v1.4.0\#n   Compiling crate-005 v1.5.0\#n   Compiling crate-006 v1.6.0\#n   Compiling crate-007 v1.7.0\#n   Compiling crate-008 v1.8.0\#n   Compiling crate-009 v1.9.0\#n   Compiling crate-010 v1.10.0\#n   Compiling crate-011 v1.11.0\#n   Compiling crate-012 v1.12.0\#n   Compiling crate-013 v1.13.0\#n   Compiling crate-014 v1.14.0\#n   Compiling crate-015 v1.15.0\#n   Compiling crate-016 v1.16.0\#n   Compiling crate-017 v1.17.0\#n   Compiling crate-018 v1.18.0\#n   Compiling crate-019 v1.19.0\#n   Compiling crate-020 v1.20.0\#n   Compiling crate-021 v1.21.0\#n   Compiling crate-022 v1.22.0\#n   Compiling crate-023 v1.23.0\#n   Compiling crate-024 v1.24.0\#n   Compiling crate-025 v1.25.0\#n   Compiling crate-026 v1.26.0\#n   Compiling crate-027 v1.27.0\#n   Compiling crate-028 v1.28.0\#n   Compiling crate-029 v1.29.0\#n   Compiling crate-030 v1.30.0\#n   Compiling crate-031 v1.31.0\#n   Compiling crate-032 v1.32.0\#n   Compiling crate-033 v1.33.0\#n   Compiling crate-034 v1.34.0\#n   Compiling crate-035 v1.35.0\#n   Compiling crate-036 v1.36.0\#n   Compiling crate-037 v1.37.0\#n   Compiling crate-038 v1.38.0\#n   Compiling crate-039 v1.39.0\#n   Compiling crate-040 v1.40.0\#n   Compiling crate-041 v1.41.0\#n   Compiling crate-042 v1.42.0\#n   Compiling crate-043 v1.43.0\#n   Compiling crate-044 v1.44.0\#n   Compiling crate-045 v1.45.0\#n   Compiling crate-046 v1.46.0\#n   Compiling crate-047 v1.47.0\#n   Compiling crate-048 v1.48.0\#n   Compiling crate-049 v1.49.0\#n   Compiling crate-050 v1.50.0\#n   Compiling crate-051 v1.51.0\#n   Compiling crate-052 v1.52.0\#n   Compiling crate-053 v1.53.0\#n   Compiling crate-054 v1.54.0\#n   Compiling crate-055 v1.55.0\#n   Compiling crate-056 v1.56.0\#n   Compiling crate-057 v1.57.0\#n   Compiling crate-058 v1.58.0\#n   Compiling crate-059 v1.59.0\#n   Compiling crate-060 v1.60.0\#n   Compiling crate-061 v1.61.0\#n   Compiling crate-062 v1.62.0\#n   Compiling crate-063 v1.63.0\#n   Compiling crate-064 v1.64.0\#n   Compiling crate-065 v1.65.0\#n   Compiling crate-066 v1.66.0\#n   Compiling crate-067 v1.67.0\#n   Compiling crate-068 v1.68.0\#n   Compiling crate-069 v1.69.0\#n   Compiling crate-070 v1.70.0\#n   Compiling crate-071 v1.71.0\#n   Compiling crate-072 v1.72.0\#n   Compiling crate-073 v1.73.0\#n   Compiling crate-074 v1.74.0\#n   Compiling crate-075 v1.75.0\#n   Compiling crate-076 v1.76.0\#n   Compiling crate-077 v1.77.0\#n   Compiling crate-078 v1.78.0\#n   Compiling crate-079 v1.79.0\#n    Finished `release` profile [optimized] target(s) in 1m 12s"#,
                        #"{"stdout": "   Compiling crate-000 v1.0.0\n   Compiling crate-001 v1.1.0\n   Compiling crate-002 v1.2.0\n   Compiling crate-003 v1.3.0\n   Compiling crate-004 v1.4.0\n   Compiling crate-005 v1.5.0\n   Compiling crate-006 v1.6.0\n   Compiling crate-007 v1.7.0\n   Compiling crate-008 v1.8.0\n   Compiling crate-009 v1.9.0\n   Compiling crate-010 v1.10.0\n   Compiling crate-011 v1.11.0\n   Compiling crate-012 v1.12.0\n   Compiling crate-013 v1.13.0\n   Compiling crate-014 v1.14.0\n   Compiling crate-015 v1.15.0\n   Compiling crate-016 v1.16.0\n   Compiling crate-017 v1.17.0\n   Compiling crate-018 v1.18.0\n   Compiling crate-019 v1.19.0\n   Compiling crate-020 v1.20.0\n   Compiling crate-021 v1.21.0\n   Compiling crate-022 v1.22.0\n   Compiling crate-023 v1.23.0\n   Compiling crate-024 v1.24.0\n   Compiling crate-025 v1.25.0\n   Compiling crate-026 v1.26.0\n   Compiling crate-027 v1.27.0\n   Compiling crate-028 v1.28.0\n   Compiling crate-029 v1.29.0\n   Compiling crate-030 v1.30.0\n   Compiling crate-031 v1.31.0\n   Compiling crate-032 v1.32.0\n   Compiling crate-033 v1.33.0\n   Compiling crate-034 v1.34.0\n   Compiling crate-035 v1.35.0\n   Compiling crate-036 v1.36.0\n   Compiling crate-037 v1.37.0\n   Compiling crate-038 v1.38.0\n   Compiling crate-039 v1.39.0\n   Compiling crate-040 v1.40.0\n   Compiling crate-041 v1.41.0\n   Compiling crate-042 v1.42.0\n   Compiling crate-043 v1.43.0\n   Compiling crate-044 v1.44.0\n   Compiling crate-045 v1.45.0\n   Compiling crate-046 v1.46.0\n   Compiling crate-047 v1.47.0\n   Compiling crate-048 v1.48.0\n   Compiling crate-049 v1.49.0\n   Compiling crate-050 v1.50.0\n   Compiling crate-051 v1.51.0\n   Compiling crate-052 v1.52.0\n   Compiling crate-053 v1.53.0\n   Compiling crate-054 v1.54.0\n   Compiling crate-055 v1.55.0\n   Compiling crate-056 v1.56.0\n   Compiling crate-057 v1.57.0\n   Compiling crate-058 v1.58.0\n   Compiling crate-059 v1.59.0\n   Compiling crate-060 v1.60.0\n   Compiling crate-061 v1.61.0\n   Compiling crate-062 v1.62.0\n   Compiling crate-063 v1.63.0\n   Compiling crate-064 v1.64.0\n   Compiling crate-065 v1.65.0\n   Compiling crate-066 v1.66.0\n   Compiling crate-067 v1.67.0\n   Compiling crate-068 v1.68.0\n   Compiling crate-069 v1.69.0\n   Compiling crate-070 v1.70.0\n   Compiling crate-071 v1.71.0\n   Compiling crate-072 v1.72.0\n   Compiling crate-073 v1.73.0\n   Compiling crate-074 v1.74.0\n   Compiling crate-075 v1.75.0\n   Compiling crate-076 v1.76.0\n   Compiling crate-077 v1.77.0\n   Compiling crate-078 v1.78.0\n   Compiling crate-079 v1.79.0\n    Finished `release` profile [optimized] target(s) in 1m 12s", "stderr": ""}"#,
                        75, false),
                    .say(#"ビルドできました。次にテストを書きます。"#),
                    .did(
                        #"Grep"#, #"{"pattern": "wait_for_paint"}"#, #"src/launcher.rs:12"#,
                        #"{"a": 1}"#, 0, false),
                    .say(#"`wait_for_paint` を使っている所は1つでした。"#),
                    .did(
                        #"Bash"#, #"{"command": "bun run test"}"#, #"ok"#,
                        #"{"stdout": "ok", "stderr": ""}"#, 9, false),
                    .say(#"全部通りました。"#),
                ]
            )
        ]),
    LookedAt.Talk(
        "調べもの",
        turns: [
            (
                "前の一覧が見えないようにして",
                [
                    .did(
                        #"Write"#, #"{"file_path": "/a/src/clear.rs"}"#, #"ok"#,
                        #"{"type": "create", "filePath": "/a/src/clear.rs", "content": "use tauri::WebviewWindow;\n\n/// Empties the list before the window hides.\npub fn clear(window: &WebviewWindow) -> tauri::Result<()> {\n    window.emit(\"launcher:clear\", ())?;\n    Ok(())\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn is_empty() {\n        assert!(list().is_empty());\n    }\n}\n", "structuredPatch": []}"#,
                        1, false),
                    .did(
                        #"Edit"#, #"{"file_path": "/a/src/launcher.rs"}"#, #"ok"#,
                        #"{"filePath": "/a/src/launcher.rs", "structuredPatch": [{"oldStart": 12, "newStart": 12, "lines": [" pub fn hide(window: &WebviewWindow) -> tauri::Result<()> {", "-    window.hide()", "+    clear(window)?;", "+    wait_for_paint(window, PAINT_TIMEOUT)?;", "+    window.hide()", " }"]}, {"oldStart": 88, "newStart": 91, "lines": ["     fn stays_empty() {", "-        let list = shown_after_opening_the_window_again_and_waiting_for_it(Duration::from_millis(500), Which::Second);", "+        let list = shown();", "         assert!(list.is_empty());"]}]}"#,
                        1, false),
                    .did(
                        #"Edit"#, #"{"file_path": "/a/src/lib.rs"}"#, #"ok"#,
                        #"{"filePath": "/a/src/lib.rs", "structuredPatch": [{"oldStart": 3, "newStart": 3, "lines": [" mod apps;", "+mod clear;", " mod commands;"]}]}"#,
                        1, false),
                    .say(#"一覧を空にしてから隠すようにしました。"#),
                ]
            )
        ]),
]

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
