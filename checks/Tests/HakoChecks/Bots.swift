import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Talking to a Bot, with the real Claude Code and a server in the place of the model.
    @Suite struct Bots {
        /// The window shows what was said before, and what is said now goes to Claude Code
        /// and its answer comes back, also to a window that is opened again.
        @Test func talks() async throws {
            let asked = FileManager.default.temporaryDirectory.appending(path: "asked-\(UUID())")
            defer { try? FileManager.default.removeItem(at: asked) }
            let input = #"{"command":"touch \#(asked.path)","description":"Make a file"}"#
            let folder = asked.deletingLastPathComponent().path
            let task = #"{"title":"ログイン","folder":"\#(folder)","prompt":"Look at it."}"#
            let server = try ModelServer(
                saying: "Fine, **thanks**.",
                uses: [
                    .init(when: "make a file", tool: "Bash", input: input),
                    .init(when: "ask a worker", tool: "mcp__hako__start_worker", input: task),
                ])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(answersBefore, did: didBefore, server: server)
            }
            try await withHako(japanese + ["--login"], before: start) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await openBots(hako)
                try await waitText("The last line.", hako, "it shows what was said before")
                // The end of it, above the box to write in. Hako gets Claude Code first, which
                // is a download, and says so between the two.
                let box = try BotsWindow.boxFrame(in: hako)
                let last = { try BotsWindow.textFrame("The last line.", in: hako) }
                try await wait(
                    for: "the end of the conversation is above the box at \(box)", in: hako,
                    timeout: .seconds(120), seen: "it is at \(String(describing: try? last()))"
                ) {
                    let space = box.minY - (try last()).maxY
                    return space > 0 && space < 80
                }

                try await showsAnImage(hako)

                NSPasteboard.general.clearContents()
                try await BotsWindow.press("コードをコピー", in: hako)
                try await wait(for: "the code is copied", in: hako) {
                    NSPasteboard.general.string(forType: .string) == "let one = 1\nlet two = 2"
                }

                try await opensWhatWasDone(hako)

                // The press on the Bot that is open leaves the keyboard in the box.
                try await click(box)
                try await click(try BotsWindow.buttonFrame(starting: "Hako", in: hako))
                try await Keyboard.type("how are you")
                try await Keyboard.press(.enter)
                try await waitText("how are you", hako, "what is said shows at once")
                try await wait(
                    for: "Claude answers", in: hako, timeout: .seconds(120),
                    seen: "\(BotsWindow.texts(in: hako).suffix(5))"
                ) {
                    BotsWindow.texts(in: hako).contains("thanks")
                }

                try await offersAfterASlash(hako)
                try await attaches(hako)

                try await Keyboard.type("make a file")
                try await Keyboard.press(.enter)
                try await asksFirst(hako, asked)

                try await talksToWorker(hako)

                try BotsWindow.close(hako)
                try await BotsWindow.waitClosed(hako, "the window closes")
                try await openBots(hako)
                try await waitText("thanks", hako, "the window that is opened again has the answer")

                try await makesAnother(hako)
                try await setsUp(hako)
                try await deletes(hako, try #require(talked))
            }
        }

        /// For one run: the lines of the Bots that a Bot made and changed.
        @Test func picturesForOnce() async throws {
            let server = try ModelServer(saying: "Fine, **thanks**.", uses: [])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(
                    ["レビューの Bot を作って、少し直しました。"], did: didToBots, server: server)
                try moreBots()
            }
            let looks = [
                ("light", MacLook(.light, .white)), ("dark", MacLook(.dark, .black)),
            ]
            try await withHako(japanese + ["--login"], look: looks[0].1, before: start) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await openBots(hako)
                try await waitText(
                    "レビューの Bot を作って、少し直しました。", hako, "it shows what was said before")
                try await wait(for: "the box is there", in: hako, timeout: .seconds(120)) {
                    (try? BotsWindow.boxFrame(in: hako)) != nil
                }
                try await Task.sleep(for: .seconds(2))
                for (name, look) in looks {
                    try await Appearance.set(look)
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(2))
                    try shoot("closed-\(name)", hako)
                }
                for line in ["Bot「レビュー」を更新しました", "Bot「調べもの」の名前を"] {
                    try await click(try BotsWindow.buttonFrame(starting: line, in: hako))
                    try await Task.sleep(for: .seconds(1))
                }
                for (name, look) in looks {
                    try await Appearance.set(look)
                    try await Pointer.park()
                    try await Task.sleep(for: .seconds(2))
                    try shoot("open-\(name)", hako)
                }
                let gear = try BotsWindow.buttonFrame(starting: "「レビュー」の設定", in: hako)
                try await Pointer.move(to: CGPoint(x: gear.midX, y: gear.midY))
                try await Task.sleep(for: .seconds(1))
                try shoot("over-dark", hako)
                try await click(gear)
                try await Task.sleep(for: .seconds(2))
                try shoot("setup-dark", hako)
            }
        }
    }
}

/// An image in what was said shows large, and only while the page can read it, until Escape
/// is pressed.
private func showsAnImage(_ hako: Hako) async throws {
    try await BotsWindow.press("画像1、画像", in: hako)
    try await waitFocused("画像1、画像", hako)
    try await holds("the image shows large", in: hako, for: .seconds(1)) {
        BotsWindow.focused(in: hako) == "画像1、画像"
    }
    try await Keyboard.press(.escape)
    try await wait(for: "the image is gone", in: hako, seen: BotsWindow.focused(in: hako)) {
        BotsWindow.focused(in: hako) != "画像1、画像"
    }
}

/// The line of what was done opens to a list, and each row to what came out, which shows
/// above the box to write in.
private func opensWhatWasDone(_ hako: Hako) async throws {
    let all = "notes.txtを編集し、1件のコマンドを実行しました"
    try await click(try BotsWindow.buttonFrame(starting: all, in: hako))
    let command = try await waitButton("seq200", hako)
    try await click(command)
    try await waitButton("出力をコピー", hako)
    // The box to write in is over the end of the conversation.
    let box = try BotsWindow.boxFrame(in: hako)
    let copy = try BotsWindow.buttonFrame(starting: "出力をコピー", in: hako)
    let open = try BotsWindow.buttonFrame(starting: "seq200", in: hako)
    try check(copy.maxY + 150 < box.minY, "the output at \(copy) is behind the box at \(box)")
    NSPasteboard.general.clearContents()
    try await BotsWindow.press("出力をコピー", in: hako)
    try await wait(for: "the output is copied", in: hako) {
        NSPasteboard.general.string(forType: .string)?.hasSuffix("\n200") == true
    }
    try await click(open)

    try await click(try await waitButton("notes.txtを編集しました", hako))
    try await waitText("three", hako, "it shows what changed")
    let first = try BotsWindow.textFrame("one", in: hako)
    let last = try BotsWindow.textFrame("three", in: hako)
    try check(last.maxY < box.minY, "what changed at \(last) is behind the box at \(box)")
    try await Pointer.drag(
        from: CGPoint(x: first.minX + 1, y: first.midY),
        to: CGPoint(x: last.maxX + 20, y: last.midY))
    NSPasteboard.general.clearContents()
    try await Keyboard.press(.c, .maskCommand)
    // Without the numbers and the signs of the lines.
    try await wait(
        for: "the lines are copied", in: hako,
        seen: "\(NSPasteboard.general.string(forType: .string) ?? "nothing")"
    ) {
        let text = NSPasteboard.general.string(forType: .string)
        return text?.trimmingCharacters(in: .newlines) == "one\n\nthree"
    }
}

/// What there is after a slash shows right above the box, VoiceOver is told of the
/// selected row, and Return only puts it into the box.
private func offersAfterASlash(_ hako: Hako) async throws {
    try await Keyboard.type("/compact")
    try await wait(
        for: "the row of the command is selected", in: hako,
        seen: "\(BotsWindow.offered(in: hako)?.name ?? "none") in \(BotsWindow.texts(in: hako))"
    ) { BotsWindow.offered(in: hako)?.name.hasPrefix("/compact") == true }
    let row = try #require(BotsWindow.offered(in: hako)).frame
    let box = try BotsWindow.boxFrame(in: hako)
    try check(
        row.maxY < box.minY && box.minY - row.maxY < 80,
        "the row is at \(row), and the box at \(box)")
    try await Keyboard.press(.enter)
    try await wait(
        for: "the command is in the box", in: hako, seen: BotsWindow.written(in: hako) ?? "nothing"
    ) { BotsWindow.written(in: hako)?.trimmingCharacters(in: .whitespaces) == "/compact" }
    try await empty(hako)
}

/// Files that are pasted or chosen, and an image that is in no file, are put into the box
/// with their names. WebKit does not tell the page where a file is, and macOS does.
private func attaches(_ hako: Hako) async throws {
    let folder = URL(filePath: "/tmp/attached-\(UUID())", directoryHint: .isDirectory)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let (image, log) = (folder.appending(path: "one.png"), folder.appending(path: "two.log"))
    try png().write(to: image)
    try Data("a".utf8).write(to: log)

    try await copy { [image as NSURL, log as NSURL] }
    try await Keyboard.press(.v, .maskCommand)
    try await waitButton("one.png、画像", hako)
    try await waitButton("two.log、ファイル", hako)
    try await copy { [NSPasteboardItem.of(.png, try png())] }
    // One of these is in the conversation already.
    try await Keyboard.press(.v, .maskCommand)
    try await Keyboard.press(.v, .maskCommand)
    try await waitButton("画像2、画像", hako)
    try await empty(hako)

    try await BotsWindow.press("ファイルを追加", in: hako)
    try await pause(.seconds(2), while: "macOS shows its window to choose in")
    // It asks for a folder to go to after a slash.
    try await Keyboard.type("/")
    try await pause(.seconds(1), while: "macOS asks for a folder")
    try await Keyboard.type(String(log.path.dropFirst()))
    try await pause(.seconds(1), while: "macOS finds the file")
    try await Keyboard.press(.enter)
    try await pause(.seconds(1), while: "macOS goes to the file")
    try await Keyboard.press(.enter)
    try await waitButton("two.log、ファイル", hako)
    try await empty(hako)
}

private func empty(_ hako: Hako) async throws {
    try await Keyboard.press(.a, .maskCommand)
    try await Keyboard.press(.delete)
    try await wait(for: "the box is empty again", in: hako) {
        BotsWindow.written(in: hako)?.isEmpty == true
    }
}

/// The user is asked before the Bot makes the file, and Return alone allows nothing.
private func asksFirst(_ hako: Hako, _ file: URL) async throws {
    let isThere = { FileManager.default.fileExists(atPath: file.path) }
    try await waitText("このコマンドの実行を許可しますか？", hako, "it asks before it runs the command")
    try await waitText("Make a file", hako, "it says what the command is for")
    // It takes no press right after it came.
    try await Task.sleep(for: .seconds(1))
    try await Keyboard.press(.enter)
    try await Task.sleep(for: .seconds(1))
    try check(!isThere(), "the command ran with Return alone")
    // With the keyboard: into the question, to the no and back, and out of it once.
    try await Keyboard.press(.up)
    try await Keyboard.press(.down)
    try await Keyboard.press(.up)
    try await Keyboard.press(.left)
    try await waitFocused("拒否", hako)
    try await Keyboard.press(.right)
    try await waitFocused("許可", hako)
    try await Keyboard.press(.enter)
    try await wait(
        for: "the command runs", in: hako, seen: "\(BotsWindow.texts(in: hako).suffix(10))"
    ) { isThere() }
    try await wait(for: "the question is gone", in: hako) {
        !BotsWindow.texts(in: hako).contains("Make a file")
    }
}

/// A worker is below its Bot in the list, once there is one, and is talked to in the same way.
private func talksToWorker(_ hako: Hako) async throws {
    try await click(try await waitButton("Hakoのワーカーを表示", hako))
    try await waitText("ワーカーはありません", hako, "it says that there are no workers")
    // The press left the keyboard in the box.
    try await Keyboard.type("ask a worker")
    try await Keyboard.press(.enter)
    let bot = try BotsWindow.buttonFrame(starting: "Hako", in: hako)
    let worker = try await waitButton("ログイン", hako)
    try check(worker.minY >= bot.maxY, "the worker is at \(worker), and the Bot at \(bot)")
    try await click(worker)
    try await waitText("Look at it.", hako, "it shows what the Bot said to the worker")
    try await waitText("thanks", hako, "the worker answers")
    try await Keyboard.type("go on")
    try await Keyboard.press(.enter)
    try await wait(
        for: "the worker answers the user", in: hako,
        seen: "\(BotsWindow.texts(in: hako).suffix(10))"
    ) {
        let texts = BotsWindow.texts(in: hako)
        guard let said = texts.firstIndex(of: "go on") else { return false }
        return texts[said...].contains("thanks")
    }
    try await click(bot)
    try await waitText("ask a worker", hako, "the Bot is there again")
}

/// With the keyboard once the place to make one is there, but for the press that shows
/// the marks.
private func makesAnother(_ hako: Hako) async throws {
    try await BotsWindow.press("Bot を作成", in: hako)
    try await waitFocused("名前", hako)
    // The mark is the first that no Bot has, and the keyboard chooses another.
    try await click(try BotsWindow.buttonFrame(starting: "アイコン郵便ポスト", in: hako))
    try await waitFocused("郵便ポスト", hako)
    try await Keyboard.press(.right)
    try await waitFocused("宝箱", hako)
    try await Keyboard.press(.enter)
    try await waitFocused("名前", hako)
    try await waitButton("アイコン宝箱", hako)
    try await Keyboard.type("notes")
    try await Keyboard.press(.enter)
    try await waitButton("notes", hako)
    try await wait(for: "the new Bot is open", in: hako) {
        !BotsWindow.texts(in: hako).contains("thanks")
    }
}

/// The new Bot, from its menu. Escape goes back to the conversation.
private func setsUp(_ hako: Hako) async throws {
    let row = try BotsWindow.buttonFrame(starting: "notes", in: hako)
    try await Pointer.rightClick(at: CGPoint(x: row.minX + 80, y: row.midY))
    try await waitFocused("名前を変更", hako)
    // The first one lights the row that has the keyboard.
    try await Keyboard.press(.down, times: 2)
    try await waitFocused("設定", hako)
    try await Keyboard.press(.enter)
    try await waitFocused("名前", hako)
    try await waitButton("保存", hako)
    try await Keyboard.type("2")
    try await Keyboard.press(.enter)
    try await waitButton("notes2", hako)
    try await Keyboard.press(.escape)
    try await wait(for: "the conversation is back", in: hako) {
        (try? BotsWindow.boxFrame(in: hako)) != nil
            && (try? BotsWindow.buttonFrame(starting: "保存", in: hako)) == nil
    }
}

/// Nothing is left of it, neither in the folder of Hako nor in the one of Claude Code.
private func deletes(_ hako: Hako, _ bot: TalkedBefore) async throws {
    let row = try BotsWindow.buttonFrame(starting: "Hako", in: hako)
    let point = CGPoint(x: row.minX + 80, y: row.midY)
    try await Pointer.rightClick(at: point)
    try await waitFocused("名前を変更", hako)
    // The first one lights the row that has the keyboard.
    try await Keyboard.press(.down, times: 3)
    try await waitFocused("削除…", hako)
    try await Keyboard.press(.enter)
    try await waitText("「Hako」を削除しますか？", hako, "it asks before it deletes the Bot")
    try await Keyboard.press(.enter)
    try await Task.sleep(for: .seconds(1))
    try check(bot.left().count == 3, "Return deleted the Bot: there is \(bot.left())")
    try await BotsWindow.press("削除", in: hako)
    try await wait(for: "the Bot is deleted", in: hako, seen: "\(bot.left())") {
        bot.left().isEmpty
    }
    try check(
        (try? BotsWindow.buttonFrame(starting: "Hako", in: hako)) == nil, "it is still in the list")
}

private func waitFocused(_ name: String, _ hako: Hako) async throws {
    try await wait(
        for: "the keyboard is on \(name)", in: hako, seen: BotsWindow.focused(in: hako)
    ) { BotsWindow.focused(in: hako) == name }
}

@discardableResult
private func waitButton(_ words: String, _ hako: Hako) async throws -> CGRect {
    try await wait(for: "there is \(words)", in: hako) {
        (try? BotsWindow.buttonFrame(starting: words, in: hako)) != nil
    }
    return try BotsWindow.buttonFrame(starting: words, in: hako)
}

private var didBefore: [TalkedBefore.Did] {
    let printed = (1...200).map(String.init).joined(separator: "\n")
    return [
        TalkedBefore.Did(
            "Bash", ["command": "seq 200"], told: printed,
            kept: ["stdout": printed, "stderr": ""]),
        TalkedBefore.Did(
            "Edit", ["file_path": "/tmp/notes.txt", "old_string": "two", "new_string": "\nthree"],
            told: "The file /tmp/notes.txt has been updated successfully.",
            kept: [
                "filePath": "/tmp/notes.txt",
                "structuredPatch": [
                    [
                        "oldStart": 1, "oldLines": 1, "newStart": 1, "newLines": 3,
                        "lines": [" one", "+", "+three"],
                    ] as [String: Any]
                ],
            ]),
    ]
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
        """, "The last line.",
    ]

func openBots(_ hako: Hako) async throws {
    try await showLauncher(hako)
    try await Keyboard.type("hako bots")
    try await waitView(hako, "the launcher finds the Bots") {
        $0.input == "hako bots" && $0.selected == "Bots Hako"
    }
    try await Keyboard.press(.enter)
    try await BotsWindow.waitInFront(hako, "the window of the Bots shows, with the keyboard")
}

func waitText(
    _ text: String, _ hako: Hako, _ what: String, timeout: Duration = patience
) async throws {
    try await wait(
        for: what, in: hako, timeout: timeout, seen: "\(BotsWindow.texts(in: hako).suffix(20))"
    ) {
        BotsWindow.texts(in: hako).contains(text)
    }
}

private func click(_ frame: CGRect) async throws {
    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
    try await Pointer.park()
}

/// For one run: what a Bot did with the Bots, as Hako has Claude Code keep it.
private var didToBots: [TalkedBefore.Did] {
    let hunk: ([String]) -> [[String: Any]] = {
        [["oldStart": 1, "newStart": 1, "lines": $0]]
    }
    func did(_ tool: String, _ of: [String: Any]) -> TalkedBefore.Did {
        TalkedBefore.Did(
            "mcp__hako__\(tool)", ["name": "a", "bot": "a"], told: "Changed.",
            kept: ["_meta": ["hako/did": of]])
    }
    return [
        did(
            "create_bot",
            [
                "bot": "b00000000000", "name": "レビュー", "created": true,
                "hunks": hunk(["+PR の差分をレビューする。", "+指摘は重い順に3つまで。"]),
            ]),
        did(
            "update_bot",
            [
                "bot": "b00000000000", "name": "レビュー", "created": false,
                "hunks": hunk([
                    " PR の差分をレビューする。", "-指摘は重い順に3つまで。", "+指摘は重い順に5つまで。",
                    "+言い回しの指摘はしない。",
                ]),
            ]),
        did(
            "update_bot",
            [
                "bot": "b00000000001", "name": "リサーチ", "before": "調べもの", "created": false,
                "hunks": hunk([" 公式の資料から調べる。", "+出典を書く。"]),
            ]),
    ]
}

private func moreBots() throws {
    let bots = try Remembered.folder().appending(path: "bots")
    for (number, name) in ["レビュー", "リサーチ"].enumerated() {
        let id = "b0000000000\(number)"
        try FileManager.default.createDirectory(
            at: bots.appending(path: id), withIntermediateDirectories: true)
        let bot: [String: Any] = ["name": name, "mark": number + 1, "sessions": [String]()]
        try JSONSerialization.data(withJSONObject: bot)
            .write(to: bots.appending(path: "\(id).json"))
    }
}

/// For one run: prints a picture of the window to the log, with the pointer.
private func shoot(_ name: String, _ hako: Hako) throws {
    let frame = try BotsWindow.frame(of: hako)
    let file = FileManager.default.temporaryDirectory.appending(path: "hako-once-\(name).png")
    let region = "\(Int(frame.minX)),\(Int(frame.minY)),\(Int(frame.width)),\(Int(frame.height))"
    try run("/usr/sbin/screencapture", ["-x", "-C", "-t", "png", "-R", region, file.path])
    say("PICTURE \(name) \(try Data(contentsOf: file).base64EncodedString())")
}
