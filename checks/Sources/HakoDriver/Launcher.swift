import CoreGraphics
import Foundation

/// A launcher window on the screen.
public struct LauncherWindow {
    public let id: CGWindowID
    /// In points from the top left of the screens.
    public let frame: CGRect
}

/// Where the launcher is shown: its top edge, which stays where it is while the
/// launcher shows.
public struct Placement {
    public let top: CGFloat
}

/// How tall the launcher is.
public enum Height: CustomStringConvertible {
    /// As tall as the input alone: nothing is listed.
    case input
    /// As tall as the input and a list of eight apps or more.
    case eightRows

    public var description: String {
        switch self {
        case .input: "the input alone"
        case .eightRows: "eight rows"
        }
    }
}

public enum Launcher {
    /// The height of the input, in points.
    public static let inputHeight: CGFloat = 60

    /// What a list of eight apps or more adds to the height of the launcher, in
    /// points: the line above the list (1), the space around it (6 and 8) and
    /// the eight rows of 40 it shows at once.
    public static let eightRows: CGFloat = 335

    /// The layer the launcher's window is on, which no other window of Hako is.
    private static let layer = 5

    /// The launcher windows the process has on screen, and not clear.
    public static func windows(of hako: Hako) -> [LauncherWindow] {
        windows(of: hako, [.optionOnScreenOnly])
    }

    /// The launcher window whether it shows or not: Hako sizes it while it is
    /// hidden too.
    public static func anyWindow(of hako: Hako) -> LauncherWindow? {
        windows(of: hako, [.optionAll]).first
    }

    private static func windows(of hako: Hako, _ options: CGWindowListOption) -> [LauncherWindow] {
        let windows =
            CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]]
            ?? []
        return windows.compactMap { window in
            guard let owner = window[kCGWindowOwnerPID as String] as? NSNumber,
                owner.int32Value == hako.pid,
                (window[kCGWindowLayer as String] as? NSNumber)?.intValue == layer,
                // Before it first shows, the launcher is put on the screen clear,
                // for its page to draw out of sight: that is not showing.
                (window[kCGWindowAlpha as String] as? NSNumber)?.doubleValue ?? 1 >= 0.99,
                let bounds = window[kCGWindowBounds as String] as? NSDictionary,
                let frame = CGRect(dictionaryRepresentation: bounds as CFDictionary),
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

    /// Where the launcher is.
    public static func placement(of hako: Hako) throws -> Placement {
        guard let frame = window(of: hako)?.frame else {
            throw CheckFailure("the launcher is not showing to be measured")
        }
        return Placement(top: frame.minY)
    }

    /// Whether the launcher is as tall as that, with its top where it was: it
    /// grows and shrinks downwards.
    public static func isHeight(_ height: Height, _ placement: Placement, _ hako: Hako) -> Bool {
        guard let frame = window(of: hako)?.frame, frame.minY == placement.top else {
            return false
        }
        switch height {
        case .input: return frame.height == inputHeight
        case .eightRows: return frame.height == inputHeight + eightRows
        }
    }

    private static func frameText(_ hako: Hako) -> String {
        window(of: hako).map { "\($0.frame.minY) \($0.frame.height)" } ?? "none"
    }

    /// Waits until the launcher is as tall as that, with its top where it was
    /// when it was shown.
    public static func waitHeight(
        _ height: Height, _ placement: Placement, _ hako: Hako, _ what: String
    ) async throws {
        try await wait(
            for: what, in: hako,
            seen: "top and height: \(frameText(hako)), shown at \(placement.top)"
        ) {
            isHeight(height, placement, hako)
        }
    }
}
