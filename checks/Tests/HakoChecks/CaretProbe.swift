import AppKit
import HakoDriver
import Testing

extension Checks {
    /// Not for merge: prints pictures of the caret.
    @Suite struct CaretProbe {
        @Test func light() async throws { try await probe("light", nil) }
        @Test func dark() async throws { try await probe("dark", MacLook(.dark, .black)) }
    }
}

private func probe(_ name: String, _ look: MacLook?) async throws {
    let server = try ModelServer(saying: "Fine, thanks.", uses: [])
    try await server.start()
    defer { server.stop() }
    var talked: TalkedBefore?
    defer { try? talked?.restore() }
    let before: () async throws -> Void = {
        try AiFeatures.write(on: true)
        talked = try TalkedBefore(["Said before."], did: [], server: server)
    }
    try await withHako(japanese + ["--login"], look: look, before: before) { hako in
        try await Record.wait(
            for: "Hako listens for Option+Space", in: hako, lines: "registered the global hotkeys")
        try await openBots(hako)
        try await waitText("Said before.", hako, "it shows what was said before")
        try await pause(.seconds(1))
        let long = "副業はクラウドの Claude Code とかでは管理できないので、ローカルで Hako（ひいては Claude Code）で管理していきたい。"
        try await Keyboard.paste(String(repeating: "あ", count: 86), into: hako)
        for at in 1...3 {
            try await Keyboard.press(.space)
            try await shoot("\(name)-19-space-\(at)", hako)
        }
        try await empty(hako)
        try await Keyboard.paste("ああああ", into: hako)
        NSPasteboard.general.clearContents()
        NSPasteboard.general.writeObjects([NSPasteboardItem.of(.png, try png())])
        try await Keyboard.press(.v, .maskCommand)
        try await pause(.seconds(1))
        try await Keyboard.press(.enter, .maskShift)
        try await Keyboard.paste("あああああああ", into: hako)
        try await shoot("\(name)-20-under", hako)
        try await Keyboard.press(.enter, .maskShift)
        try await Keyboard.press(.up, times: 3)
        try await Keyboard.press(.left, .maskCommand)
        try await Keyboard.paste("あああああああ", into: hako)
        try await Keyboard.press(.enter, .maskShift)
        try await Keyboard.press(.left)
        try await shoot("\(name)-20-over", hako)
        try await empty(hako)
        try await click2(try BotsWindow.buttonFrame(starting: "作成", in: hako))
        try await pause(.seconds(1))
        try await Keyboard.press(.down)
        try await Keyboard.press(.enter)
        try await pause(.seconds(1))
        try await Keyboard.type("a")
        try await Keyboard.press(.tab)
        try await Keyboard.paste(long, into: hako)
        say("AT \(try BotsWindow.boxFrame(in: hako))")
        try await shoot("\(name)-13-field", hako)
        for line in 3...7 {
            try await Keyboard.press(.enter)
            if line % 2 == 1 { try await Keyboard.type("line") }
            try await shoot("\(name)-14-field-\(line)", hako)
        }
    }
}

private func shoot(_ name: String, _ hako: Hako, whole: Bool = false) async throws {
    try await pause(.milliseconds(300))
    let box = try BotsWindow.boxFrame(in: hako)
    var best: (ink: Int, png: Data)?
    for _ in 0..<7 {
        let file = URL(filePath: "/tmp/probe-\(UUID()).png")
        try Screen.shootAll(to: file)
        let image = NSBitmapImageRep(data: try Data(contentsOf: file))!.cgImage!
        try? FileManager.default.removeItem(at: file)
        let scale = CGFloat(image.width) / CGDisplayBounds(CGMainDisplayID()).width
        let part = box.insetBy(dx: -22, dy: whole ? -120 : -18)
        let cut = image.cropping(
            to: CGRect(
                x: part.minX * scale, y: part.minY * scale, width: part.width * scale,
                height: part.height * scale))!
        let rep = NSBitmapImageRep(cgImage: cut)
        var ink = 0
        let ground = rep.colorAt(x: 2, y: 20)!.brightnessComponent
        for y in 0..<rep.pixelsHigh {
            for x in 0..<rep.pixelsWide
            where abs(rep.colorAt(x: x, y: y)!.brightnessComponent - ground) > 0.4 { ink += 1 }
        }
        if ink > (best?.ink ?? -1) {
            best = (ink, rep.representation(using: .png, properties: [:])!)
        }
        try await pause(.milliseconds(110))
    }
    say("PIC \(name) box \(box) \(best!.png.base64EncodedString())")
}

private func click2(_ frame: CGRect) async throws {
    try await Pointer.click(at: CGPoint(x: frame.midX, y: frame.midY))
}
