import CoreGraphics
import Foundation
import HakoDriver
import Testing

private let every: CGEventFlags = [.maskControl, .maskAlternate, .maskShift, .maskCommand]
private let three: CGEventFlags = [.maskControl, .maskAlternate, .maskShift]

extension Checks {
    /// Pictures of the hotkeys, and how wide they are.
    @Suite struct Look {
        @Test("pictures", arguments: [MacLook(.dark, .black), MacLook(.light, .white)])
        func pictures(_ look: MacLook) async throws {
            let folder = FileManager.default.temporaryDirectory
                .appending(path: "look-\(UUID().uuidString)")
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            var number = 0
            func shoot(_ name: String, _ window: CGWindowID?) async throws {
                try await pause(.milliseconds(400), while: "the page draws")
                number += 1
                let url = folder.appending(path: "\(look)-\(number)-\(name).png")
                if let window { try Screen.shoot(window: window, to: url) }
                print(
                    "SHOT \(look.dark ? "dark" : "light")-\(number)-\(name) \(try Data(contentsOf: url).base64EncodedString())"
                )
            }
            try await withHako(["--login"] + japanese, look: look) { hako in
                try await WayIn.menuBar.open(hako)
                let settings = { SettingsWindow.windows(of: hako).first?.id }
                try await SettingsWindow.show(.clipboardHistory, in: hako)
                func measure(_ state: String, _ text: String?) throws {
                    let field = try SettingsWindow.hotkeyFrame(.clipboardHistory, in: hako)
                    let keys = text.flatMap { try? SettingsWindow.textFrame($0, in: hako) }
                    let cross = try? SettingsWindow.buttonFrame(
                        SettingsWindow.removesHotkey, in: hako)
                    print(
                        "MEASURED \(look) | \(state) | field \(field) | keys \(keys as Any)"
                            + " middle \(keys?.midX as Any) | cross \(cross as Any)")
                }
                func over() async throws {
                    let field = try SettingsWindow.hotkeyFrame(.clipboardHistory, in: hako)
                    try await Pointer.move(to: CGPoint(x: field.minX + 12, y: field.midY))
                }
                let first = Pressed.shiftCommandV.name
                try measure("rest", first)
                try await shoot("rest", settings())
                try await over()
                try measure("hover", first)
                try await shoot("hover", settings())
                try await startChoosing(hako, of: .clipboardHistory)
                try measure("waiting", waiting)
                try await shoot("waiting", settings())
                try await Keyboard.hold([.maskAlternate, .maskShift]) {
                    try measure("held", nil)
                    try await shoot("held", settings())
                }
                for pressed in [
                    Pressed(key: .space, held: every, name: "⌃ ⌥ ⇧ ⌘ Space"),
                    Pressed(key: .pad8, held: three, name: "⌃ ⌥ ⇧ テンキー 8"),
                    Pressed(key: .pad8, held: every, name: "⌃ ⌥ ⇧ ⌘ テンキー 8"),
                ] {
                    if SettingsWindow.hotkey(.clipboardHistory, in: hako) != waiting {
                        try await startChoosing(hako, of: .clipboardHistory)
                    }
                    try await pressed.press()
                    try await waitHotkey(pressed.name, hako, of: .clipboardHistory)
                    try measure(pressed.name, pressed.name)
                    try await shoot("long", settings())
                    try await over()
                    try await shoot("long-hover", settings())
                }

                try await SettingsWindow.show(.apps, in: hako)
                try await Keyboard.type("textedit")
                let textEdit = "テキストエディット"
                try await wait(for: "TextEdit is found", in: hako) {
                    SettingsWindow.apps(in: hako).first?.hasPrefix(textEdit) == true
                }
                try await SettingsWindow.pressApp(textEdit, in: hako)
                try await shoot("app-waiting", settings())
                try await Keyboard.hold([.maskAlternate, .maskShift]) {
                    try await shoot("app-held", settings())
                }
                try await Pressed.controlOptionK.press()
                try await pause(.seconds(1), while: "the hotkey is kept")
                try await shoot("app-rest", settings())
                let row = try SettingsWindow.appFrame(textEdit, in: hako)
                try await Pointer.move(to: CGPoint(x: row.minX + 60, y: row.midY))
                try await shoot("app-hover", settings())
                try await Pointer.park()

                try Desktop.activateFinder()
                let launcher = { Launcher.windows(of: hako).first?.id }
                try await openActions(hako, of: "textedit") { _ in true }
                try await Keyboard.press(.enter)
                try await shoot("launcher-waiting", launcher())
                try await Keyboard.hold([.maskAlternate, .maskShift]) {
                    try await shoot("launcher-held", launcher())
                }
            }
        }
    }
}
