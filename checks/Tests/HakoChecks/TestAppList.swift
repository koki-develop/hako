import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The test apps: their icons, the height of the launcher, and opening the
    /// second.
    @Suite struct TestAppList {
        @Test("the test apps are listed with their icons, and ctrl+n then Enter opens the second")
        func iconsAndSecond() async throws {
            try await withTestApps(TestApps.thirty) { apps in
                try await withHako(japanese) { hako in
                    let placement = try await showAgain(hako)
                    let before = try magentaInLauncher(hako)
                    try check(
                        before.count == 0,
                        "the launcher has the colour of the test icon before an app is listed"
                            + " (\(before.count) pixels, at \(before.box))")
                    print(
                        "ok: the launcher does not have the colour of the test icon"
                            + " before an app is listed"
                    )
                    try await Keyboard.type("hakocheck")
                    try await Launcher.waitHeight(
                        .eightRows, placement, hako,
                        "the test apps are listed, and the launcher stops growing at eight rows")
                    // A row shows the icon at 28 points, which is some 450 pixels of
                    // its colour on a display with one pixel a point.
                    try await wait(
                        for: "the icon of the first test app is drawn in its row", in: hako,
                        seen: "\((try? magentaInLauncher(hako))?.count ?? 0) pixels of its colour"
                    ) {
                        try magentaInLauncher(hako).count >= 150
                    }
                    try await Keyboard.press(.n, .maskControl)
                    try await Keyboard.press(.enter)
                    try await apps.waitOpened(
                        "HakoCheck02", "ctrl+n then Enter opens the app in the second row")
                    try await Launcher.waitHidden(hako, "opening a test app hides the launcher")
                    try check(
                        try Record.count("failed to open an app") == 0,
                        "an app that opened was recorded as failed")
                }
            }
        }
    }
}

/// Hides the launcher Hako showed at its start and shows it again, as a person
/// does before typing, and returns where it is.
func showAgain(_ hako: Hako) async throws -> Placement {
    try await Launcher.waitShown(hako, "starting Hako shows the launcher")
    try await Keyboard.optionSpace()
    try await Launcher.waitHidden(hako, "Option+Space hides the launcher")
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher again")
    return try Launcher.placement(of: hako)
}

/// How many pixels of the launcher have the colour of the test icon, and where.
func magentaInLauncher(_ hako: Hako) throws -> (count: Int, box: String) {
    guard let window = Launcher.window(of: hako) else {
        throw CheckFailure("the launcher is not showing")
    }
    let picture = FileManager.default.temporaryDirectory.appending(path: "launcher.png")
    try Screen.shoot(window: window.id, to: picture)
    return try Screen.magenta(in: picture)
}
