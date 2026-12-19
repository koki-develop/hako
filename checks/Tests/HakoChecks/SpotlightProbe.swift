import CoreGraphics
import Foundation
import HakoDriver
import Testing

// TEMPORARY: how bright Spotlight's panel is over a black and a white desktop,
// light and dark, to choose how far the launcher's glass is tinted. Not to merge.
extension Checks {
    @Suite struct SpotlightProbe {
        @Test(
            "probe Spotlight",
            arguments: [
                MacLook(.light, .black), MacLook(.light, .white), MacLook(.dark, .white),
                MacLook(.dark, .black),
            ])
        func probe(_ look: MacLook) async throws {
            try HakoApp.requireCI()
            try await Appearance.restore()
            try await Appearance.set(look)
            defer { say("probe done") }
            try await Keyboard.press(.space, .maskCommand)
            try await pause(.seconds(3))
            let picture = try Picture.screen()
            let display = CGDisplayBounds(CGMainDisplayID())
            var column: [String] = []
            for y in stride(from: 40.0, through: display.height * 0.6, by: 10) {
                let value = try picture.meanLuminance(
                    in: CGRect(x: display.midX - 150, y: y, width: 300, height: 4))
                column.append(String(format: "%.0f:%.3f", y, value))
            }
            say("PROBE spotlight \(look): \(column.joined(separator: " "))")
            try await Keyboard.press(.escape)
            try await pause(.seconds(1))
            try await Appearance.restore()
        }
    }
}
