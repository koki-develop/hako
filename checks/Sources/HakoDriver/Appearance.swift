import CoreGraphics
import Foundation

/// What the Mac looks like, for the checks of how the launcher reads on it:
/// light or dark, the desktop picture, and the accessibility settings that
/// change the glass or what moves.
public struct MacLook: CustomStringConvertible, Sendable {
    public enum Mode: String, Sendable {
        case light
        case dark
    }

    /// A desktop of one colour, so that what is behind the launcher is known.
    public enum Desktop: String, Sendable {
        case white
        case black
    }

    public var mode: Mode
    public var desktop: Desktop
    public var reduceTransparency: Bool
    public var increaseContrast: Bool
    public var reduceMotion: Bool

    /// Motion is reduced unless the check says, as a runner of CI starts.
    public init(
        _ mode: Mode, _ desktop: Desktop, reduceTransparency: Bool = false,
        increaseContrast: Bool = false, reduceMotion: Bool = true
    ) {
        self.mode = mode
        self.desktop = desktop
        self.reduceTransparency = reduceTransparency
        self.increaseContrast = increaseContrast
        self.reduceMotion = reduceMotion
    }

    public var description: String {
        var words = [mode.rawValue, "on a \(desktop.rawValue) desktop"]
        if increaseContrast { words.append("with more contrast") }
        if reduceTransparency { words.append("with less transparency") }
        if !reduceMotion { words.append("with motion") }
        return words.joined(separator: " ")
    }
}

/// Sets what the Mac looks like, and puts back what it looked like before.
///
/// What the Mac looked like is kept in a file before anything is changed, and
/// put back at the start and the end of every check (see `withHako`), so a check
/// that was stopped leaves the next one, or the Mac the checks ran on, as it
/// was. When it cannot be put back, the Mac is left as a runner of CI starts:
/// light, on a black desktop, with less transparency, no more contrast and less
/// motion.
public enum Appearance {
    /// What the Mac looked like before the checks changed it.
    private struct Saved: Codable {
        var dark: Bool
        var picture: String
        var reduceTransparency: Bool?
        var increaseContrast: Bool?
        var reduceMotion: Bool?
    }

    private static let accessibility = "com.apple.universalaccess"

    private static var savedFile: URL {
        FileManager.default.temporaryDirectory.appending(path: "hako-checks-appearance.json")
    }

    /// Makes the Mac look like that, and waits until it does.
    public static func set(_ look: MacLook) async throws {
        try save()
        try setAccessibility("reduceTransparency", look.reduceTransparency)
        try setAccessibility("increaseContrast", look.increaseContrast)
        try setAccessibility("reduceMotion", look.reduceMotion)
        try SystemSettings.setDark(look.mode == .dark)
        try setPicture(try picture(of: look.desktop).path)
        try await waitMode(look.mode)
        try await wait(
            for: "the Mac has less transparency \(look.reduceTransparency ? "on" : "off")"
                + ", more contrast \(look.increaseContrast ? "on" : "off")"
                + " and less motion \(look.reduceMotion ? "on" : "off")"
        ) {
            readAccessibility("reduceTransparency") == look.reduceTransparency
                && readAccessibility("increaseContrast") == look.increaseContrast
                && readAccessibility("reduceMotion") == look.reduceMotion
        }
        try await waitDesktop(look.desktop)
    }

    /// Switches the Mac between light and dark, and waits until it has.
    public static func setMode(_ mode: MacLook.Mode) async throws {
        try save()
        try SystemSettings.setDark(mode == .dark)
        try await waitMode(mode)
    }

    /// Puts back what the Mac looked like before the checks changed it, if they
    /// did, and waits until it does.
    public static func restore() async throws {
        guard FileManager.default.fileExists(atPath: savedFile.path) else { return }
        let saved: Saved
        do {
            saved = try JSONDecoder().decode(Saved.self, from: Data(contentsOf: savedFile))
        } catch {
            say("could not read what the Mac looked like (\(error)), so it is left as CI starts")
            saved = Saved(
                dark: false, picture: "/System/Library/Desktop Pictures/Solid Colors/Black.png",
                reduceTransparency: true, increaseContrast: false, reduceMotion: true)
        }
        try putBack(saved)
        try? FileManager.default.removeItem(at: savedFile)
        try await waitMode(saved.dark ? .dark : .light)
        try await wait(
            for: "the desktop picture is put back",
            seen: "picture: \((try? picturePath()) ?? "none")"
        ) {
            try picturePath() == saved.picture
        }
        try await wait(for: "the accessibility settings are put back") {
            readAccessibility("reduceTransparency") == saved.reduceTransparency
                && readAccessibility("increaseContrast") == saved.increaseContrast
                && readAccessibility("reduceMotion") == saved.reduceMotion
        }
        say("ok: the Mac looks as it did before the check")
    }

    /// Keeps what the Mac looks like, unless it was kept already: then the Mac
    /// has been changed by the checks since.
    private static func save() throws {
        guard !FileManager.default.fileExists(atPath: savedFile.path) else { return }
        let saved = Saved(
            dark: try SystemSettings.isDark(), picture: try picturePath(),
            reduceTransparency: readAccessibility("reduceTransparency"),
            increaseContrast: readAccessibility("increaseContrast"),
            reduceMotion: readAccessibility("reduceMotion"))
        try JSONEncoder().encode(saved).write(to: savedFile)
    }

    private static func putBack(_ saved: Saved) throws {
        try setAccessibility("reduceTransparency", saved.reduceTransparency)
        try setAccessibility("increaseContrast", saved.increaseContrast)
        try setAccessibility("reduceMotion", saved.reduceMotion)
        try SystemSettings.setDark(saved.dark)
        try setPicture(saved.picture)
    }

    private static func waitMode(_ mode: MacLook.Mode) async throws {
        try await wait(for: "the Mac is \(mode.rawValue)") {
            try SystemSettings.isDark() == (mode == .dark)
        }
    }

    /// The desktop picture. It fails rather than give nothing, which could
    /// not be put back.
    private static func picturePath() throws -> String {
        let path = try osascript(
            "tell application \"System Events\" to get picture of first desktop")
        try check(!path.isEmpty, "System Events gives no desktop picture")
        return path
    }

    private static func setPicture(_ path: String) throws {
        try osascript(
            "tell application \"System Events\" to tell every desktop"
                + " to set picture to \"\(path)\"")
    }

    /// A picture of one colour for the desktop. Each colour has its own file:
    /// macOS may keep showing the picture it had for a file name it knows.
    private static func picture(of desktop: MacLook.Desktop) throws -> URL {
        let url = FileManager.default.temporaryDirectory
            .appending(path: "hako-checks-\(desktop.rawValue).png")
        let level: Double = desktop == .white ? 1 : 0
        try Screen.paint(red: level, green: level, blue: level, side: 64, to: url)
        return url
    }

    /// Waits until the desktop away from the launcher has the colour asked for.
    private static func waitDesktop(_ desktop: MacLook.Desktop) async throws {
        let display = CGDisplayBounds(CGMainDisplayID())
        let away = CGRect(x: display.maxX - 60, y: display.midY - 10, width: 20, height: 20)
        var seen = -1.0
        try await wait(
            for: "the desktop is \(desktop.rawValue)", seen: String(format: "luminance %.3f", seen)
        ) {
            seen = try Picture.screen().meanLuminance(in: away)
            return desktop == .white ? seen > 0.9 : seen < 0.05
        }
    }

    /// The setting, or nil when it was never set.
    private static func readAccessibility(_ key: String) -> Bool? {
        (try? run("/usr/bin/defaults", ["read", accessibility, key])).map { $0 == "1" }
    }

    private static func setAccessibility(_ key: String, _ value: Bool?) throws {
        if let value {
            try run("/usr/bin/defaults", ["write", accessibility, key, "-bool", "\(value)"])
        } else if readAccessibility(key) != nil {
            try run("/usr/bin/defaults", ["delete", accessibility, key])
        }
    }
}
