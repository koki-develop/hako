import CoreGraphics
import Foundation

/// Where the launcher is shown: its top edge, which stays where it is while the
/// launcher shows.
public struct Placement {
    public let top: CGFloat
}

/// How tall the launcher is.
public enum Height: CustomStringConvertible {
    /// As tall as the input and the line that says nothing is found.
    case nothingFound
    /// As tall as the input and a list of eight apps or more.
    case eightRows

    public var description: String {
        switch self {
        case .nothingFound: "the line that says nothing is found"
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

    /// What the line that says nothing is found adds to it: as much as a list of
    /// one row, 40, with the line above it (1) and the space around it (6 and 8).
    public static let nothingFound: CGFloat = 55

    /// The layer the launcher's window is on, which no other window of Hako is.
    private static let layer = 5

    /// The launcher windows the process has on screen, and not clear.
    public static func windows(of hako: Hako) -> [ScreenWindow] {
        ScreenWindow.onScreen().filter { isLauncher($0, of: hako) }
    }

    /// The launcher window whether it shows or not: Hako sizes it while it is
    /// hidden too.
    public static func anyWindow(of hako: Hako) -> ScreenWindow? {
        ScreenWindow.all().first { isLauncher($0, of: hako) }
    }

    /// Before it first shows, the launcher is put on the screen clear, for its
    /// page to draw out of sight: that is not showing.
    private static func isLauncher(_ window: ScreenWindow, of hako: Hako) -> Bool {
        window.pid == hako.pid && window.layer == layer && window.alpha >= 0.99
    }

    public static func window(of hako: Hako) -> ScreenWindow? {
        windows(of: hako).first
    }

    /// Waits until the launcher is showing.
    public static func waitShown(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: "\(windows(of: hako).count) windows") {
            windows(of: hako).count == 1
        }
    }

    /// Waits until the launcher is showing and Hako is the app in front, where
    /// macOS brings it when it is opened, a moment after the launcher shows, and
    /// checks that the launcher stays.
    public static func waitShownInFront(_ hako: Hako, _ what: String) async throws {
        try await waitShown(hako, what)
        try await wait(
            for: "macOS brings Hako to the front", in: hako,
            seen: "in front: \((try? Desktop.frontmostApp()) ?? "?")"
        ) {
            (try? Desktop.isInFront(hako.pid)) == true
        }
        try await holds("the launcher stays", in: hako, for: .seconds(1)) {
            windows(of: hako).count == 1
        }
    }

    /// Waits until the launcher is hidden.
    public static func waitHidden(_ hako: Hako, _ what: String) async throws {
        try await wait(for: what, in: hako, seen: "\(windows(of: hako).count) windows") {
            windows(of: hako).isEmpty
        }
    }

    /// Where the launcher is while it shows, in points from the top left of the
    /// screens.
    public static func frame(of hako: Hako) throws -> CGRect {
        guard let window = window(of: hako) else {
            throw CheckFailure("the launcher is not showing")
        }
        return window.frame
    }

    public static func placement(of hako: Hako) throws -> Placement {
        Placement(top: try frame(of: hako).minY)
    }

    /// Whether the launcher is as tall as that, with its top where it was: it
    /// grows and shrinks downwards.
    public static func isHeight(_ height: Height, _ placement: Placement, _ hako: Hako) -> Bool {
        guard let frame = window(of: hako)?.frame, frame.minY == placement.top else {
            return false
        }
        switch height {
        case .nothingFound: return frame.height == inputHeight + nothingFound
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
