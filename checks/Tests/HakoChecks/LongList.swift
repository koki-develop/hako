import CoreGraphics
import HakoDriver
import Testing

extension Checks {
    /// A list longer than the window: the window stops growing at seven rows, the
    /// list scrolls, and the selected row stays in the window.
    @Suite struct LongList {
        @Test("the list follows the selection, after a click and the wheel too")
        func follows() async throws {
            try await withTestApps(TestApps.thirty) { _ in
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await Keyboard.type("hakocheck")
                    try await waitView(
                        hako, "a long list starts at its first app, with seven apps in the window"
                    ) {
                        $0.whole == 7 && $0.first == "HakoCheck01" && $0.selected == "HakoCheck01"
                            && $0.selectedWhole && $0.pointsAtSelected && $0.expanded
                    }
                    let drawn = Accessibility.view(of: hako)?.drawn ?? 0
                    try check(
                        drawn >= 7 && drawn < 30,
                        "only the apps near the window are drawn (drawn: \(drawn))")
                    say("ok: only the apps near the window are drawn")

                    try await Keyboard.press(.n, .maskControl, times: 29)
                    try await waitView(hako, "ctrl+n reaches the last app, and the list follows it")
                    {
                        $0.whole == 7 && $0.selected == "HakoCheck30" && $0.selectedWhole
                            && $0.pointsAtSelected
                    }
                    try await Keyboard.press(.p, .maskControl, times: 29)
                    try await waitView(
                        hako, "ctrl+p reaches the first app, and the list follows it"
                    ) {
                        $0.whole == 7 && $0.first == "HakoCheck01" && $0.selected == "HakoCheck01"
                            && $0.selectedWhole
                    }
                    // Left to the input, the up arrow would move its cursor to the
                    // start, and what is typed at the end of this check would go
                    // before the text.
                    try await Keyboard.press(.down, times: 29)
                    try await waitView(
                        hako, "the down arrow reaches the last app, and the list follows it"
                    ) {
                        $0.whole == 7 && $0.selected == "HakoCheck30" && $0.selectedWhole
                    }
                    try await Keyboard.press(.up, times: 29)
                    try await waitView(
                        hako, "the up arrow reaches the first app, and the list follows it"
                    ) {
                        $0.whole == 7 && $0.first == "HakoCheck01" && $0.selected == "HakoCheck01"
                            && $0.selectedWhole
                    }

                    // A click takes the keyboard from the input unless the page stops
                    // it. Neither the click on the list's padding nor the pointer
                    // over a row selects a row, so ten presses of ctrl+n from the
                    // first app reach the eleventh.
                    try await Pointer.click(
                        at: try point(Accessibility.padding(in: hako), "the list's padding"))
                    try await Pointer.move(
                        to: try point(
                            Accessibility.middle(ofRow: "HakoCheck03", in: hako),
                            "the row of HakoCheck03"))
                    try await Keyboard.press(.n, .maskControl, times: 10)
                    try await waitView(
                        hako, "ctrl+n still moves the selection after a click on the list"
                    ) {
                        $0.whole == 7 && $0.selected == "HakoCheck11" && $0.selectedWhole
                    }

                    // Which way the wheel turns the list is a setting of the Mac, so it
                    // goes to one end and then to the other. The selected app is out of
                    // the window at both, and at the last apps it is far enough that
                    // only being selected keeps its row drawn.
                    let row = try point(
                        Accessibility.middle(ofRow: "HakoCheck11", in: hako),
                        "the row of HakoCheck11")
                    let ends = ["HakoCheck01", "HakoCheck24"]
                    func pointsOutside(_ view: LauncherView) -> Bool {
                        view.whole == 7 && view.selected == "HakoCheck11" && !view.selectedWhole
                            && view.pointsAtSelected
                    }
                    try await Pointer.wheel(at: row, pixels: -2000)
                    try await waitView(
                        hako, "the input points at the selected app from one end of the list"
                    ) {
                        ends.contains($0.first) && pointsOutside($0)
                    }
                    guard let end = Accessibility.view(of: hako)?.first else {
                        throw CheckFailure("nothing to read of the launcher")
                    }
                    try await Pointer.wheel(at: row, pixels: 2000)
                    try await waitView(
                        hako, "the input points at the selected app from the other end, not \(end)"
                    ) {
                        ends.contains($0.first) && $0.first != end && pointsOutside($0)
                    }
                    try await Keyboard.press(.n, .maskControl)
                    try await waitView(hako, "ctrl+n brings the list back to the selected app") {
                        $0.whole == 7 && $0.selected == "HakoCheck12" && $0.selectedWhole
                    }

                    try await Keyboard.type("0")
                    try await waitView(
                        hako,
                        "more typing reaches the input after the click,"
                            + " and the list starts at the top again"
                    ) {
                        $0.input == "hakocheck0" && $0.whole == 7 && $0.first == "HakoCheck01"
                            && $0.selected == "HakoCheck01" && $0.selectedWhole
                            && $0.pointsAtSelected
                    }
                    try await Keyboard.press(.escape)
                    try await Launcher.waitHidden(
                        hako, "Escape hides the launcher after a click on the list")
                }
            }
        }

        /// Switching the Mac to dark has Hako rebuild the list and the page ask
        /// for it again, as showing the launcher does, but at a time the check
        /// chooses: once the list is scrolled.
        @Test("a list scrolled by hand stays where it is when the apps are listed again")
        func staysScrolled() async throws {
            try await withHako(japanese) { hako in
                _ = try await showAgain(hako)
                try await waitView(hako, "every app is listed, from the first one") {
                    $0.whole == 7 && $0.first == $0.selected && $0.selectedWhole
                }
                let top = Accessibility.view(of: hako)?.first ?? ""
                let row = try point(
                    Accessibility.middle(ofRow: top, in: hako), "the row of \(top)")
                // Which way the wheel turns the list is a setting of the Mac. A
                // list at its top goes one way alone, so either way these two
                // turns leave it 200 pixels down.
                try await Pointer.wheel(at: row, pixels: -400)
                try await Pointer.wheel(at: row, pixels: 200)
                try await waitView(hako, "the wheel scrolls the list away from its first app") {
                    $0.whole >= 6 && $0.first != top && !$0.selectedWhole
                }
                try await pause(.milliseconds(500), while: "the list finishes scrolling")
                let scrolled = Accessibility.view(of: hako)?.first ?? ""

                let rebuilt = try Record.count("rebuilt the list of apps")
                try await Appearance.setMode(.dark)
                try await Record.wait(
                    for: "the list of apps is rebuilt once the Mac is dark", in: hako,
                    lines: "rebuilt the list of apps", count: rebuilt + 1)
                try await holds(
                    "the list stays where the wheel left it, at \(scrolled)", in: hako,
                    for: .seconds(2)
                ) {
                    Accessibility.view(of: hako)?.first == scrolled
                }

                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the scrolled launcher")
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher again")
                try await waitView(hako, "the list starts at its first app again") {
                    $0.whole == 7 && $0.first == top && $0.selected == top && $0.selectedWhole
                        && $0.pointsAtSelected
                }
            }
        }

        @Test("Enter opens the last app of a long list")
        func openLast() async throws {
            try await withTestApps(TestApps.thirty) { apps in
                try await withHako(japanese) { hako in
                    _ = try await showAgain(hako)
                    try await Keyboard.type("hakocheck")
                    try await waitView(hako, "the long list is there") {
                        $0.whole == 7 && $0.selected == "HakoCheck01"
                    }
                    try await Keyboard.press(.n, .maskControl, times: 29)
                    try await waitView(hako, "ctrl+n reaches the last app") {
                        $0.selected == "HakoCheck30" && $0.selectedWhole
                    }
                    try await Keyboard.press(.enter)
                    try await apps.waitOpened(
                        "HakoCheck30", "Enter opens the last app of a long list")
                    try await Launcher.waitHidden(hako, "opening the last app hides the launcher")
                }
            }
        }
    }
}

/// Waits until what assistive technology reads of the launcher holds.
func waitView(
    _ hako: Hako, _ what: String, _ holds: (LauncherView) -> Bool
) async throws {
    try await wait(
        for: what, in: hako,
        seen: "read: \(Accessibility.view(of: hako).map(String.init(describing:)) ?? "nothing")"
            + " texts=\(Accessibility.texts(in: hako))"
    ) {
        Accessibility.view(of: hako).map(holds) ?? false
    }
}

/// The point, or a failure naming what is not in the launcher.
func point(_ point: CGPoint?, _ what: String) throws -> CGPoint {
    guard let point else { throw CheckFailure("not in the launcher: \(what)") }
    return point
}
