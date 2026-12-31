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
        try await shoot("\(name)-1-empty", hako)
        try await Keyboard.paste("その最たる例が、副業のプロジェクト。", into: hako)
        try await shoot("\(name)-2-first", hako)
        let long = "副業はクラウドの Claude Code とかでは管理できないので、ローカルで Hako（ひいては Claude Code）で管理していきたい。"
        try await Keyboard.paste(long + long, into: hako)
        try await shoot("\(name)-3-folded", hako)
        try await Keyboard.press(.up)
        try await Keyboard.press(.right, .maskCommand)
        try await shoot("\(name)-4-line-end", hako)
        try await Keyboard.press(.left, .maskCommand)
        try await shoot("\(name)-5-line-start", hako)
        try await Keyboard.press(.right, times: 5)
        try await shoot("\(name)-6-middle", hako)
        try await Keyboard.press(.right, .maskShift, times: 5)
        try await shoot("\(name)-7-selected", hako)
        try await Keyboard.press(.down, .maskCommand)
        NSPasteboard.general.clearContents()
        NSPasteboard.general.writeObjects([NSPasteboardItem.of(.png, try png())])
        try await Keyboard.press(.v, .maskCommand)
        try await pause(.seconds(1))
        try await shoot("\(name)-8-attached", hako)
        try await InputSource.withJapanese {
            try await showLauncher(hako)
            try await Keyboard.optionSpace()
            try await Launcher.waitHidden(hako, "its hotkey hides the launcher")
            try await Keyboard.type(codes: [45, 34, 4, 31, 45, 5, 31])
            try await shoot("\(name)-9-composing", hako)
            try await Keyboard.press(.space)
            try await pause(.seconds(1))
            try await shoot("\(name)-10-converting", hako, whole: true)
            try await Keyboard.press(.enter)
            try await pause(.seconds(1))
            try await Keyboard.press(.enter, .maskShift)
            try await shoot("\(name)-11-converted", hako)
        }
        try await Keyboard.press(.enter, .maskShift)
        try await shoot("\(name)-12-blank", hako)
        try await click2(try BotsWindow.buttonFrame(starting: "作成", in: hako))
        try await pause(.seconds(1))
        try await Keyboard.press(.down)
        try await Keyboard.press(.enter)
        try await pause(.seconds(1))
        try await Keyboard.type("a")
        try await Keyboard.press(.tab)
        try await Keyboard.paste(long, into: hako)
        try await shoot("\(name)-13-field", hako)
        try await Keyboard.press(.enter)
        try await Keyboard.press(.enter)
        try await shoot("\(name)-14-field-blank", hako)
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
