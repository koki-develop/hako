import AppKit
import ApplicationServices
import HakoDriver
import Testing

private let short =
    "多くの人は、新しいツールも前のものと同じように動くと思って開きます。そうでなくてもマニュアルはめったに読まず、同じ操作をもう少し強く繰り返します。"
private let long =
    short
    + "\n\n良いソフトウェアはそれに気づきます。必要な瞬間に小さくはっきりしたヒントを出し、すぐに引っ込みます。\n\n私たちは、誰かが手を止めて考えた場所をすべて記録しました。リリースのたびに多かった3つを選び、説明を良くするのではなく、手が止まる原因をなくしました。"

private let page = """
    <!doctype html><meta charset=utf-8><title>page-ready</title>
    <style>:root{color-scheme:light dark}body{font:17px/1.65 -apple-system;max-width:640px;margin:40px auto 2400px;padding:0 24px}h1{font-size:30px;line-height:1.25}</style>
    <h1>Why small details matter</h1><p>Notes from two years of watching people use the same app every day.</p>
    <div id=all><p id=p>Most people open a new tool expecting it to work the way the last one did. When it does not, they rarely read the manual. They try the same thing again, a little harder.</p>
    <p>Good software notices this. It shows a small, clear hint at the right moment, and then gets out of the way.</p>
    <p>We kept a record of every place where someone stopped to think. With each release we picked the three most common ones and removed the cause.</p></div>
    <p>It took about a year for the list to become short. What surprised us was how few of the fixes were new features.</p>
    <p>People noticed before we told them. Questions about those screens went down.</p>
    <p>The next part is about what we stopped doing.</p>
    <script>onkeydown = (event) => {
      if (event.key === "s") getSelection().selectAllChildren(p);
      if (event.key === "r") location.reload();
      if (event.key === "a") getSelection().selectAllChildren(all);
    }</script>
    """

/// A field that grows up, as that of a chat.
private let chat = """
    <!doctype html><meta charset=utf-8><title>page-ready</title>
    <style>:root{color-scheme:light dark}body{font:17px/1.65 -apple-system;margin:0;padding:0 24px}textarea{position:fixed;left:24px;right:24px;bottom:24px;font:inherit;padding:10px;field-sizing:content;resize:none}</style>
    <p>Did you get to read the report?</p>
    <textarea id=t autofocus>\(paragraphs[0])</textarea>
    <script>let refuses = false; const before = t.value; t.focus();
    onkeydown = (event) => { if (event.key === "Escape") refuses = true };
    oninput = () => { if (refuses) t.value = before }</script>
    """

private let paragraphs = [
    "Most people open a new tool expecting it to work the way the last one did. When it does not, they rarely read the manual. They try the same thing again, a little harder.",
    "Good software notices this. It shows a small, clear hint at the right moment, and then gets out of the way.",
    "We kept a record of every place where someone stopped to think. With each release we picked the three most common ones and removed the cause.",
    "It took about a year for the list to become short. What surprised us was how few of the fixes were new features.",
    "People noticed before we told them. Questions about those screens went down.",
    "The next part is about what we stopped doing.",
]
private let title = "Why small details matter"
private let further: [String] = Array(repeating: Array(paragraphs[1...4]), count: 6).flatMap { $0 }
private let body: [String] = paragraphs + further
private let whole: String = title + "\n" + body.joined(separator: "\n")
private let rtf: String =
    "{\\rtf1\\ansi{\\fonttbl{\\f0 Helvetica Neue;}}\\f0\\sa200\\fs44\\b \(title)\\b0\\fs28\\par "
    + body.joined(separator: "\\par ") + "}"

extension Checks {
    /// Pictures of the card, for a person to look at.
    @Suite struct PicturesOfCard {
        @Test(arguments: [MacLook.Mode.light, .dark])
        func ofAShortText(mode: MacLook.Mode) async throws {
            try await with(mode, short) { hako in
                try await openText()
                try TextEdit.select(paragraphs[0])
                try await Keyboard.press(.j, .maskCommand)
                try await wait(for: "the card", in: hako, timeout: .seconds(60)) {
                    TranslationCard.frame(of: hako) != nil
                }
                try await show("first", mode)
                try await TranslationCard.waitShows(
                    short, hako, "it is translated", timeout: .seconds(120))
                try await Keyboard.press(.escape)
                try await TranslationCard.waitClosed(hako, "closed")
                try await Keyboard.press(.j, .maskCommand)
                try await wait(for: "the card again", in: hako) {
                    TranslationCard.frame(of: hako) != nil
                }
                try await show("waiting", mode)
                try await TranslationCard.waitShows(
                    short, hako, "it is translated", timeout: .seconds(60))
                try await show("translated", mode)
                try await TranslationCard.press("翻訳先", in: hako)
                try await show("languages", mode)
            }
        }

        @Test(arguments: [MacLook.Mode.light, .dark])
        func ofALongText(mode: MacLook.Mode) async throws {
            try await with(mode, long) { hako in
                try await openText()
                try TextEdit.select(paragraphs[0...2].joined(separator: "\n"))
                try await Keyboard.press(.j, .maskCommand)
                try await wait(
                    for: "it is translated", in: hako, timeout: .seconds(120),
                    seen: "\(TranslationCard.texts(in: hako))"
                ) { TranslationCard.texts(in: hako).joined().contains("原因をなくしました") }
                try await show("long", mode)
            }
        }

        @Test(arguments: [MacLook.Mode.light, .dark])
        func ofATextWithNoRoomBelow(mode: MacLook.Mode) async throws {
            let longer = Array(repeating: long, count: 3).joined(separator: "\n\n")
            try await with(mode, longer) { hako in
                try await TextEdit.openDocument(rtf: rtf, holding: whole)
                try await TextEdit.place(CGRect(x: 60, y: 50, width: 520, height: 620))
                try TextEdit.select(body[0...13].joined(separator: "\n"))
                try await Keyboard.press(.j, .maskCommand)
                try await wait(
                    for: "it is translated", in: hako, timeout: .seconds(120),
                    seen: "\(TranslationCard.texts(in: hako))"
                ) {
                    TranslationCard.texts(in: hako).joined().components(separatedBy: "原因をなくしました")
                        .count == 4
                }
                try await show("beside", mode)
            }
        }

        @Test func whatScrollsSays() async throws {
            try await with(.light, short) { hako in
                try await openText()
                try TextEdit.select(paragraphs[0])
                tell("TextEdit", try TextEdit.process())
                let at = try TextEdit.frame()
                try await Pointer.wheel(at: CGPoint(x: at.midX, y: at.midY), pixels: -60)
                try await pause(.seconds(2), while: "it scrolls")
                tell("TextEdit scrolled", try TextEdit.process())
                try await Browser.open(html: page, ready: "page-ready")
                defer { try? Browser.quit() }
                try await Keyboard.type("s")
                try await pause(.seconds(2), while: "it is selected")
                tell(
                    "Safari",
                    NSRunningApplication.runningApplications(
                        withBundleIdentifier: "com.apple.Safari"
                    ).first?.processIdentifier)
            }
        }

        @Test func goesWithTheTextInTextEdit() async throws {
            try await with(.light, short) { hako in
                try await openText()
                try TextEdit.select(paragraphs[0])
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    short, hako, "it is translated", timeout: .seconds(120))
                try await film("textedit", hako)
            }
        }

        /// From the second time on, Chrome says where the text is, on another page as well.
        @Test func inChromeTheSecondTime() async throws {
            try await with(.light, short) { hako in
                let chrome = try await openChrome(page, hako)
                defer { kill(chrome.processIdentifier, SIGKILL) }
                try await pause(.seconds(4), while: "the page takes the keyboard")
                for (number, key) in [(1, "s"), (2, "s"), (3, "a"), (4, "s")] {
                    if number == 4 {
                        try await Keyboard.type("r")
                        try await pause(.seconds(4), while: "the page loads anew")
                    }
                    try await Keyboard.type(key)
                    try await Keyboard.press(.j, .maskCommand)
                    try await TranslationCard.waitShows(
                        short, hako, "it is translated", timeout: .seconds(120))
                    print("CARD \(number)", TranslationCard.frame(of: hako) ?? .zero)
                    tell("Chrome \(number)", chrome.processIdentifier)
                    try await show("chrome-\(number)", .light)
                    try await pause(.seconds(1), while: "Chrome says more of its page")
                    try await Keyboard.press(.escape)
                    try await TranslationCard.waitClosed(hako, "closed")
                }
            }
        }

        @Test func inFieldsOfSafari() async throws {
            try await with(.light, short) { hako in
                let plain = """
                    <title>page-ready</title><textarea id=t style="width:600px;height:80px">\(paragraphs[0])</textarea>
                    <script>t.focus()</script>
                    """
                for (name, html) in [("plain", plain), ("chat", chat), ("page", page)] {
                    try await Browser.open(html: html, ready: "page-ready")
                    try await pause(.seconds(1), while: "the field has the keyboard")
                    try await Keyboard.press(.a, .maskCommand)
                    try await Keyboard.press(.j, .maskCommand)
                    try await wait(for: "the card", in: hako, timeout: .seconds(60)) {
                        TranslationCard.frame(of: hako) != nil
                    }
                    print("CARET \(name)", TranslationCard.frame(of: hako) ?? .zero)
                    try await pause(.seconds(8), while: "Safari says more")
                    print("CARET \(name)", TranslationCard.texts(in: hako))
                    try await Keyboard.press(.enter)
                    try await pause(.seconds(2), while: "it is replaced")
                    print("CARET \(name) after", TranslationCard.frame(of: hako) ?? .zero)
                    try await Keyboard.press(.escape)
                    try Browser.quit()
                }
                let chrome = try await openChrome(chat, hako)
                defer { kill(chrome.processIdentifier, SIGKILL) }
                try await pause(.seconds(4), while: "the page takes the keyboard")
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                try await pause(.seconds(8), while: "Chrome says more")
                throw CheckFailure("only for the record")
            }
        }

        @Test(arguments: [MacLook.Mode.light, .dark])
        func ofReplacing(mode: MacLook.Mode) async throws {
            try await with(mode, short) { hako in
                try await openText()
                try TextEdit.select(paragraphs[0])
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    short, hako, "it is translated", timeout: .seconds(120))
                try await show("replace", mode)
                try await Keyboard.press(.enter)
                let replaced = whole.replacingOccurrences(of: paragraphs[0], with: short)
                try await TextEdit.wait(toHold: replaced, in: hako, "it is replaced")
                sayWhereTheCaretIs("TextEdit", try TextEdit.process())
                try await show("undo", mode)
                try await TranslationCard.press("取り消す", in: hako)
                try await TextEdit.wait(toHold: whole, in: hako, "it is taken back")
                try await show("back", mode)
                guard mode == .light else { return }
                try await Browser.open(html: chat, ready: "page-ready")
                defer { try? Browser.quit() }
                try await pause(.seconds(2), while: "the field has the keyboard")
                try await Keyboard.press(.a, .maskCommand)
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    short, hako, "it is translated", timeout: .seconds(120))
                tell(
                    "Safari",
                    NSRunningApplication.runningApplications(
                        withBundleIdentifier: "com.apple.Safari"
                    ).first?.processIdentifier)
                print(
                    "CARET card", TranslationCard.texts(in: hako),
                    TranslationCard.frame(of: hako) ?? .zero)
                try await Keyboard.press(.enter)
                try await wait(for: "the card is small", in: hako) {
                    TranslationCard.frame(of: hako).map { $0.width < 200 } ?? false
                }
                print("CARET button", TranslationCard.frame(of: hako) ?? .zero)
                sayWhereTheCaretIs(
                    "Safari",
                    NSRunningApplication.runningApplications(
                        withBundleIdentifier: "com.apple.Safari"
                    ).first?.processIdentifier)
            }
        }

        @Test(arguments: [MacLook.Mode.light, .dark])
        func ofReplacingInChrome(mode: MacLook.Mode) async throws {
            try await with(mode, short) { hako in
                let chrome = try await openChrome(chat, hako)
                defer { kill(chrome.processIdentifier, SIGKILL) }
                try await pause(.seconds(4), while: "the page takes the keyboard")
                // Chrome says where the text is from the second time on.
                for name in ["first", "second"] {
                    try await Keyboard.press(.a, .maskCommand)
                    try await Keyboard.press(.j, .maskCommand)
                    try await TranslationCard.waitShows(
                        short, hako, "it is translated", timeout: .seconds(120))
                    try await pause(.seconds(4), while: "Chrome says more of its page")
                    if name == "first" {
                        try await Keyboard.press(.escape)
                        try await TranslationCard.waitClosed(hako, "closed")
                    }
                }
                try await show("chat-replace", mode)
                try await TranslationCard.press("置き換える", in: hako)
                try await wait(for: "the card is small", in: hako) {
                    TranslationCard.frame(of: hako).map { $0.width < 200 } ?? false
                }
                sayWhereTheCaretIs("Chrome", chrome.processIdentifier)
                try await show("chat-undo", mode)
                try await TranslationCard.press("取り消す", in: hako)
                try await TranslationCard.waitClosed(hako, "closed")
                try await show("chat-back", mode)
                try await Keyboard.press(.a, .maskCommand)
                // It takes nothing from then on.
                try await Keyboard.press(.escape)
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    short, hako, "it is translated", timeout: .seconds(120))
                try await TranslationCard.press("置き換える", in: hako)
                try await wait(for: "it failed", in: hako, timeout: .seconds(20)) {
                    TranslationCard.texts(in: hako).contains("置き換えに失敗しました。")
                }
                try await show("failed", mode)
            }
        }

        @Test func goesWithTheTextInChrome() async throws {
            try await with(.light, short) { hako in
                let chrome = try await openChrome(page, hako)
                defer { kill(chrome.processIdentifier, SIGKILL) }
                try await pause(.seconds(4), while: "the page takes the keyboard")
                try await Keyboard.type("s")
                try await Keyboard.press(.j, .maskCommand)
                try await TranslationCard.waitShows(
                    short, hako, "it is translated", timeout: .seconds(120))
                try await pause(.seconds(4), while: "Chrome says more of its page")
                try await film("chrome", hako)
            }
        }
    }
}

/// What the app with the keyboard says of the caret and of what is before it.
private func sayWhereTheCaretIs(_ name: String, _ process: pid_t?) {
    guard let process else { return }
    let app = AXUIElementCreateApplication(process)
    func read(_ one: AXUIElement, _ what: String) -> AnyObject? {
        var value: AnyObject?
        AXUIElementCopyAttributeValue(one, what as CFString, &value)
        return value
    }
    guard let field = read(app, "AXFocusedUIElement").map({ $0 as! AXUIElement }) else { return }
    func bounds(_ what: String, _ range: AnyObject) -> CGRect {
        var bounds: AnyObject?
        var at = CGRect.zero
        AXUIElementCopyParameterizedAttributeValue(field, what as CFString, range, &bounds)
        if let bounds { AXValueGetValue(bounds as! AXValue, .cgRect, &at) }
        return at
    }
    var range = CFRange()
    if let selected = read(field, "AXSelectedTextRange") {
        AXValueGetValue(selected as! AXValue, .cfRange, &range)
    }
    for (from, length) in [
        (range.location, 0), (range.location - 1, 1), (range.location - 2, 2),
        (range.location - 74, 74), (range.location - 40, 0), (range.location - 40, 1), (0, 0),
        (0, 1),
    ] {
        var asked = CFRange(location: from, length: length)
        guard let value = AXValueCreate(.cfRange, &asked) else { continue }
        print("CARET \(name) \(from)+\(length)", bounds("AXBoundsForRange", value))
    }
    if let marker = read(field, "AXSelectedTextMarkerRange") {
        print("CARET \(name) marker", bounds("AXBoundsForTextMarkerRange", marker))
    }
    for (what, type) in [("AXPosition", AXValueType.cgPoint), ("AXSize", .cgSize)] {
        var point = CGPoint.zero
        if let value = read(field, what) { AXValueGetValue(value as! AXValue, type, &point) }
        print("CARET \(name) \(what)", point)
    }
}

private func openChrome(_ page: String, _ hako: Hako) async throws -> Process {
    let folder = FileManager.default.temporaryDirectory
        .appending(path: "hako-chrome-\(UUID().uuidString)")
    try FileManager.default.createDirectory(
        at: folder, withIntermediateDirectories: true)
    let file = folder.appending(path: "page.html")
    try Data(page.utf8).write(to: file)
    let chrome = Process()
    chrome.executableURL = URL(
        filePath: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
    chrome.arguments = [
        "--user-data-dir=\(folder.path)/profile", "--no-first-run",
        "--no-default-browser-check", "--use-mock-keychain", file.absoluteString,
    ]
    chrome.standardOutput = FileHandle.nullDevice
    chrome.standardError = FileHandle.nullDevice
    try chrome.run()
    let app = AXUIElementCreateApplication(chrome.processIdentifier)
    try await wait(for: "the page", in: hako, seen: Evidence.onScreenWindows()) {
        AXUIElementSetAttributeValue(app, "AXFrontmost" as CFString, kCFBooleanTrue)
        return ScreenWindow.onScreen().contains { $0.title.hasPrefix("page-ready") }
    }
    return chrome
}

private func openText() async throws {
    try await TextEdit.openDocument(rtf: rtf, holding: whole)
    try await TextEdit.place(CGRect(x: 120, y: 50, width: 760, height: 620))
}

private func with(
    _ mode: MacLook.Mode, _ answer: String, _ body: (Hako) async throws -> Void
) async throws {
    let server = try ModelServer(saying: answer, after: 4, pace: 0.03)
    try await server.start()
    defer { server.stop() }
    let start = { try AiFeatures.write(on: true) }
    try await withHako(
        japanese + ["--login"],
        look: MacLook(mode, mode == .light ? .white : .black, reduceMotion: false),
        environment: server.environment, before: start
    ) { hako in
        try await waitHotkeys(hako, starts: 1)
        try await body(hako)
    }
}

/// Films the screen while the page scrolls down and back, out of sight and in again.
private func film(_ name: String, _ hako: Hako) async throws {
    let file = FileManager.default.temporaryDirectory.appending(path: "film-\(name).mov")
    let camera = Process()
    camera.executableURL = URL(filePath: "/usr/sbin/screencapture")
    camera.arguments = ["-x", "-v", "-V", "9", file.path]
    try camera.run()
    try await pause(.seconds(2), while: "it starts")
    guard let card = TranslationCard.frame(of: hako) else { throw CheckFailure("no card") }
    let at = CGPoint(x: card.midX, y: card.maxY + 120)
    try await Pointer.move(to: at)
    for (pixels, times) in [(-6, 28), (0, 30), (6, 28), (0, 30), (-16, 45), (0, 20), (16, 45)] {
        for _ in 0..<times {
            if pixels != 0 {
                CGEvent(
                    scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1,
                    wheel1: Int32(pixels), wheel2: 0, wheel3: 0)?
                    .post(tap: .cghidEventTap)
            }
            try await Task.sleep(for: .milliseconds(16))
        }
    }
    try await wait(for: "the film is done", in: hako, timeout: .seconds(25)) {
        !camera.isRunning
    }
    print("FILM \(name) \(try Data(contentsOf: file).base64EncodedString())")
}

private func show(_ name: String, _ mode: MacLook.Mode) async throws {
    try await Task.sleep(for: .seconds(1))
    let file = FileManager.default.temporaryDirectory.appending(path: "picture-\(name).png")
    try Screen.shootAll(to: file)
    print("PICTURE \(name)-\(mode.rawValue) \(try Data(contentsOf: file).base64EncodedString())")
}

private func tell(_ name: String, _ process: pid_t?) {
    guard let process else { return }
    func read(_ one: AXUIElement, _ what: String) -> AnyObject? {
        var value: AnyObject?
        AXUIElementCopyAttributeValue(one, what as CFString, &value)
        return value
    }
    func frame(_ one: AXUIElement) -> CGRect {
        var origin = CGPoint.zero
        var size = CGSize.zero
        if let value = read(one, "AXPosition") {
            AXValueGetValue(value as! AXValue, .cgPoint, &origin)
        }
        if let value = read(one, "AXSize") { AXValueGetValue(value as! AXValue, .cgSize, &size) }
        return CGRect(origin: origin, size: size)
    }
    var one = read(AXUIElementCreateApplication(process), "AXFocusedUIElement")
    while let element = one.map({ $0 as! AXUIElement }) {
        let bar = read(element, "AXVerticalScrollBar").map { frame($0 as! AXUIElement) }
        print("SAYS \(name)", read(element, "AXRole") ?? "-", frame(element), bar ?? "no bar")
        if let range = read(element, "AXSelectedTextRange") {
            var bounds: AnyObject?
            AXUIElementCopyParameterizedAttributeValue(
                element, "AXBoundsForRange" as CFString, range, &bounds)
            var at = CGRect.zero
            if let bounds { AXValueGetValue(bounds as! AXValue, .cgRect, &at) }
            print("SAYS text", at)
        }
        one = read(element, "AXParent")
    }
}
