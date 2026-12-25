// A probe, not for merge: the row of the Bots, and the icon macOS has of Hako Bots.
import AppKit
import HakoDriver
import Testing

extension Checks {
    @Suite struct Shots {
        @Test func rowOfTheBots() async throws {
            try await withHako(japanese + ["--login"]) { hako in
                try await Record.wait(
                    for: "Hako listens for Option+Space", in: hako,
                    lines: "registered the global hotkeys")
                for mode in [MacLook.Mode.light, .dark] {
                    try await Appearance.setMode(mode)
                    try await showLauncher(hako)
                    try await Keyboard.type("hako bots")
                    try await waitView(hako, "the launcher finds the Bots") {
                        $0.input == "hako bots" && $0.selected == "Bots Hako"
                    }
                    try await Task.sleep(for: .seconds(1))
                    let file = FileManager.default.temporaryDirectory.appending(path: "row.png")
                    try Screen.shoot(window: try #require(Launcher.window(of: hako)).id, to: file)
                    try show("row-\(mode.rawValue)", Data(contentsOf: file))
                    try await Keyboard.press(.escape)
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(hako, "the launcher hides")
                }
                let app = try #require(
                    NSRunningApplication(processIdentifier: hako.pid)?.bundleURL)
                let bots = app.appending(path: "Contents/Helpers/Hako Bots.app")
                for (name, url) in [("hako", app), ("hako-bots", bots)] {
                    let icon = NSWorkspace.shared.icon(forFile: url.path)
                    icon.size = NSSize(width: 256, height: 256)
                    let tiff = try #require(icon.tiffRepresentation)
                    let picture = try #require(NSBitmapImageRep(data: tiff))
                    try show(
                        "icon-\(name)",
                        try #require(picture.representation(using: .png, properties: [:])))
                }
            }
        }
    }
}

private func show(_ name: String, _ png: Data) throws {
    print(
        "PNG \(ProcessInfo.processInfo.operatingSystemVersion.majorVersion)-\(name)"
            + " \(png.base64EncodedString())")
}
