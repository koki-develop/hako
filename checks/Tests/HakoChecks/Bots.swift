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
                try AiFeatures.write(on: true)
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
                try await showsTheCaretAsTallAsText(hako)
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
                try await showsThatAWorkerAsks(hako)

                try BotsWindow.close(hako)
                try await BotsWindow.waitClosed(hako, "the window closes")
                try await openBots(hako)
                try await waitText("thanks", hako, "the window that is opened again has the answer")

                try await makesAnother(hako)
                try await setsUp(hako)
                try await deletes(hako, try #require(talked))
            }
        }

        /// An answer comes in sight as it arrives, and the window goes down with it until the
        /// user looks at what is above. Then nothing moves by itself.
        @Test func followsAnAnswer() async throws {
            let lines = (1...60).map { "Line \($0) of it." }
            let server = try ModelServer(saying: lines.joined(separator: "\n\n"), pace: 0.15)
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                try AiFeatures.write(on: true)
                talked = try TalkedBefore(["Before."], did: [], server: server)
            }
            // Without motion, all that arrived shows at once.
            let look = MacLook(.light, .white, reduceMotion: false)
            try await withHako(["--login"], look: look, before: start) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await openBots(hako)
                try await waitText("Before.", hako, "it shows what was said before")
                let box = try BotsWindow.boxFrame(in: hako)
                let shown = { BotsWindow.texts(in: hako).filter(lines.contains) }
                try await Keyboard.type("go on")
                try await Keyboard.press(.enter)
                try await wait(
                    for: "a part of the answer shows", in: hako, timeout: .seconds(120),
                    seen: "\(shown().count) lines"
                ) { shown().count >= 25 }
                try check(shown().count < 50, "it shows \(shown().count) lines at once")
                let newest = try BotsWindow.textFrame(shown().last!, in: hako)
                try check(
                    newest.minY < box.minY, "its end at \(newest) is behind the box at \(box)")

                let place = CGPoint(x: box.midX, y: box.minY - 150)
                // One alone can come just as the window goes down.
                for _ in 0..<3 { try await Pointer.wheel(at: place, pixels: 2) }
                let line = lines[20]
                var before = CGRect.null
                // The answer goes on all the time, so that it stands still only once it stopped.
                try await wait(
                    for: "it no longer goes down", in: hako, every: .milliseconds(400),
                    seen: "\(line) is at \(before)"
                ) {
                    let now = try BotsWindow.textFrame(line, in: hako)
                    defer { before = now }
                    return now == before
                }
                try check(
                    !BotsWindow.texts(in: hako).contains(lines[59]), "all of the answer was there")
                try await holds("it stays there", in: hako, for: .seconds(1)) {
                    try BotsWindow.textFrame(line, in: hako) == before
                }
                try await waitText(lines[59], hako, "all of it arrives", timeout: .seconds(60))
                // Also once all of it is in sight, a moment later.
                try await holds("\(line) did not move", in: hako, for: .seconds(2)) {
                    try BotsWindow.textFrame(line, in: hako) == before
                }

                // The button in the middle above the box goes back there.
                let end = "一番下に移動"
                let button = try await waitButton(end, hako)
                try check(
                    abs(button.midX - box.midX) < 2 && button.maxY < box.minY
                        && button.maxY > box.minY - 40,
                    "the button is at \(button), and the box at \(box)")
                try await click(button)
                let isAtEnd = {
                    let last = try BotsWindow.textFrame(lines[59], in: hako)
                    return last.maxY < box.minY && last.maxY > box.minY - 120
                }
                try await wait(for: "its end is above the box at \(box)", in: hako, until: isAtEnd)
                try await wait(for: "the button is gone", in: hako) {
                    (try? BotsWindow.buttonFrame(starting: end, in: hako)) == nil
                }
                // The press left the keyboard in the box.
                try await Keyboard.type("more")
                try await wait(
                    for: "what is typed is in the box", in: hako,
                    seen: BotsWindow.written(in: hako) ?? "nothing"
                ) { BotsWindow.written(in: hako) == "more" }
                try await empty(hako)

                try await Pointer.wheel(at: place, pixels: 1000)
                try await waitButton(end, hako)
                try await Pointer.wheel(at: place, pixels: -5000)
                try await wait(for: "the wheel goes there as well", in: hako, until: isAtEnd)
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

/// Also in a line that is folded, where WebKit alone draws it up to the line above.
private func showsTheCaretAsTallAsText(_ hako: Hako) async throws {
    // The runners with macOS 27 leave the page out of pictures.
    if #available(macOS 27, *) { return }
    let text = "a" + String(repeating: " folded text", count: 14)
    try await Keyboard.type("a")
    try await waitWritten(hako, "a")
    let first = try await caretHeight(hako)
    try await Keyboard.type(String(text.dropFirst()))
    try await waitWritten(hako, text)
    try check(try BotsWindow.boxFrame(in: hako).height > 40, "the text is folded")
    let end = try await caretHeight(hako)
    try await Keyboard.press(.left, .maskCommand)
    let start = try await caretHeight(hako)
    for _ in 1...3 { _ = try await caretHeight(hako) }
    try check(
        end == first && start == first,
        "the caret is \(first) high in the first line, and \(start) to \(end) in a folded one")
    try await empty(hako)
}

/// How high what blinks in the box is, in pixels. It fades in and out, and at the start of a
/// line it is over a part of the first letter, so two pictures can miss a part of it. What
/// counts is how far each pixel goes in a whole blink, from the highest one that changes to
/// the lowest: the same in two blinks, as the first can have what was typed in it.
private func caretHeight(_ hako: Hako) async throws -> Int {
    let box = try BotsWindow.boxFrame(in: hako)
    var blink: [HakoDriver.Picture] = []
    var height = 0
    try await wait(
        for: "the caret blinks", in: hako, every: .milliseconds(170), seen: "it is \(height) high"
    ) {
        blink.append(try Picture.screen())
        // They take longer than a blink, which is about a second.
        guard blink.count == 8 else { return false }
        defer { blink = [] }
        let now = heightOfChange(in: box, of: blink)
        probe(box, blink, now)
        defer { height = now }
        return now > 0 && now == height
    }
    say("the caret is \(height) high")
    return height
}

private func probe(_ box: CGRect, _ blink: [HakoDriver.Picture], _ now: Int) {
    let scale: Double = blink[0].scale
    let rows = Int(box.minY * scale)..<Int(box.maxY * scale)
    let columns = Int(box.minX * scale)..<Int(box.maxX * scale)
    func red(_ at: Int, _ x: Int, _ y: Int) -> Int {
        let value: Double = blink[at].color(x: x, y: y)?.red ?? 0
        return Int((value * 255).rounded())
    }
    var old: [Int] = []
    for at in 1..<blink.count {
        var most = 0
        for x in columns {
            var count = 0
            for y in rows where abs(red(at - 1, x, y) - red(at, x, y)) > 76 { count += 1 }
            most = max(most, count)
        }
        old.append(most)
    }
    say("PROBE new \(now) old \(old) box \(box)")
    for x in columns {
        for y in rows {
            var reds: [Int] = []
            for at in 0..<blink.count { reds.append(red(at, x, y)) }
            if reds.max()! - reds.min()! > 20 { say("PROBE x\(x) y\(y) \(reds)") }
        }
    }
}

/// How many pixels it is from the highest to the lowest one that changes, in the column where
/// that is most.
private func heightOfChange(in box: CGRect, of pictures: [HakoDriver.Picture]) -> Int {
    let scale = pictures[0].scale
    let rows = Int(box.minY * scale)..<Int(box.maxY * scale)
    var height = 0
    for x in Int(box.minX * scale)..<Int(box.maxX * scale) {
        let changed = rows.filter { y in
            let reds: [Double] = pictures.compactMap { $0.color(x: x, y: y)?.red }
            guard let most = reds.max(), let least = reds.min() else { return false }
            return most - least > 0.3
        }
        guard let first = changed.first, let last = changed.last else { continue }
        height = max(height, last - first + 1)
    }
    return height
}

func empty(_ hako: Hako) async throws {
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
    // The press left the keyboard in the box, and so does one on what is no button.
    try await click(try BotsWindow.textFrame("ワーカーはありません", in: hako))
    try await Keyboard.type("ask a worker")
    try await Keyboard.press(.enter)
    let bot = try BotsWindow.buttonFrame(starting: "Hako", in: hako)
    let worker = try await waitButton("ログイン", hako)
    try check(worker.minY >= bot.maxY, "the worker is at \(worker), and the Bot at \(bot)")
    try await click(worker)
    try await click(try await waitButton("Hakoからメッセージが届きました", hako))
    try await waitText("Look at it.", hako, "it shows what the Bot said to the worker")
    try await waitText("thanks", hako, "the worker answers")
    // The press on the line took the keyboard from the box.
    try await click(try BotsWindow.boxFrame(in: hako))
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
    // It is above the conversation, also while what was said goes on behind it.
    try await click(try await waitButton("Hakoに戻る", hako))
    try await waitText("ask a worker", hako, "the Bot is there again")
}

/// On the row of the worker, or on that of its Bot while the workers are folded, until the
/// question is answered, which the conversation of the Bot has too.
private func showsThatAWorkerAsks(_ hako: Hako) async throws {
    try await click(try BotsWindow.buttonFrame(starting: "ログイン", in: hako))
    try await waitButton("Hakoに戻る", hako)
    try await Keyboard.type("make a file")
    try await Keyboard.press(.enter)
    let worker = try await waitButton("ログイン返事待ち", hako)
    try await click(try BotsWindow.buttonFrame(starting: "Hakoに戻る", in: hako))
    try await waitText("Make a file", hako, "the conversation of the Bot has the question")
    // It was seen in both, which is no answer.
    try check(
        try BotsWindow.buttonFrame(starting: "ログイン返事待ち", in: hako) == worker,
        "the sign of the worker goes once the question was seen")

    let bot = "HakoFine,thanks."
    try await click(try BotsWindow.buttonFrame(starting: "Hakoのワーカーを表示", in: hako))
    try await waitButton(bot + "返事待ち", hako)
    // It takes no press right after it came.
    try await Task.sleep(for: .seconds(1))
    try await BotsWindow.press("許可", in: hako)
    try await wait(for: "the sign goes with the answer", in: hako) {
        (try? BotsWindow.buttonFrame(starting: bot + "返事待ち", in: hako)) == nil
            && (try? BotsWindow.buttonFrame(starting: bot, in: hako)) != nil
    }
    try await click(try BotsWindow.buttonFrame(starting: "Hakoのワーカーを表示", in: hako))
    try await waitButton("ログイン", hako)
}

/// With the keyboard once the place to make one is there, but for the press that shows
/// the marks.
private func makesAnother(_ hako: Hako) async throws {
    let box = try BotsWindow.boxFrame(in: hako)
    try await click(try BotsWindow.buttonFrame(starting: "作成", in: hako))
    try await waitFocused("Bot を作成…", hako)
    // The first key lights the row that has the keyboard.
    try await Keyboard.press(.down)
    try await Keyboard.press(.enter)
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
    // Nothing was said to it yet, and the box is where it stays once something is.
    try await wait(
        for: "the box is at \(box)", in: hako,
        seen: "it is at \(String(describing: try? BotsWindow.boxFrame(in: hako)))"
    ) { try BotsWindow.boxFrame(in: hako) == box }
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
func waitButton(_ words: String, _ hako: Hako) async throws -> CGRect {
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
