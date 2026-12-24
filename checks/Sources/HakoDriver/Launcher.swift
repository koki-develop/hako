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
    /// As tall as the input and a list of seven apps or more.
    case sevenRows

    public var description: String {
        switch self {
        case .nothingFound: "the line that says nothing is found"
        case .sevenRows: "seven rows"
        }
    }
}

public enum Launcher {
    /// What assistive technology knows the window of the launcher by.
    public static let panel = "launcher"

    /// The height of the input, in points.
    public static let inputHeight: CGFloat = 60

    /// How tall the bottom of the launcher is, where the keys are.
    static let footerHeight: CGFloat = 38

    /// What a list of so many rows of 40 adds to the height of the launcher, in
    /// points, with the line above it (1), the space above it (6) and the keys below.
    public static func rows(_ count: CGFloat) -> CGFloat {
        1 + 6 + count * 40 + footerHeight
    }

    /// What a list of seven apps or more adds, as many as it shows at once.
    public static let sevenRows = rows(7)

    /// What the line that says nothing is found adds: as much as one row.
    public static let nothingFound = rows(1)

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

    /// Waits until the launcher is showing once Hako was opened, and checks that it
    /// stays. macOS puts the app it opened in front meanwhile, and does not say when
    /// it is done.
    public static func waitShownOnceOpened(_ hako: Hako, _ what: String) async throws {
        try await waitShown(hako, what)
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

    /// Where the window of the launcher is while it shows, in points from the top left
    /// of the screens. It is taller than the launcher while the actions show below that
    /// (see `Accessibility.body`). The page draws first and the window takes its size
    /// after that, so wait for a size that has just changed.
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
        case .sevenRows: return frame.height == inputHeight + sevenRows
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
