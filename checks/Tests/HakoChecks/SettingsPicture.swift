import Foundation
import HakoDriver
import Testing

extension Checks {
    /// Prints what the general settings look like, in light and in dark.
    @Suite struct SettingsPicture {
        @Test("the general settings in light and in dark", arguments: [MacLook.Mode.light, .dark])
        func general(_ mode: MacLook.Mode) async throws {
            try await withHako(["--login"] + japanese, look: MacLook(mode, .black)) { hako in
                try await WayIn.menuBar.open(hako)
                try await Task.sleep(for: .seconds(1))
                let window = try #require(SettingsWindow.windows(of: hako).first)
                let file = FileManager.default.temporaryDirectory
                    .appending(path: "settings-\(mode.rawValue).png")
                try Screen.shoot(window: window.id, to: file)
                let text = try Data(contentsOf: file).base64EncodedString()
                var rest = Substring(text)
                while !rest.isEmpty {
                    say("picture-\(mode.rawValue) \(rest.prefix(3000))")
                    rest = rest.dropFirst(3000)
                }
            }
        }
    }
}
