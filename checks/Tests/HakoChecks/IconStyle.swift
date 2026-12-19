import CoreGraphics
import Foundation
import HakoDriver
import ImageIO
import Testing

extension Checks {
    /// Icons in the look of the Mac, changed while Hako runs: the icon style
    /// (System Settings, Appearance, "Icon & widget style") and light or dark.
    /// Light or dark changes the icons of a style set to Auto, as the Dark style
    /// is in the checks of light or dark: Tinted, set to Light, stays light.
    /// These change System Settings, so check-app.sh runs them apart, after the
    /// other suites, and each puts the Mac back in the Default icon style and in
    /// light or dark as it was.
    @Suite struct IconStyle {
        @Test("the icon of a test app takes the Tinted style once it is chosen, and Default back")
        func style() async throws {
            try await withLookRestored {
                try await withTestApps(oneTestApp) { _ in
                    try await withHako(japanese, before: SystemSettings.openAppearance) { hako in
                        _ = try await showAgain(hako)
                        try await Keyboard.type("hakocheck")
                        let before = try await iconShots(
                            of: "HakoCheck01", in: hako, "the test icon is drawn in Default")
                        try check(
                            before.allSatisfy { !$0.drawn || $0.magenta >= 150 },
                            "the test icon has its colour in Default: \(before)")

                        try await changeLook(
                            "the Tinted style is chosen", in: hako,
                            line: "macOS says the icon style changed", query: "hakocheck"
                        ) {
                            try SystemSettings.chooseIconStyle("Tinted", "Light")
                        }
                        // The first Tinted icons a Mac makes take it seconds.
                        let tinted = try await iconShotsOnceChanged(
                            of: "HakoCheck01", in: hako, "the test icon is drawn in Tinted",
                            timeout: .seconds(60)
                        ) { $0.magenta == 0 }
                        try check(
                            tinted.allSatisfy { !$0.drawn || $0.magenta == 0 },
                            "the test icon shows no colour once it changed to Tinted: \(tinted)")
                        say("ok: the test icon shows no colour once it changed to Tinted")

                        try await changeLook(
                            "the Default style is chosen again", in: hako,
                            line: "macOS says the icon style changed", query: "hakocheck"
                        ) {
                            try SystemSettings.chooseIconStyle("Default")
                        }
                        let back = try await iconShotsOnceChanged(
                            of: "HakoCheck01", in: hako, "the test icon is drawn in Default again"
                        ) { $0.magenta >= 150 }
                        try check(
                            back.allSatisfy { !$0.drawn || $0.magenta >= 150 },
                            "the test icon has its colour back in Default: \(back)")
                        say("ok: the test icon has its colour back in Default")
                    }
                }
            }
        }

        @Test("TextEdit's icon in Dark set to Auto is drawn dark once the Mac is dark, light back")
        func darkWhileRunning() async throws {
            try await withLookRestored {
                try await withHako(
                    japanese,
                    before: {
                        try SystemSettings.openAppearance()
                        try SystemSettings.chooseIconStyle("Dark", "Auto")
                        try SystemSettings.setDark(false)
                    }
                ) { hako in
                    _ = try await showAgain(hako)
                    try await Keyboard.type("textedit")
                    let light = try lastDrawn(
                        try await iconShots(of: textEdit, in: hako, "TextEdit is drawn in light"))

                    try await changeLook(
                        "the Mac is put in dark", in: hako,
                        line: "the appearance changed to dark", query: "textedit"
                    ) {
                        try SystemSettings.setDark(true)
                    }
                    let darkShots = try await iconShots(
                        of: textEdit, in: hako, "TextEdit is drawn in dark")
                    let fromLight = darkShots.filter(\.drawn).map { $0.difference(from: light) }
                    try check(
                        fromLight.allSatisfy { $0 > unlikeIcons },
                        "TextEdit is never drawn as in light once in dark:"
                            + " differences \(fromLight)")
                    say("ok: TextEdit is never drawn as in light once in dark: \(fromLight)")
                    let dark = try lastDrawn(darkShots)

                    try await changeLook(
                        "the Mac is put back in light", in: hako,
                        line: "the appearance changed to light", query: "textedit"
                    ) {
                        try SystemSettings.setDark(false)
                    }
                    let back = try await iconShots(
                        of: textEdit, in: hako, "TextEdit is drawn in light again")
                    let differences = back.filter(\.drawn).map {
                        ($0.difference(from: light), $0.difference(from: dark))
                    }
                    try check(
                        differences.allSatisfy { $0.0 < $0.1 },
                        "TextEdit is drawn as in light, not as in dark, back in light:"
                            + " differences from each \(differences)")
                    say("ok: TextEdit is drawn as in light back in light: \(differences)")
                }
            }
        }

        @Test("Hako started in dark draws TextEdit's icon in Dark set to Auto as once put in dark")
        func startInDark() async throws {
            try await withLookRestored {
                try await withHako(
                    japanese,
                    before: {
                        try SystemSettings.openAppearance()
                        try SystemSettings.chooseIconStyle("Dark", "Auto")
                        try SystemSettings.setDark(true)
                    }
                ) { hako in
                    _ = try await showAgain(hako)
                    try await Keyboard.type("textedit")
                    let atStart = try lastDrawn(
                        try await iconShots(
                            of: textEdit, in: hako, "TextEdit is drawn at the start"))

                    try await changeLook(
                        "the Mac is put in light", in: hako,
                        line: "the appearance changed to light", query: "textedit"
                    ) {
                        try SystemSettings.setDark(false)
                    }
                    let light = try lastDrawn(
                        try await iconShots(of: textEdit, in: hako, "TextEdit is drawn in light"))

                    try await changeLook(
                        "the Mac is put in dark again", in: hako,
                        line: "the appearance changed to dark", query: "textedit"
                    ) {
                        try SystemSettings.setDark(true)
                    }
                    let dark = try lastDrawn(
                        try await iconShots(of: textEdit, in: hako, "TextEdit is drawn in dark"))
                    let fromDark = atStart.difference(from: dark)
                    let fromLight = atStart.difference(from: light)
                    try check(
                        fromDark < fromLight && fromLight > unlikeIcons,
                        "TextEdit drawn at the start in dark is as once put in dark,"
                            + " not as in light: differences \(fromDark) from dark,"
                            + " \(fromLight) from light")
                    say("ok: TextEdit drawn at the start in dark is as once put in dark")
                }
            }
        }
    }
}

/// The Japanese name of TextEdit, as its row shows it.
private let textEdit = "テキストエディット"

/// One test app, whose icon is a square of the test colour.
private func oneTestApp() throws -> TestApps {
    let apps = try TestApps()
    try apps.make("HakoCheck01", icon: true)
    return apps
}

/// Runs the check, then puts the Mac back in the Default icon style and in the
/// appearance it had, whether the check failed or ran out of time.
private func withLookRestored(_ body: () async throws -> Void) async throws {
    // What a check of the glass left changed is put back first, so that the
    // appearance read here is the one the Mac had.
    try await Appearance.restore()
    let dark = try SystemSettings.isDark()
    defer { SystemSettings.restore(dark: dark) }
    try await body()
}

/// Hides the launcher, changes the look of the Mac, and shows the launcher with
/// `query` typed once Hako says it heard of the change (`line`, a line of the
/// record) and has rebuilt the list in the new look.
private func changeLook(
    _ what: String, in hako: Hako, line: String, query: String, change: () throws -> Void
) async throws {
    try await Keyboard.press(.escape)
    try await Launcher.waitHidden(hako, "Escape hides the launcher before \(what)")
    let heard = try Record.count(line)
    let look = try Record.lastLook()
    try change()
    try await Record.wait(
        for: "Hako hears that \(what)", in: hako, lines: line, count: heard + 1)
    try await wait(
        for: "Hako rebuilds the list in the new look once \(what)", in: hako,
        seen: "last look \((try? Record.lastLook()) ?? -1), \(look) before"
    ) {
        try Record.lastLook() > look
    }
    try await Keyboard.optionSpace()
    try await Launcher.waitShown(hako, "Option+Space shows the launcher once \(what)")
    try await Keyboard.type(query)
}

/// What one picture of the launcher showed of the icon in a row.
struct IconShot: CustomStringConvertible {
    /// Whether the icon is drawn: its place in the row is not the glass.
    let drawn: Bool
    /// How many pixels of the launcher have the test colour.
    let magenta: Int
    /// The pixels of the middle of the icon: the half of its side in the
    /// middle, which the icon covers whole, so that the glass around it does
    /// not count.
    let middle: [(Double, Double, Double)]
    /// How much of the place of the icon differs from the glass.
    let unlike: Double

    var description: String {
        String(
            format: "drawn=%d magenta=%d unlike=%.2f", drawn ? 1 : 0, magenta, unlike)
    }

    /// How far the middle of the icon is from the one in `other`, pixel by
    /// pixel, from 0 (the same) to 1: a light and a dark icon can be as bright
    /// on the whole, but their pixels are not where the other's are.
    func difference(from other: IconShot) -> Double {
        guard middle.count == other.middle.count, !middle.isEmpty else { return 1 }
        // TEMPORARY: split for the compiler of Xcode 26.3, removed before merge.
        let total = zip(middle, other.middle).map { (mine, theirs) -> Double in
            let red: Double = abs(mine.0 - theirs.0)
            let green: Double = abs(mine.1 - theirs.1)
            let blue: Double = abs(mine.2 - theirs.2)
            return (red + green + blue) / 3
        }.reduce(0, +)
        return total / Double(middle.count)
    }
}

/// Pictures of the launcher until the icon in the row with the name is drawn,
/// and two after it, so that a picture that changes after the first is seen.
private func iconShots(of name: String, in hako: Hako, _ what: String) async throws
    -> [IconShot]
{
    var shots: [IconShot] = []
    try await wait(
        for: what, in: hako, seen: "pictures: \(shots.map(String.init(describing:)))"
    ) {
        if let shot = try iconShot(of: name, in: hako) {
            shots.append(shot)
        }
        return shots.filter(\.drawn).count >= 3
    }
    say("pictures of \(name): \(shots)")
    return shots
}

/// Pictures of the launcher until the icon in the row with the name is drawn
/// as `changed` says, and the ones from there until two more are drawn. A row
/// already drawn shows the icon it had until the new one has loaded, a row
/// drawn anew shows none, and the first time a Mac makes the icons of a style
/// can take it tens of seconds, so a check of that waits longer (`timeout`).
private func iconShotsOnceChanged(
    of name: String, in hako: Hako, _ what: String, timeout: Duration = patience,
    changed: (IconShot) -> Bool
) async throws -> [IconShot] {
    var shots: [IconShot] = []
    try await wait(
        for: what, in: hako, timeout: timeout,
        seen: "pictures: \(shots.map(String.init(describing:)))"
    ) {
        if let shot = try iconShot(of: name, in: hako) {
            shots.append(shot)
        }
        return shots.drop { !($0.drawn && changed($0)) }.filter(\.drawn).count >= 3
    }
    say("pictures of \(name): \(shots)")
    return Array(shots.drop { !($0.drawn && changed($0)) })
}

/// A picture of the launcher, and what it shows of the icon in the row with the
/// name, or nil while the row is not there.
private func iconShot(of name: String, in hako: Hako) throws -> IconShot? {
    guard let window = Launcher.window(of: hako),
        let row = Accessibility.frame(ofRow: name, in: hako), row.height > 0
    else { return nil }
    let picture = FileManager.default.temporaryDirectory.appending(path: "icon-style.png")
    try Screen.shoot(window: window.id, to: picture)
    let scale = try Double(pictureWidth(picture)) / window.frame.width
    // A row is 12 points of padding, the icon of 28, and the name; the icon is
    // in the middle of the row's height. The glass is sampled at the other end
    // of the row, past the name.
    func box(x: CGFloat, side: CGFloat = 28) -> CGRect {
        CGRect(
            x: (x - window.frame.minX) * scale,
            y: (row.midY - side / 2 - window.frame.minY) * scale,
            width: side * scale, height: side * scale)
    }
    let icon = try Screen.colours(in: picture, box: box(x: row.minX + 12))
    let middle = try Screen.colours(in: picture, box: box(x: row.minX + 12 + 7, side: 14))
    let glass = try Screen.colours(in: picture, box: box(x: row.maxX - 12 - 28))
    guard !icon.isEmpty, !middle.isEmpty, !glass.isEmpty else { return nil }
    let mean = { (pixels: [(Double, Double, Double)]) -> (Double, Double, Double) in
        let count = Double(pixels.count)
        return (
            pixels.map(\.0).reduce(0, +) / count, pixels.map(\.1).reduce(0, +) / count,
            pixels.map(\.2).reduce(0, +) / count
        )
    }
    let background = mean(glass)
    let unlike =
        Double(
            icon.filter {
                abs($0.0 - background.0) + abs($0.1 - background.1) + abs($0.2 - background.2)
                    > 0.15
            }.count) / Double(icon.count)
    return IconShot(
        drawn: unlike > 0.2,
        magenta: try Screen.magenta(in: picture).count,
        middle: middle,
        unlike: unlike)
}

private func pictureWidth(_ url: URL) throws -> Int {
    guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
        let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else { throw CheckFailure("cannot read \(url.path)") }
    return image.width
}

/// The last picture that shows the icon drawn.
private func lastDrawn(_ shots: [IconShot]) throws -> IconShot {
    guard let last = shots.last(where: \.drawn) else {
        throw CheckFailure("no picture shows the icon drawn: \(shots)")
    }
    return last
}

/// How far apart two pictures of an icon are, at the least, to be two icons
/// and not one: the same icon drawn twice is nearly 0 apart.
private let unlikeIcons = 0.05
