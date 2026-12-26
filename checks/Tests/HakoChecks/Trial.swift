import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Not for main: pictures of what MCP servers ask.
    @Suite struct Trial {
        @Test func form() async throws {
            try await asking(.light) { hako in
                try await say("form", hako, until: "リリースの内容を確認してください")
                try BotsWindow.trialShot("form", in: hako)
                try await Keyboard.press(.up)
                await steps(hako, "up and down", .up, 3)
                await steps(hako, "down", .down, 3)
                await steps(hako, "tab", .tab, 9)
                try BotsWindow.trialShot("form-focus", in: hako)
                for (name, text) in [
                    ("メール", "a b"), ("URL", "abc"), ("台数", "99"), ("リリース日", "2026-02-31"),
                ] {
                    await into(hako, name, text)
                }
                await into(hako, "タグ", "v1")
                try BotsWindow.trialShot("form-wrong", in: hako)
                for (name, text) in [
                    ("メール", "a@example.com"), ("URL", "https://example.com/a"), ("台数", "2"),
                    ("リリース日", "2026-12-31"),
                ] {
                    await into(hako, name, text)
                }
                try BotsWindow.trialShot("form-right", in: hako)
                let window = try BotsWindow.frame(of: hako)
                let place = CGPoint(x: window.midX + 100, y: window.midY)
                for _ in 0..<10 { try await Pointer.wheel(at: place, pixels: -80) }
                try await Task.sleep(for: .seconds(1))
                try BotsWindow.trialShot("form-end", in: hako)
                if let menu = BotsWindow.parts(["AXPopUpButton"], in: hako)
                    .first(where: { $0.name.contains("リージョン") })
                {
                    try await Pointer.click(at: CGPoint(x: menu.frame.midX, y: menu.frame.midY))
                    try await Task.sleep(for: .seconds(1))
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.down)
                    try await Keyboard.press(.enter)
                    try await Task.sleep(for: .seconds(1))
                    try BotsWindow.trialShot("form-menu", in: hako)
                }
                for name in ["メール", "Slack"] {
                    if let part = BotsWindow.parts(["AXCheckBox"], in: hako)
                        .first(where: { $0.name.contains(name) })
                    {
                        try await Pointer.click(
                            at: CGPoint(x: part.frame.midX, y: part.frame.midY))
                    }
                }
                try BotsWindow.trialShot("form-filled", in: hako)
                try? await BotsWindow.press("送信", in: hako)
                try await Task.sleep(for: .seconds(3))
                try BotsWindow.trialShot("after-form", in: hako)
            }
        }

        @Test func rest() async throws {
            try await asking(.light) { hako in
                try await say("one", hako, until: "どの環境にデプロイしますか？")
                try BotsWindow.trialShot("one", in: hako)
                try await Keyboard.press(.up)
                await steps(hako, "one", .up, 2)
                try await Keyboard.press(.enter)
                try BotsWindow.trialShot("one-chosen", in: hako)
                await steps(hako, "one", .down, 3)
                try await Keyboard.press(.enter)
                try await Task.sleep(for: .seconds(3))
                try BotsWindow.trialShot("after-one", in: hako)

                try await say("odd", hako, until: "別のアカウントに接続してください")
                try BotsWindow.trialShot("odd", in: hako)
                try? await BotsWindow.press("拒否", in: hako)
                try await Task.sleep(for: .seconds(3))

                try await say("link", hako, until: "アクセスを許可してください")
                try BotsWindow.trialShot("link", in: hako)
                try await BotsWindow.pressTwice("ブラウザで開く", in: hako)
                try await Task.sleep(for: .seconds(4))
                print("TRIAL the browser is in front: \((try? Browser.isInFront()) ?? false)")
                try BotsWindow.trialShot("link-opened", in: hako)
                try? Browser.quit()
                try await openBots(hako)
                try? await BotsWindow.press("続行", in: hako)
                try await Task.sleep(for: .seconds(3))
                try BotsWindow.trialShot("after-link", in: hako)
            }
        }

        @Test func dark() async throws {
            try await asking(.dark) { hako in
                try await say("form", hako, until: "リリースの内容を確認してください")
                await into(hako, "台数", "99")
                await into(hako, "タグ", "v1")
                try BotsWindow.trialShot("dark-form", in: hako)
                try? await BotsWindow.press("回答しない", in: hako)
                try await Task.sleep(for: .seconds(3))
                try await say("odd", hako, until: "別のアカウントに接続してください")
                try BotsWindow.trialShot("dark-odd", in: hako)
            }
        }
    }
}

private func asking(
    _ mode: MacLook.Mode, _ body: (Hako) async throws -> Void
) async throws {
    let server = try ModelServer(
        saying: "できました。",
        uses: asked.map { name, input in
            ModelServer.Use(when: "case \(name)", tool: "mcp__deploy__ask", input: input)
        })
    try await server.start()
    defer { server.stop() }
    let files = FileManager.default
    let home = files.homeDirectoryForCurrentUser
    let script = files.temporaryDirectory.appending(path: "trial-server.py")
    try Data(program.utf8).write(to: script)
    var talked: TalkedBefore?
    defer {
        try? talked?.restore()
        try? files.removeItem(at: home.appending(path: ".claude.json"))
    }
    let start: () async throws -> Void = {
        try AiFeatures.write(on: true)
        talked = try TalkedBefore(["前の返答です。"], did: [], server: server)
        let settings: [String: Any] = [
            "env": [
                "ANTHROPIC_BASE_URL": server.address, "ANTHROPIC_API_KEY": "none",
                "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
            ],
            "permissions": ["allow": ["mcp__deploy"]],
        ]
        try JSONSerialization.data(withJSONObject: settings)
            .write(to: home.appending(path: ".claude/settings.json"))
        let servers: [String: Any] = [
            "mcpServers": [
                "deploy": [
                    "type": "stdio", "command": "/usr/bin/python3", "args": [script.path],
                ] as [String: Any]
            ]
        ]
        try JSONSerialization.data(withJSONObject: servers)
            .write(to: home.appending(path: ".claude.json"))
    }
    let look = MacLook(mode, .white)
    try await withHako(["--login"], look: look, before: start) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako,
            lines: "registered the global hotkeys")
        try await openBots(hako)
        try await waitText("前の返答です。", hako, "it shows what was said before")
        try await body(hako)
    }
}

/// Says it to the Bot, and waits for the question.
private func say(_ name: String, _ hako: Hako, until text: String) async throws {
    let box = try BotsWindow.boxFrame(in: hako)
    try await Pointer.click(at: CGPoint(x: box.midX, y: box.midY))
    try await Pointer.park()
    try await Keyboard.type("case \(name)")
    try await Keyboard.press(.enter)
    try await waitText(text, hako, "the server asks", timeout: .seconds(100))
    try await Task.sleep(for: .seconds(1))
}

/// Presses the key some times, and prints where the keyboard is after each.
private func steps(_ hako: Hako, _ what: String, _ key: Key, _ times: Int) async {
    for _ in 0..<times {
        print("TRIAL \(what): \(BotsWindow.focused(in: hako))")
        try? await Keyboard.press(key)
        try? await Task.sleep(for: .milliseconds(300))
    }
    print("TRIAL \(what): \(BotsWindow.focused(in: hako))")
}

/// Writes it in the field with the name, over what is there.
private func into(_ hako: Hako, _ name: String, _ text: String) async {
    let fields = BotsWindow.parts(["AXTextField"], in: hako)
    guard let field = fields.first(where: { $0.name == name }) else {
        print("TRIAL no \(name): \(fields.map { $0.name })")
        return
    }
    do {
        try await Pointer.click(at: CGPoint(x: field.frame.midX, y: field.frame.midY))
        try await Keyboard.press(.a, .maskCommand)
        try await Keyboard.type(text)
        try await Keyboard.press(.tab)
        try await Task.sleep(for: .milliseconds(300))
        let texts = BotsWindow.texts(in: hako).filter { $0.contains("入力してください") }
        print("TRIAL \(name) \(text): \(texts)")
    } catch {
        print("TRIAL \(name): \(error)")
    }
}

private let asked: [(String, String)] = [
    (
        "form",
        #"""
        {"mode":"form","message":"リリースの内容を確認してください","requestedSchema":{"type":"object","required":["env","tag","count","mail","url","day","to"],"properties":{
        "env":{"type":"string","title":"環境","enum":["staging","production"]},
        "tag":{"type":"string","title":"タグ","minLength":3},
        "count":{"type":"integer","title":"台数","minimum":1,"maximum":10},
        "mail":{"type":"string","title":"メール","format":"email"},
        "url":{"type":"string","title":"URL","format":"uri"},
        "day":{"type":"string","title":"リリース日","format":"date"},
        "test":{"type":"boolean","title":"テストを実行","default":true},
        "region":{"type":"string","title":"リージョン","enum":["東京","大阪","ソウル","シンガポール","シドニー","フランクフルト","オレゴン"]},
        "to":{"type":"array","title":"通知","minItems":1,"items":{"type":"string","enum":["メール","Slack","カレンダー"]}},
        "memo":{"type":"string","title":"メモ"}}}}
        """#
    ),
    (
        "one",
        #"""
        {"mode":"form","message":"どの環境にデプロイしますか？","requestedSchema":{"type":"object","required":["env"],"properties":{"env":{"type":"string","enum":["staging","production"]}}}}
        """#
    ),
    (
        "odd",
        #"""
        {"mode":"url","message":"別のアカウントに接続してください","url":"https://gıthub.com/login/oauth/authorize?client_id=Iv1.8a61f9b3a7aba766","elicitationId":"e2"}
        """#
    ),
    (
        "link",
        #"""
        {"mode":"url","message":"アクセスを許可してください","url":"http://localhost:9/login/oauth/authorize?client_id=Iv1.8a61f9b3a7aba766&scope=repo&state=5f2c9e","elicitationId":"e1"}
        """#
    ),
]

private let program = #"""
    import json, sys

    waits = {}
    last = 100


    def send(message):
        sys.stdout.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        sys.stdout.flush()


    for line in sys.stdin:
        if not line.strip():
            continue
        said = json.loads(line)
        method, params = said.get("method"), said.get("params") or {}
        if method == "initialize":
            send({"id": said["id"], "result": {
                "protocolVersion": params["protocolVersion"], "capabilities": {"tools": {}},
                "serverInfo": {"name": "deploy", "version": "1"}}})
        elif method == "tools/list":
            send({"id": said["id"], "result": {"tools": [
                {"name": "ask", "description": "Asks", "inputSchema": {"type": "object"}}]}})
        elif method == "tools/call":
            last += 1
            waits[last] = said["id"]
            send({"id": last, "method": "elicitation/create", "params": params["arguments"]})
        elif method is None and said.get("id") in waits:
            got = json.dumps(said.get("result") or said.get("error"), ensure_ascii=False)
            send({"id": waits.pop(said["id"]), "result": {"content": [{"type": "text", "text": "got " + got}]}})
        elif "id" in said and method:
            send({"id": said["id"], "error": {"code": -32601, "message": "none"}})
    """#
