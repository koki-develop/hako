import CoreGraphics
import Foundation
import HakoDriver
import Testing

extension MacLook: CustomTestStringConvertible {
    public var testDescription: String { description }
}

extension Checks {
    /// The launcher on Liquid Glass, measured on pictures of the screen: what it
    /// says reads at the contrast WCAG asks of text (4.5:1) whatever the Mac
    /// looks like, and the window's corners and shadow follow its rounded shape.
    /// Each check sets what the Mac looks like before Hako starts.
    @Suite struct Glass {
        @Test(
            "the names, the typed text, the placeholder and that nothing is found read on the glass",
            arguments: [
                MacLook(.light, .white), MacLook(.light, .black), MacLook(.dark, .white),
                MacLook(.dark, .black), MacLook(.dark, .white, reduceTransparency: true),
            ])
        func readable(_ look: MacLook) async throws {
            try await withGlassApps(look) { hako in
                let shown = try await showAgain(hako)
                try await checkPlaceholder(hako, look)
                let rows = try await checkNames(hako, look)
                if look.mode == .light, look.desktop == .black {
                    // Tinted toward white, the glass is about 0.88 over the
                    // black desktop, and about 0.64 once it has followed the
                    // desktop, which macOS has it do only while it shows at
                    // the height of the input alone. The opaque launcher, with
                    // less transparency, is about 0.97.
                    try check(
                        rows.plainBackground < 0.93,
                        "the glass lets the black desktop through"
                            + " (the plain row's background: \(rows.plainBackground))")
                    say("ok: the glass lets the black desktop through")
                }
                try await checkNothingFound(hako, shown, look)
            }
        }

        @Test("with less transparency, the launcher is opaque and reads")
        func lessTransparency() async throws {
            let look = MacLook(.light, .black, reduceTransparency: true)
            try await withGlassApps(look) { hako in
                _ = try await showAgain(hako)
                try await checkPlaceholder(hako, look)
                let rows = try await checkNames(hako, look)
                // The glass that lets the black desktop through is about 0.88
                // at most.
                try check(
                    rows.plainBackground >= 0.94,
                    "with less transparency, the launcher is opaque"
                        + " (the plain row's background: \(rows.plainBackground))")
                say("ok: with less transparency, the launcher is opaque")
                try checkCorners(rows.picture, hako, look)
            }
        }

        @Test(
            "with more contrast, the selected row and the line under the input stand out",
            arguments: [
                MacLook(.dark, .white, reduceTransparency: true, increaseContrast: true),
                MacLook(.light, .black, reduceTransparency: true, increaseContrast: true),
            ])
        func moreContrast(_ look: MacLook) async throws {
            try await withGlassApps(look) { hako in
                _ = try await showAgain(hako)
                try await checkPlaceholder(hako, look)
                let rows = try await checkNames(hako, look)
                try checkEdges(rows, hako, look)
            }
        }

        @Test("switched to dark while hidden, the launcher shown again reads on a white desktop")
        func darkWhileHidden() async throws {
            try await withGlassApps(MacLook(.light, .white)) { hako in
                try await Launcher.waitShown(hako, "starting Hako in light mode shows the launcher")
                try await Keyboard.optionSpace()
                try await Launcher.waitHidden(hako, "Option+Space hides the launcher")
                try await Appearance.setMode(.dark)
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher in dark mode")
                try await waitGlassTurns(.dark, hako)
                let look = MacLook(.dark, .white)
                try await checkPlaceholder(hako, look)
                _ = try await checkNames(hako, look)
            }
        }

        @Test("switched to light while shown, the glass turns light")
        func lightWhileShown() async throws {
            try await withGlassApps(MacLook(.dark, .black)) { hako in
                _ = try await showAgain(hako)
                try await Appearance.setMode(.light)
                try await waitGlassTurns(.light, hako)
                let look = MacLook(.light, .black)
                try await checkPlaceholder(hako, look)
                let rows = try await checkNames(hako, look)
                // Over the black desktop, the glass tinted for light mode is
                // about 0.64 to 0.88, and the one tinted for dark mode about 0.
                try check(
                    rows.plainBackground >= 0.2,
                    "in light mode, the glass is tinted for light"
                        + " (the plain row's background: \(rows.plainBackground))")
                say("ok: in light mode, the glass is tinted for light")
            }
        }

        @Test("the corners are round when Hako first shows the launcher")
        func cornersFirstShown() async throws {
            let look = MacLook(.dark, .white)
            try await withGlassApps(look) { hako in
                try await Launcher.waitShown(hako, "starting Hako shows the launcher")
                try await waitListOfEveryApp(hako)
                try checkCorners(try await settledPicture(hako), hako, look)
            }
        }

        @Test("the corners and the shadow follow the launcher as it shrinks")
        func shrinks() async throws {
            let look = MacLook(.dark, .white)
            try await withGlassApps(look) { hako in
                _ = try await showAgain(hako)
                let tall = try await waitListOfEveryApp(hako)
                try await Keyboard.type("hakoglass")
                try await waitTwoRows(hako)
                let picture = try await settledPicture(hako)
                try checkCorners(picture, hako, look)
                try checkNoShadowBelow(picture, hako, tallBottom: tall.maxY)
            }
        }

        @Test("the corners and the shadow follow the launcher sized while it was hidden")
        func sizedWhileHidden() async throws {
            let look = MacLook(.dark, .white)
            try await withGlassApps(look) { hako in
                _ = try await showAgain(hako)
                let tall = try await waitListOfEveryApp(hako)
                try await Keyboard.type("hakoglass")
                try await waitTwoRows(hako)
                try await Keyboard.press(.escape)
                try await Launcher.waitHidden(hako, "Escape hides the launcher")
                try await wait(
                    for: "the hidden launcher is sized back to the list of every app", in: hako,
                    seen: "height: \(Launcher.anyWindow(of: hako)?.frame.height ?? -1)"
                ) {
                    Launcher.anyWindow(of: hako)?.frame.height == tall.height
                }
                try await Keyboard.optionSpace()
                try await Launcher.waitShown(hako, "Option+Space shows the launcher again")
                try await waitListOfEveryApp(hako)
                let picture = try await settledPicture(hako)
                try checkCorners(picture, hako, look)
                try checkNoShadowBelow(picture, hako, tallBottom: tall.maxY)
            }
        }
    }
}

/// The two apps the checks of the glass list, by typing "hakoglass": the
/// selected row and a plain one.
private func withGlassApps(_ look: MacLook, _ body: (Hako) async throws -> Void) async throws {
    try await withTestApps(glassApps) { _ in
        try await withHako(japanese, look: look, body)
    }
}

private func glassApps() throws -> TestApps {
    let apps = try TestApps()
    try apps.make("HakoGlass1")
    try apps.make("HakoGlass2")
    return apps
}

/// The contrast WCAG asks of the edges of what can be used.
let edgeContrast = 3.0

/// How far the selected row stands out from a plain row: at a glance, and in
/// light mode no more than a row being pressed would. Gray on a light row
/// shows more than on a dark one, so light mode asks less of it.
private func selectedContrast(_ mode: MacLook.Mode) -> ClosedRange<Double> {
    mode == .light ? 1.4...1.55 : 1.5...Double.infinity
}

/// How far the row under the pointer stands out from a plain row, more
/// faintly than the selected row.
private let pointerContrast = 1.2

/// What the rows of the two test apps measure.
private struct Rows {
    let picture: Picture
    let plainBackground: Double
}

/// Waits until the launcher lists every app, as it does with nothing typed,
/// and returns where it is: seven rows tall on a runner.
@discardableResult
private func waitListOfEveryApp(_ hako: Hako) async throws -> CGRect {
    let height = Launcher.inputHeight + Launcher.sevenRows
    try await wait(
        for: "the launcher lists every app, seven rows tall", in: hako,
        seen: "height: \(Launcher.window(of: hako)?.frame.height ?? -1)"
    ) {
        Launcher.window(of: hako)?.frame.height == height
    }
    return try Launcher.frame(of: hako)
}

private func waitTwoRows(_ hako: Hako) async throws {
    try await waitView(hako, "the two test apps are listed") {
        $0.input == "hakoglass" && $0.whole == 2 && $0.first == "HakoGlass1"
            && $0.selected == "HakoGlass1"
    }
    try await wait(
        for: "the launcher shrinks to the two rows", in: hako,
        seen: "height: \(Launcher.window(of: hako)?.frame.height ?? -1)"
    ) {
        (Launcher.window(of: hako)?.frame.height ?? .infinity)
            < Launcher.inputHeight + Launcher.sevenRows
    }
}

/// Waits until the glass behind the input has turned to the mode: light is
/// about 0.64 or brighter, and dark about 0.04 or darker, over either desktop.
private func waitGlassTurns(_ mode: MacLook.Mode, _ hako: Hako) async throws {
    var seen = -1.0
    try await wait(
        for: "the glass turns \(mode.rawValue)", in: hako,
        seen: "behind the input: \(format(seen))"
    ) {
        guard let input = Accessibility.inputFrame(in: hako) else { return false }
        seen = try Picture.screen().meanLuminance(in: inputBackground(input))
        return mode == .light ? seen >= 0.3 : seen <= 0.2
    }
}

/// The part of the input right of where text is typed, which has no letters.
private func inputBackground(_ input: CGRect) -> CGRect {
    CGRect(x: input.minX + 300, y: input.midY - 10, width: 200, height: 20)
}

/// The placeholder of the empty input reads.
private func checkPlaceholder(_ hako: Hako, _ look: MacLook) async throws {
    try await waitView(hako, "the input is empty") { $0.input.isEmpty }
    let picture = try await settledPicture(hako)
    guard let input = Accessibility.inputFrame(in: hako) else {
        throw CheckFailure("the input is not there to be measured")
    }
    // Right of the caret, which blinks where the placeholder starts.
    let reading = try textOn(
        picture, text: CGRect(x: input.minX + 26, y: input.midY - 10, width: 38, height: 20),
        background: inputBackground(input))
    try check(reading.ratio >= textContrast, "the placeholder reads, \(look) (\(reading))")
    say("ok: the placeholder reads, \(look) (\(reading))")
}

/// Types "hakoglass" and checks that the typed text, the selected row's name
/// and the plain row's name read, and that the selected row and the row under
/// the pointer stand out.
private func checkNames(_ hako: Hako, _ look: MacLook) async throws -> Rows {
    try await Keyboard.type("hakoglass")
    try await waitTwoRows(hako)
    let picture = try await settledPicture(hako)
    guard let input = Accessibility.inputFrame(in: hako),
        let selected = Accessibility.frame(ofRow: "HakoGlass1", in: hako),
        let plain = Accessibility.frame(ofRow: "HakoGlass2", in: hako)
    else { throw CheckFailure("the input and the two rows are not there to be measured") }

    // A row's name starts 50 points in, past its icon.
    func name(_ row: CGRect) -> CGRect {
        CGRect(x: row.minX + 50, y: row.midY - 7, width: 60, height: 14)
    }
    // The right of a row has no letters.
    func background(_ row: CGRect) -> CGRect {
        CGRect(x: row.maxX - 130, y: row.minY + 6, width: 100, height: row.height - 12)
    }
    let typed = CGRect(x: input.minX + 22, y: input.midY - 8, width: 60, height: 16)
    let readings = [
        ("the typed text", try textOn(picture, text: typed, background: inputBackground(input))),
        (
            "the selected row's name",
            try textOn(picture, text: name(selected), background: background(selected))
        ),
        (
            "the plain row's name",
            try textOn(picture, text: name(plain), background: background(plain))
        ),
    ]
    for (what, reading) in readings {
        try check(reading.ratio >= textContrast, "\(what) reads, \(look) (\(reading))")
        say("ok: \(what) reads, \(look) (\(reading))")
    }
    try checkKeys(picture, hako, look)
    let selectedBackground = median(picture.luminances(in: background(selected)))
    let plainBackground = median(picture.luminances(in: background(plain)))
    let standsOut = contrast(selectedBackground, plainBackground)
    let wanted = selectedContrast(look.mode)
    try check(
        wanted.contains(standsOut),
        "the selected row stands out from the plain one, \(look), at \(format(wanted.lowerBound))"
            + (wanted.upperBound.isFinite ? " to \(format(wanted.upperBound))" : " or more")
            + " (contrast: \(format(standsOut)))")
    say("ok: the selected row stands out, \(look) (contrast: \(format(standsOut)))")

    // The row under the pointer is lit once the pointer has moved, more
    // faintly than the selected row.
    try await Pointer.move(to: CGPoint(x: plain.midX, y: plain.midY))
    let lit = try await settledPicture(hako)
    let underPointer = contrast(median(lit.luminances(in: background(plain))), plainBackground)
    try check(
        underPointer >= pointerContrast && underPointer < standsOut,
        "the row under the pointer stands out, less than the selected row, \(look)"
            + " (contrast: \(format(underPointer)), the selected row's: \(format(standsOut)))")
    say(
        "ok: the row under the pointer stands out, less than the selected row, \(look)"
            + " (contrast: \(format(underPointer)))")
    return Rows(picture: picture, plainBackground: plainBackground)
}

/// The keys at the bottom read, both what they do and the key itself, which is fainter.
private func checkKeys(_ picture: Picture, _ hako: Hako, _ look: MacLook) throws {
    let body = try body(of: hako)
    let keys = Accessibility.keys(in: hako)
    try check(
        keys.count == 2 && keys[0].name.hasPrefix("開く") && keys[1].name.hasPrefix("アクション"),
        "the bottom says what Enter and Command+K do (it says: \(keys.map(\.name)))")
    // The left of the bottom has no letters.
    let background = CGRect(x: body.minX + 40, y: body.maxY - 26, width: 100, height: 14)
    for (name, frame) in keys {
        // The key is at the end, past the space around it (8).
        let key = CGRect(x: frame.maxX - 19, y: frame.midY - 7, width: 11, height: 14)
        let says = CGRect(x: frame.minX + 8, y: frame.midY - 7, width: 22, height: 14)
        for (part, text) in [("what it does", says), ("the key", key)] {
            let reading = try textOn(picture, text: text, background: background)
            try check(
                reading.ratio >= textContrast, "\(part) of \(name) reads, \(look) (\(reading))")
            say("ok: \(part) of \(name) reads, \(look) (\(reading))")
        }
    }
}

/// Types on until nothing is found, and checks that the line that says so reads.
private func checkNothingFound(_ hako: Hako, _ shown: Placement, _ look: MacLook) async throws {
    try await Keyboard.type("zzzzzz")
    try await Launcher.waitHeight(
        .nothingFound, shown, hako, "the launcher shrinks to the line that says nothing is found")
    let picture = try await settledPicture(hako)
    let frame = try Launcher.frame(of: hako)
    // In the place of the first row, and it starts where the typed text does.
    let line = frame.minY + Launcher.inputHeight + 27
    let reading = try textOn(
        picture, text: CGRect(x: frame.minX + 22, y: line - 7, width: 60, height: 14),
        background: CGRect(x: frame.maxX - 130, y: line - 14, width: 100, height: 28))
    try check(reading.ratio >= textContrast, "that nothing is found reads, \(look) (\(reading))")
    say("ok: that nothing is found reads, \(look) (\(reading))")
}

/// With more contrast, the outline of the selected row and the line under the
/// input stand out from what is right next to them.
private func checkEdges(_ rows: Rows, _ hako: Hako, _ look: MacLook) throws {
    guard let input = Accessibility.inputFrame(in: hako),
        let selected = Accessibility.frame(ofRow: "HakoGlass1", in: hako)
    else { throw CheckFailure("the input and the rows are not there to be measured") }
    let picture = rows.picture
    let across = selected.width - 40
    let edge = CGRect(x: selected.minX + 20, y: selected.minY, width: across, height: 1)
    let outline = try picture.meanLuminance(in: edge)
    let aboveRow = try picture.meanLuminance(in: edge.offsetBy(dx: 0, dy: -4))
    let line = try picture.meanLuminance(
        in: CGRect(x: input.minX + 40, y: input.maxY, width: input.width - 80, height: 1))
    let aboveLine = try picture.meanLuminance(in: inputBackground(input))
    for (what, ratio) in [
        ("the outline of the selected row", contrast(outline, aboveRow)),
        ("the line under the input", contrast(line, aboveLine)),
    ] {
        try check(ratio >= edgeContrast, "\(what) stands out, \(look) (contrast: \(format(ratio)))")
        say("ok: \(what) stands out, \(look) (contrast: \(format(ratio)))")
    }
}

/// Where the launcher itself is, without the actions below it.
func body(of hako: Hako) throws -> CGRect {
    guard let body = Accessibility.body(of: hako) else {
        throw CheckFailure("the launcher is not there to be measured")
    }
    return body
}

/// The desktop away from the launcher, left of it.
func desktop(_ picture: Picture, _ frame: CGRect) throws -> Double {
    let away = CGRect(x: frame.minX - 110, y: frame.midY - 5, width: 10, height: 10)
    return try picture.meanLuminance(in: away)
}

/// Outside the rounded corners, the screen shows the desktop and not a square
/// edge of the launcher, or of what else is at the frame, or of its shadow: a few points in from each corner of
/// it, along the diagonal, the luminance is within 0.4 of the
/// desktop's. A square edge is about 0.9 off, and the shadow of the round
/// corner itself about 0.15.
func checkCorners(_ picture: Picture, _ hako: Hako, _ look: MacLook) throws {
    try checkCorners(picture, of: try body(of: hako), look)
}

func checkCorners(_ picture: Picture, of frame: CGRect, _ look: MacLook) throws {
    let behind = try desktop(picture, frame)
    let corners: [(String, CGPoint, CGFloat, CGFloat)] = [
        ("top left", CGPoint(x: frame.minX, y: frame.minY), 1, 1),
        ("top right", CGPoint(x: frame.maxX - 1, y: frame.minY), -1, 1),
        ("bottom left", CGPoint(x: frame.minX, y: frame.maxY - 1), 1, -1),
        ("bottom right", CGPoint(x: frame.maxX - 1, y: frame.maxY - 1), -1, -1),
    ]
    for (name, corner, right, down) in corners {
        let seen = try (1...3).map { step in
            try picture.meanLuminance(
                in: CGRect(
                    x: corner.x + right * CGFloat(step), y: corner.y + down * CGFloat(step),
                    width: 1, height: 1))
        }
        let farthest = seen.map { abs($0 - behind) }.max() ?? 0
        try check(
            farthest <= 0.4,
            "outside the \(name) corner, the screen shows the desktop, \(look)"
                + " (corner: \(seen.map(format)), desktop: \(format(behind)))")
    }
    say("ok: outside the four corners, the screen shows the desktop, \(look)")
}

/// No shadow is left below the launcher where a taller launcher was: 100
/// points below it, the screen is within 5% of the desktop.
func checkNoShadowBelow(_ picture: Picture, _ hako: Hako, tallBottom: CGFloat) throws {
    let frame = try body(of: hako)
    let behind = try desktop(picture, frame)
    let below = try picture.meanLuminance(
        in: CGRect(x: frame.midX - 50, y: frame.maxY + 100, width: 100, height: 10))
    try check(
        abs(below - behind) <= 0.05 * behind,
        "no shadow is left 100 points below the launcher, which a taller one reached down to"
            + " \(tallBottom) (below: \(format(below)), desktop: \(format(behind)))")
    say("ok: no shadow is left below the launcher")
}
