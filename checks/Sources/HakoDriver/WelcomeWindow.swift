import ApplicationServices
import Foundation

/// The window that shows when Hako is opened for the first time.
public enum WelcomeWindow: OrdinaryWindow {
    public static let title = "Hako へようこそ"
    public static let label = "welcome"

    /// Its screens, by the one thing each has the user do.
    public enum Step: String, CaseIterable, Sendable {
        case hello
        case login
        /// On a Mac new to Hako, as every one of CI is.
        case permissions
        case hotkey
        case choosing

        public var heading: String {
            switch self {
            case .hello: "Hako へようこそ"
            case .login: "ログイン時に自動で起動しますか？"
            case .permissions: "macOS の権限を設定"
            case .hotkey: "ホットキーで Hako を開く"
            case .choosing: "ホットキーを変更"
            }
        }

        public var buttons: [String] {
            switch self {
            case .hello: ["はじめる"]
            case .login: ["戻る", "起動する", "起動しない"]
            case .permissions: ["戻る", "あとで"]
            case .hotkey: ["戻る", "ホットキーを変更"]
            case .choosing: ["キャンセル"]
            }
        }

        /// What the bar says of how far the user is, where there is one.
        public var progress: String? {
            switch self {
            case .hello: nil
            case .login: "ステップ 1 / 3"
            case .permissions: "ステップ 2 / 3"
            case .hotkey, .choosing: "ステップ 3 / 3"
            }
        }
    }

    public static func isWhole(_ hako: Hako) -> Bool {
        step(of: hako) != nil
    }

    /// The screen that shows, or nil while there is none to read.
    public static func step(of hako: Hako) -> Step? {
        guard let window = window(of: hako) else { return nil }
        let heading = all("AXHeading", in: window).first.map(text)
        let buttons = Set(all("AXButton", in: window).map(words))
        return Step.allCases.first {
            $0.heading == heading && buttons.isSuperset(of: $0.buttons)
        }
    }

    /// What it says under the heading.
    public static func line(in hako: Hako) -> String {
        guard let window = window(of: hako) else { return "" }
        let headings = all("AXHeading", in: window).map(text)
        // The permissions have texts of their own after it.
        return all("AXStaticText", in: window).map(words).first { !headings.contains($0) } ?? ""
    }

    /// What the bar says of how far the user is, and where it is, or nil while
    /// there is none.
    public static func progress(in hako: Hako) -> (says: String, frame: CGRect)? {
        guard let window = window(of: hako),
            let bar = all("AXProgressIndicator", in: window).first
        else { return nil }
        let says = Accessibility.attribute(bar, "AXValueDescription") as? String
        return (says ?? "", Accessibility.frame(bar))
    }

    /// Where the keys of the hotkey are, or the places for them, in points from
    /// the top left of the screens: assistive technology reads the line instead.
    public static func firstKeyFrame(in hako: Hako) throws -> CGRect {
        let frame = try frame(of: hako)
        return CGRect(x: frame.minX + 48, y: frame.minY + 210, width: 84, height: 84)
    }

    /// WebKit has the words of a heading on it, or on the text in it alone.
    private static func text(_ heading: AXUIElement) -> String {
        let own = words(of: heading)
        return own.isEmpty ? all("AXStaticText", in: heading).map(words).joined() : own
    }
}
