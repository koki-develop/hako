import ApplicationServices
import CoreGraphics

/// The list of windows that Option+Tab shows.
public enum Switcher {
    /// The layer of its window, which no other window of Hako is on.
    private static let layer = 6

    /// The window of the list, while it shows.
    public static func window(of hako: Hako) -> ScreenWindow? {
        ScreenWindow.onScreen().first {
            $0.pid == hako.pid && $0.layer == layer && $0.alpha >= 0.99
        }
    }

    /// The titles in the list, in order.
    public static func titles(in hako: Hako) -> [String] {
        tiles(in: hako).map(title)
    }

    /// The titles that are chosen: one while the list shows.
    public static func chosen(in hako: Hako) -> [String] {
        tiles(in: hako).filter(Accessibility.isSelected).map(title)
    }

    /// The name of a tile is the title and the app of the window.
    private static func title(_ tile: AXUIElement) -> String {
        Accessibility.name(tile).split(separator: "、").first.map(String.init) ?? ""
    }

    /// Where the window is in the list, in points from the top left of the screens.
    public static func frame(of window: WindowsApp.Colour, in hako: Hako) throws -> CGRect {
        guard
            let tile = tiles(in: hako).first(where: { title($0) == window.title })
        else { throw CheckFailure("the list has no \(window), only \(titles(in: hako))") }
        return Accessibility.frame(tile)
    }

    /// How much of the place of each window in the list has its colour, from 0 to 1.
    public static func shares(
        of colours: [WindowsApp.Colour], in hako: Hako
    ) throws -> [Double] {
        guard let window = window(of: hako) else {
            throw CheckFailure("the list does not show")
        }
        let picture = try Picture.window(window)
        return try colours.map { colour in
            let place = try frame(of: colour, in: hako)
                .offsetBy(dx: -window.frame.minX, dy: -window.frame.minY)
            return share(of: colour, in: place, of: picture)
        }
    }

    private static func share(
        of colour: WindowsApp.Colour, in place: CGRect, of picture: Picture
    ) -> Double {
        let pixels = picture.colours(
            in: place.applying(CGAffineTransform(scaleX: picture.scale, y: picture.scale)))
        let (red, green, blue) = colour.parts
        // The picture went through the colours of the display, so near enough counts.
        let coloured = pixels.filter {
            abs($0.0 - red) < 0.35 && abs($0.1 - green) < 0.35 && abs($0.2 - blue) < 0.35
        }
        return Double(coloured.count) / Double(max(pixels.count, 1))
    }

    /// Waits until the list shows these, with the one chosen.
    public static func wait(
        for windows: [WindowsApp.Colour], chosen: WindowsApp.Colour, in hako: Hako,
        _ what: String
    ) async throws {
        try await HakoDriver.wait(
            for: what, in: hako,
            seen: "shows: \(window(of: hako) != nil), \(titles(in: hako)),"
                + " chosen: \(self.chosen(in: hako))"
        ) {
            window(of: hako) != nil && titles(in: hako) == windows.map(\.title)
                && self.chosen(in: hako) == [chosen.title]
        }
    }

    public static func waitHidden(_ hako: Hako, _ what: String) async throws {
        try await HakoDriver.wait(for: what, in: hako, seen: Evidence.onScreenWindows()) {
            window(of: hako) == nil
        }
    }

    private static func tiles(in hako: Hako) -> [AXUIElement] {
        Accessibility.window(of: hako, "switcher")
            .flatMap { Accessibility.find("AXList", in: $0) }
            .map(Accessibility.children) ?? []
    }
}
