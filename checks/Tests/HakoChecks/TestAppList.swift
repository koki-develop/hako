import Foundation
import HakoDriver
import Testing

extension Checks {
    /// The test apps: their icons, the height of the launcher, and opening one by
    /// Enter and by a click on its row.
    @Suite struct TestAppList {
        @Test("the test apps are listed with their icons, and ctrl+n then Enter opens the second")
        func iconsAndSecond() async throws {
            try await withTestApps(TestApps.thirty) { apps in
                try await withHako(japanese) { hako in
                    let shown = try await showAgain(hako)
                    // Every app is listed while nothing is typed, the test apps
                    // among them, so the colour is looked for with no app listed.
                    try await Keyboard.type("zzzzzz")
                    try await waitView(hako, "no app is listed for letters no app has") {
                        $0.input == "zzzzzz" && $0.drawn == 0 && !$0.expanded
                    }
                    try await Launcher.waitHeight(
                        .nothingFound, shown, hako,
                        "with nothing listed, the launcher shrinks to the line that says so,"
                            + " its top in place")
                    let before = try magentaInLauncher(hako)
                    try check(
                        before.count == 0,
                        "the launcher has the colour of the test icon before an app is listed"
                            + " (\(before.count) pixels, at \(before.box))")
                    say(
                        "ok: the launcher does not have the colour of the test icon"
                            + " before an app is listed"
                    )
                    let placement = try await showAgain(hako)
                    try await Keyboard.type("hakocheck")
                    try await waitView(hako, "the test apps are listed") {
                        $0.input == "hakocheck" && $0.first == "HakoCheck01" && $0.whole == 8
                    }
                    try await Launcher.waitHeight(
                        .eightRows, placement, hako, "the launcher stops growing at eight rows")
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
                }
            }
        }

        @Test("a click on the row of the fifth app opens it")
        func clickOpens() async throws {
            try await withTestApps(TestApps.thirty) { apps in
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await Keyboard.type("hakocheck")
                    try await waitView(hako, "the test apps are listed, with the first selected") {
                        $0.whole == 8 && $0.selected == "HakoCheck01"
                    }
                    try await Pointer.click(
                        at: try point(
                            Accessibility.middle(ofRow: "HakoCheck05", in: hako),
                            "the row of HakoCheck05"))
                    try await apps.waitOpened(
                        "HakoCheck05", "a click on the row of the fifth app opens it")
                    try await Launcher.waitHidden(
                        hako, "opening an app with a click hides the launcher")
                }
            }
        }
    }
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
