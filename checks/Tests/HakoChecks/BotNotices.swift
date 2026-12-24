import AppKit
import HakoDriver
import Testing

extension Checks {
    @Suite struct BotNotices {
        @Test func tries() async throws {
            let asked = FileManager.default.temporaryDirectory.appending(path: "asked-\(UUID())")
            let input = #"{"command":"touch \#(asked.path)","description":"Make a file"}"#
            let server = try ModelServer(
                saying: "## 100% done %@ %%\n\nAll of **it**.",
                uses: [.init(when: "make a file", tool: "Bash", input: input)])
            try await server.start()
            defer { server.stop() }
            var talked: TalkedBefore?
            defer { try? talked?.restore() }
            let start: () async throws -> Void = {
                talked = try TalkedBefore(["Said before."], did: [], server: server)
                let bots = try Remembered.folder().appending(path: "bots")
                try FileManager.default.createDirectory(
                    at: bots.appending(path: "b2c3d4e5f6a1"), withIntermediateDirectories: true)
                try Data(#"{"name":"100% ghasec","mark":1,"sessions":[]}"#.utf8).write(
                    to: bots.appending(path: "b2c3d4e5f6a1.json"))
            }
            settings("before")
            try await withHako(japanese + ["--login"], start: .opened, before: start) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                try await openIt(hako)
                try await Task.sleep(for: .seconds(2))
                await look("before anything is sent")

                await step("the first one is sent") {
                    try await send("first", hako)
                    for second in [1, 3, 6, 10] {
                        try await Task.sleep(for: .seconds(second == 1 ? 1 : second / 2))
                        await look("about \(second) s after the first was sent")
                    }
                    say("the window in front: \(BotsWindow.isInFront(hako))")
                }
                await step("it is asked again") {
                    try await waitDone(hako)
                    try await send("second", hako)
                    try await Task.sleep(for: .seconds(2))
                    await look("after the second was sent")
                }
                await step("allow") {
                    if let frame = NoticeCenter.frame(saying: "Hako") {
                        try await Pointer.move(to: CGPoint(x: frame.midX, y: frame.midY))
                        try await Task.sleep(for: .seconds(1))
                        await look("with the pointer over it")
                    }
                    for name in ["許可", "Allow"] {
                        say("act \(name): \(NoticeCenter.act(name, on: "Hako"))")
                        if let frame = NoticeCenter.frame(saying: name) {
                            say("click \(name) at \(frame)")
                            try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
                        }
                    }
                    try await Task.sleep(for: .seconds(2))
                    await look("after allowing")
                    settings("after allowing")
                }
                await step("a notice, and a press on it with the window behind") {
                    try await waitDone(hako)
                    try await sendAndLeave("third", hako)
                    try await waitNotice()
                    await look("the notice")
                    try await press(hako)
                    await look("after the press")
                }
                await step("a press with another Bot open") {
                    try await sendAndLeave("fourth", hako, to: "ghasec")
                    try await waitNotice()
                    try await press(hako)
                    say("texts: \(BotsWindow.texts(in: hako).suffix(6))")
                }
                await step("a press without the window") {
                    try await waitDone(hako)
                    try await click(try BotsWindow.boxFrame(in: hako))
                    try await Keyboard.type("fifth")
                    try await Keyboard.press(.enter)
                    try BotsWindow.close(hako)
                    try Desktop.activateFinder()
                    try await waitNotice()
                    try await press(hako)
                }
                await step("a question, seen in the window") {
                    try await waitDone(hako)
                    try await sendAndLeave("make a file", hako)
                    try await Task.sleep(for: .seconds(4))
                    await look("the question")
                    try await openIt(hako)
                    try await Task.sleep(for: .seconds(2))
                    await look("after the window was seen")
                }
                await step("what stays when Hako quits") {
                    try await click(try BotsWindow.boxFrame(in: hako))
                    try await Keyboard.type("no, sixth")
                    try await Keyboard.press(.enter)
                    try Desktop.activateFinder()
                    try await waitNotice()
                    try await Task.sleep(for: .seconds(8))
                    let display = CGDisplayBounds(CGMainDisplayID())
                    try await Pointer.click(at: CGPoint(x: display.maxX - 30, y: 12))
                    try await Task.sleep(for: .seconds(2))
                    await look("the notification center, open")
                    _ = NSRunningApplication(processIdentifier: hako.pid)?.terminate()
                    try await Task.sleep(for: .seconds(3))
                    await look("the notification center after Hako quit")
                    say("press: \(NoticeCenter.act("AXPress", on: "100% done"))")
                    for _ in 0..<60 {
                        let there = ScreenWindow.onScreen().filter { $0.owner.contains("ako") }
                        say("windows: \(there.map { "\($0.title) \($0.layer)" })")
                        try await Task.sleep(for: .milliseconds(100))
                    }
                    await look("after Hako was started with a press")
                    settings("at the end")
                }
                throw CheckFailure("the try is over")
            }
        }
    }
}

private func settings(_ when: String) {
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    for path in [
        "\(home)/Library/Preferences/com.apple.ncprefs.plist",
        "\(home)/Library/Group Containers/group.com.apple.usernoted/Library/Preferences/group.com.apple.usernoted.plist",
    ] {
        let read = Result { try run("/usr/bin/plutil", ["-p", path]) }
        let text = (try? read.get()) ?? "\(read)"
        let lines = text.split(separator: "\n")
        let at = lines.firstIndex { $0.contains("me.koki.hako") }
        let some = at.map {
            lines[max(0, $0 - 6)..<min(lines.count, $0 + 12)].joined(separator: "\n")
        }
        say("=== \(when), \(path): \(lines.count) lines\n\(some ?? text.prefix(300).description)")
    }
}

private func step(_ name: String, _ body: () async throws -> Void) async {
    say("### \(name)")
    do { try await body() } catch { say("NOT DONE \(name): \(error)") }
}

private func look(_ what: String) async {
    say("=== \(what)\n\(NoticeCenter.dump())")
    let name = what.replacingOccurrences(of: " ", with: "-")
    let file = FileManager.default.temporaryDirectory.appending(path: "\(name).png")
    if (try? Screen.shootAll(to: file)) != nil { await attach([file]) }
}

private func waitNotice() async throws {
    try await wait(for: "there is a notice", timeout: .seconds(60)) { NoticeCenter.says("done") }
}

private func waitDone(_ hako: Hako) async throws {
    try await wait(for: "the Bot is done", in: hako, timeout: .seconds(120)) {
        BotsWindow.texts(in: hako).contains { $0.contains("100% done") }
    }
    try await Task.sleep(for: .seconds(1))
}

private func send(_ text: String, _ hako: Hako) async throws {
    try await click(try BotsWindow.boxFrame(in: hako))
    try await Keyboard.type(text)
    try await Keyboard.press(.enter)
}

/// Sends it, and goes to another Bot when it is said which, and to the Finder.
private func sendAndLeave(_ text: String, _ hako: Hako, to other: String? = nil) async throws {
    try await send(text, hako)
    if let other {
        try await click(try BotsWindow.buttonFrame(starting: "100%\(other)", in: hako))
    }
    try Desktop.activateFinder()
}

/// Presses the notice, and says what shows from then on.
private func press(_ hako: Hako) async throws {
    let frame = NoticeCenter.frame(saying: "done")
    say("the notice is at \(String(describing: frame))")
    guard let frame else { throw CheckFailure("no notice") }
    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
    var last = ""
    let began = ContinuousClock.now
    while ContinuousClock.now - began < .seconds(5) {
        let now =
            "launcher \(Launcher.windows(of: hako).count), Bots \(BotsWindow.windows(of: hako).count),"
            + " in front \(BotsWindow.isInFront(hako))"
        if now != last { say("\(ContinuousClock.now - began): \(now)") }
        last = now
        try await Task.sleep(for: .milliseconds(5))
    }
}

private func openIt(_ hako: Hako) async throws {
    try await showLauncher(hako)
    try await Keyboard.type("hako bots")
    try await waitView(hako, "the launcher finds the Bots") {
        $0.input == "hako bots" && $0.selected == "Hako Bots Hako"
    }
    try await Keyboard.press(.enter)
    try await BotsWindow.waitInFront(hako, "the window of the Bots shows, with the keyboard")
}

private func click(_ frame: CGRect) async throws {
    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
}
