import CoreGraphics
import Foundation

/// A launcher window on the screen.
public struct LauncherWindow {
    public let id: CGWindowID
    /// In points from the top left of the screens.
    public let frame: CGRect
}

/// Where the launcher is shown, measured when it holds the input alone.
public struct Placement {
    public let top: CGFloat
    public let inputHeight: CGFloat
}

/// How tall the launcher is.
public enum Height: CustomStringConvertible {
    /// As tall as the input alone.
    case input
    /// Taller than the input: a list is shown.
    case list
    /// As tall as the input and a list of eight apps or more.
    case eightRows

    public var description: String {
        switch self {
        case .input: "the input alone"
        case .list: "a list"
        case .eightRows: "eight rows"
        }
    }
}

public enum Launcher {
    /// What a list of eight apps or more adds to the height of the launcher, in
    /// points: the line above the list (1), the space around it (6 and 8) and
    /// the eight rows of 40 it shows at once.
    public static let eightRows: CGFloat = 335

    /// The launcher windows the process has on screen. The menu bar icon is a
    /// window of the process too, so the width tells them apart.
    public static func windows(of hako: Hako) -> [LauncherWindow] {
        let windows =
            CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]
            ?? []
        return windows.compactMap { window in
            guard let owner = window[kCGWindowOwnerPID as String] as? NSNumber,
                owner.int32Value == hako.pid,
                let bounds = window[kCGWindowBounds as String] as? NSDictionary,
                let frame = CGRect(dictionaryRepresentation: bounds as CFDictionary),
                frame.width >= 700,
                let id = window[kCGWindowNumber as String] as? NSNumber
            else { return nil }
            return LauncherWindow(id: id.uint32Value, frame: frame)
        }
    }

    public static func window(of hako: Hako) -> LauncherWindow? {
        windows(of: hako).first
    }

    /// Waits until the launcher is showing.
    public static func waitShown(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: "\(windows(of: hako).count) windows") {
            windows(of: hako).count == 1
        }
    }

    /// Waits until the launcher is hidden.
    public static func waitHidden(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: "\(windows(of: hako).count) windows") {
            windows(of: hako).isEmpty
        }
    }

    /// Where the launcher showing the input alone is.
    public static func placement(of hako: Hako) throws -> Placement {
        guard let frame = window(of: hako)?.frame else {
            throw CheckFailure("the launcher is not showing to be measured")
        }
        return Placement(top: frame.minY, inputHeight: frame.height)
    }

    private static func frameText(_ hako: Hako) -> String {
        window(of: hako).map { "\($0.frame.minY) \($0.frame.height)" } ?? "none"
    }

    /// Waits until the launcher is as tall as expected, with its top where it was
    /// when it was shown: it grows downwards.
    public static func waitHeight(
        _ height: Height, _ placement: Placement, _ hako: Hako, _ what: String
    ) async throws {
        try await wait(
            for: what, in: hako,
            seen: "top and height: \(frameText(hako)), shown at \(placement.top) with"
                + " \(placement.inputHeight)"
        ) {
            guard let frame = window(of: hako)?.frame, frame.minY == placement.top else {
                return false
            }
            switch height {
            case .input: return frame.height == placement.inputHeight
            case .list: return frame.height > placement.inputHeight
            case .eightRows: return frame.height == placement.inputHeight + eightRows
            }
        }
    }
}
